use axum::{
    extract::{rejection::JsonRejection, FromRequest, Path, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::IntoResponse,
    Extension, Json,
};
use axum_macros::debug_handler;

use axum_client_ip::ClientIp;

use rux_auth::AuthBackend as AuthBackendTrait;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::de::DeserializeOwned;
use serde_json::json;
use tracing::{error, info, instrument, warn};
use validator::Validate;

use crate::{
    db::sea_models::{email_verification, user, user_session},
    error::{ErrorCode, ErrorResponse},
    extractors::ValidatedJson,
    middlewares::native_session::NativeClient,
    modules::auth_v1::validator::{
        V1LoginPayload, V1LoginTotpPayload, V1ReauthenticatePayload, V1RegisterPayload,
        V1TwoFADisablePayload, V1TwoFASetupPayload, V1TwoFAVerifyPayload,
    },
    services::{
        abuse_limiter::{self, Attempt, FailureMode},
        auth::AuthSession,
        mail::send_email_verification_code,
        registration_admission::{self, CreationCaps},
        turnstile,
    },
    utils::twofa,
    AppState,
};

const ABUSE_LIMITER_CONFIG: abuse_limiter::AbuseLimiterConfig = abuse_limiter::AbuseLimiterConfig {
    temp_block_attempts: 3,
    temp_block_range: 360,
    temp_block_duration: 3600,
    block_retry_limit: 5,
    block_range: 900,
    block_duration: 86400,
};

fn totp_limiter_key(user_id: i32) -> String {
    format!("totp:{user_id}")
}

async fn settle_credential(gate: &rux_request_gate::InMemoryStore, key: &str, attempt: Attempt) {
    abuse_limiter::settle(
        gate,
        key,
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
        attempt,
    )
    .await;
}

fn totp_setup_limiter_key(user_id: i32) -> String {
    format!("totp_setup:{user_id}")
}

pub struct OptionalValidatedJson<T>(pub Option<T>);

impl<T, S> FromRequest<S> for OptionalValidatedJson<T>
where
    T: DeserializeOwned + Validate + Send + Sync,
    S: Send + Sync,
    Json<T>: FromRequest<S, Rejection = JsonRejection>,
{
    type Rejection = std::convert::Infallible;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let parsed = async {
            let json = Json::<T>::from_request(req, state).await.ok()?;
            let data = json.0;
            data.validate().ok()?;
            Some(data)
        }
        .await;
        Ok(Self(parsed))
    }
}

#[debug_handler(state = AppState)]
#[instrument(skip(state, auth), fields(user_id))]
pub async fn log_out(
    State(state): State<AppState>,
    mut auth: AuthSession,
) -> Result<impl IntoResponse, ErrorResponse> {
    if let Some(user) = &auth.user {
        tracing::Span::current().record("user_id", user.id);
        info!(user_id = user.id, "User logging out");
    }

    let tower_sid = auth.session().id().map(|id| id.to_string());

    match auth.logout().await {
        Ok(_) => {
            if let Err(e) = auth.session().flush().await {
                warn!(error = ?e, "log_out: failed to flush session record");
            }
            if let Some(tower_sid) = tower_sid {
                if let Some(audit_id) = auth
                    .backend()
                    .lookup_session_mapping_by_tower(&state.sea_db, &tower_sid)
                    .await
                {
                    if let Err(e) = user_session::Entity::revoke(&state.sea_db, audit_id).await {
                        warn!(error = ?e, audit_id, "log_out: failed to revoke user_session audit row");
                    }
                }
                if let Err(e) = auth
                    .backend()
                    .clear_session_mapping(&state.sea_db, &tower_sid)
                    .await
                {
                    warn!(error = ?e, "log_out: failed to clear durable session binding");
                }
            }
            info!("Logout successful");
            Ok((
                StatusCode::OK,
                crate::middlewares::auth_marker::clear_headers(state.settings.http.cookie_secure),
                Json(json!({"message": "Logged out"})),
            ))
        }
        Err(e) => {
            error!(error = %e, "Logout failed");
            Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("An error occurred while logging out"))
        }
    }
}

fn banned_error(status: &rux_auth::BanStatus) -> ErrorResponse {
    let reason_code = match status {
        rux_auth::BanStatus::Banned { reason, .. } => reason.clone(),
        rux_auth::BanStatus::NotBanned => None,
    };
    ErrorResponse::new(ErrorCode::AccountLocked)
        .with_message("This account has been banned")
        .with_context(json!({ "reasonCode": reason_code, "appealPath": "/appeal" }))
}

#[debug_handler]
#[instrument(skip(state, auth, payload), fields(client_ip = %secure_ip, user_id, user_role, result))]
pub async fn log_in(
    State(state): State<AppState>,
    mut auth: AuthSession,
    ClientIp(secure_ip): ClientIp,
    headers: HeaderMap,
    payload: ValidatedJson<V1LoginPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    info!(client_ip = %secure_ip, "Login attempt");

    let payload = payload.0;

    let login_key = format!("login:{}", payload.email.trim().to_lowercase());
    abuse_limiter::gate(
        &state.gate_store,
        &login_key,
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
    )
    .await?;

    let user = auth
        .backend()
        .authenticate_password(payload.email, payload.password)
        .await;
    let password_attempt = match &user {
        Ok(Some(_)) => Attempt::Succeeded,
        Ok(None) => Attempt::Rejected,
        Err(_) => Attempt::Neutral,
    };
    settle_credential(&state.gate_store, &login_key, password_attempt).await;

    match user {
        Ok(Some(user)) => {
            tracing::Span::current().record("user_id", user.id);
            tracing::Span::current().record("user_role", user.role.to_string());

            match auth.backend().check_ban(&user.id).await {
                Ok(ban_status) if ban_status.is_banned() => {
                    warn!(user_id = user.id, "Banned user attempted login");
                    tracing::Span::current().record("result", "banned");
                    return Err(banned_error(&ban_status));
                }
                Ok(_) => {}
                Err(_) => {
                    tracing::Span::current().record("result", "ban_check_error");
                    return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                        .with_message("Unable to verify account status"));
                }
            }

            if user.two_fa_enabled {
                tracing::Span::current().record("result", "totp_required");
                let totp_token = crate::services::pending_login::issue(&auth, &user).await?;
                info!(user_id = user.id, "Login requires TOTP (2FA enrolled)");
                return Ok((
                    StatusCode::OK,
                    session_rotated_headers(false),
                    Json(json!({
                        "status": "totp_required",
                        "totp_token": totp_token,
                    })),
                ));
            }

            let ip = Some(secure_ip.to_string());
            let device = headers
                .get("user-agent")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());

            match auth
                .login_with_metadata(&user, device.clone(), ip.clone())
                .await
            {
                Ok(_) => {
                    info!(
                        user_id = user.id,
                        user_role = user.role.to_string(),
                        device = ?device,
                        "Login successful"
                    );

                    create_bound_session(&state.sea_db, &mut auth, user.id, device, ip).await?;

                    tracing::Span::current().record("result", "success");
                    Ok((
                        StatusCode::OK,
                        session_rotated_headers(true),
                        Json(json!(user)),
                    ))
                }
                Err(err) => {
                    error!(error = %err, user_id = user.id, "Session creation failed");
                    tracing::Span::current().record("result", "session_error");
                    Err(ErrorResponse::new(ErrorCode::InternalServerError)
                        .with_message("An error occurred while logging in")
                        .with_details(err.to_string()))
                }
            }
        }
        Ok(None) => {
            warn!(client_ip = %secure_ip, "Invalid credentials");
            tracing::Span::current().record("result", "invalid_credentials");
            Err(ErrorResponse::new(ErrorCode::InvalidCredentials))
        }
        Err(err) => {
            error!(error = ?err, client_ip = %secure_ip, "Authentication error");
            tracing::Span::current().record("result", "auth_error");
            Err(ErrorResponse::from(err))
        }
    }
}

#[debug_handler]
#[instrument(skip(state, auth, payload), fields(user_id, result))]
pub async fn login_totp(
    State(state): State<AppState>,
    mut auth: AuthSession,
    payload: ValidatedJson<V1LoginTotpPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user =
        complete_pending_totp_login(&state.sea_db, &state.gate_store, &mut auth, payload.0).await?;
    Ok((
        StatusCode::OK,
        session_rotated_headers(true),
        Json(json!(user)),
    ))
}

pub async fn complete_pending_totp_login(
    db: &DatabaseConnection,
    gate_store: &rux_request_gate::InMemoryStore,
    auth: &mut AuthSession,
    payload: V1LoginTotpPayload,
) -> Result<user::Model, ErrorResponse> {
    let grant = match crate::services::pending_login::take(auth, &payload.totp_token).await? {
        Some(grant) => grant,
        None => {
            warn!("login/totp: pending token missing/expired/replayed");
            return Err(ErrorResponse::new(ErrorCode::Unauthorized)
                .with_message("Invalid or expired login session"));
        }
    };
    let user_id = grant.user_id;
    tracing::Span::current().record("user_id", user_id);

    let user = match auth.backend().get_user(&user_id).await {
        Ok(Some(u)) => u,
        _ => {
            warn!(user_id, "login/totp: user not found after valid token");
            return Err(ErrorResponse::new(ErrorCode::Unauthorized)
                .with_message("Invalid or expired login session"));
        }
    };

    if !grant.matches_user(&user) {
        return Err(ErrorResponse::new(ErrorCode::Unauthorized)
            .with_message("Invalid or expired login session"));
    }

    match auth.backend().check_ban(&user.id).await {
        Ok(ban_status) if ban_status.is_banned() => {
            warn!(user_id = user.id, "login/totp: banned user");
            return Err(banned_error(&ban_status));
        }
        Ok(_) => {}
        Err(_) => {
            return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("Unable to verify account status"));
        }
    }

    abuse_limiter::gate(
        gate_store,
        &totp_limiter_key(user.id),
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
    )
    .await?;

    let secret = match user.two_fa_secret_plain() {
        Ok(Some(s)) => s,
        Ok(None) => {
            warn!(
                user_id = user.id,
                "login/totp: 2FA enabled but no secret stored"
            );
            return Err(ErrorResponse::new(ErrorCode::Unauthorized)
                .with_message("Invalid or expired login session"));
        }
        Err(e) => {
            warn!(user_id = user.id, error = %e, "login/totp: TOTP secret unreadable");
            return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("Unable to verify second factor"));
        }
    };

    let matched = twofa::verify_totp_code_now(&secret, &payload.code);
    let matched = match matched {
        Some(m) => m,
        None => {
            warn!(user_id = user.id, "login/totp: invalid TOTP code");
            settle_credential(gate_store, &totp_limiter_key(user.id), Attempt::Rejected).await;
            return Err(
                ErrorResponse::new(ErrorCode::Unauthorized).with_message("Invalid 2FA code")
            );
        }
    };

    if !twofa::is_fresh_counter(matched, user.two_fa_last_totp_counter) {
        warn!(
            user_id = user.id,
            matched_counter = matched,
            "login/totp: TOTP code replayed (counter already used)"
        );
        settle_credential(gate_store, &totp_limiter_key(user.id), Attempt::Rejected).await;
        return Err(ErrorResponse::new(ErrorCode::Unauthorized).with_message("Invalid 2FA code"));
    }
    let advanced = advance_totp_for_unchanged_user(db, &user, matched).await?;
    if !advanced {
        warn!(
            user_id = user.id,
            matched_counter = matched,
            "login/totp: TOTP lost the watermark race (concurrent advance); rejecting as replay"
        );
        return Err(ErrorResponse::new(ErrorCode::Unauthorized).with_message("Invalid 2FA code"));
    }

    let ip: Option<String> = None;
    let device: Option<String> = None;
    match auth
        .login_with_metadata(&user, device.clone(), ip.clone())
        .await
    {
        Ok(_) => {
            info!(
                user_id = user.id,
                "login/totp: TOTP verified, full session issued"
            );
            tracing::Span::current().record("result", "success");

            create_bound_session(db, auth, user.id, device, ip).await?;
            settle_credential(gate_store, &totp_limiter_key(user.id), Attempt::Succeeded).await;

            Ok(user)
        }
        Err(err) => {
            error!(error = %err, user_id = user.id, "login/totp: session creation failed");
            tracing::Span::current().record("result", "session_error");
            Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("An error occurred while logging in")
                .with_details(err.to_string()))
        }
    }
}

#[debug_handler(state = AppState)]
pub async fn pending_login(auth: AuthSession) -> Result<impl IntoResponse, ErrorResponse> {
    let body = crate::services::pending_login::response(&auth)
        .await?
        .unwrap_or_else(|| json!({ "status": "none" }));
    Ok((StatusCode::OK, Json(body)))
}

#[debug_handler]
pub async fn fresh_auth_status(
    State(state): State<AppState>,
    auth: AuthSession,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    let ready = crate::services::fresh_auth::available(&auth, &state.sea_db).await?;
    Ok(Json(
        json!({ "ready": ready, "has_password": user.password.is_some(), "two_fa_enabled": user.two_fa_enabled }),
    ))
}

#[debug_handler]
pub async fn reauthenticate(
    State(state): State<AppState>,
    auth: AuthSession,
    payload: ValidatedJson<V1ReauthenticatePayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    confirm_password_authentication(&state.sea_db, &state.gate_store, &auth, payload.0).await?;
    Ok(Json(json!({ "ready": true })))
}

pub async fn confirm_password_authentication(
    db: &DatabaseConnection,
    gate: &rux_request_gate::InMemoryStore,
    auth: &AuthSession,
    payload: V1ReauthenticatePayload,
) -> Result<(), ErrorResponse> {
    let owner = auth.user_required()?;
    let reauth_key = format!("reauth:{}", owner.id);
    abuse_limiter::gate(
        gate,
        &reauth_key,
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
    )
    .await?;
    let existing = user::Entity::find_by_id_with_404(db, owner.id).await?;
    if existing.session_auth_secret != owner.session_auth_secret {
        return Err(crate::services::fresh_auth::required());
    }
    let password_match = auth
        .backend()
        .authenticate_password(existing.email.clone(), payload.password)
        .await
        .map_err(ErrorResponse::from)?
        .filter(|user| {
            user.id == owner.id
                && user.session_auth_secret == existing.session_auth_secret
                && user.password == existing.password
                && user.two_fa_enabled == existing.two_fa_enabled
                && user.two_fa_secret == existing.two_fa_secret
        });
    let Some(authenticated) = password_match else {
        settle_credential(gate, &reauth_key, Attempt::Rejected).await;
        return Err(ErrorResponse::new(ErrorCode::InvalidCredentials));
    };
    if auth
        .backend()
        .check_ban(&owner.id)
        .await
        .map_err(ErrorResponse::from)?
        .is_banned()
    {
        return Err(ErrorResponse::new(ErrorCode::AccountLocked));
    }
    if authenticated.two_fa_enabled {
        let code = payload.code.ok_or_else(|| {
            ErrorResponse::new(ErrorCode::MissingRequiredField)
                .with_message("Authentication code required")
        })?;
        abuse_limiter::gate(
            gate,
            &totp_limiter_key(owner.id),
            ABUSE_LIMITER_CONFIG,
            FailureMode::Credential,
        )
        .await?;
        let second_factor = verify_current_second_factor(db, &authenticated, &code).await;
        settle_credential(
            gate,
            &totp_limiter_key(owner.id),
            abuse_limiter::attempt_of(&second_factor),
        )
        .await;
        second_factor?;
    }
    let current = user::Entity::find_by_id_with_404(db, owner.id).await?;
    if current.session_auth_secret != authenticated.session_auth_secret
        || current.password != authenticated.password
        || current.two_fa_enabled != authenticated.two_fa_enabled
        || current.two_fa_secret != authenticated.two_fa_secret
    {
        return Err(crate::services::fresh_auth::required());
    }
    settle_credential(gate, &reauth_key, Attempt::Succeeded).await;
    crate::services::fresh_auth::issue(auth, &current).await
}

#[debug_handler]
#[instrument(skip(state, payload), fields(user_id, result))]
pub async fn register(
    State(state): State<AppState>,
    ClientIp(secure_ip): ClientIp,
    native: Option<Extension<NativeClient>>,
    payload: ValidatedJson<V1RegisterPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let payload = payload.0;

    info!("User registration attempt");

    if native.is_none() {
        turnstile::verify_registration(
            payload.turnstile_token.as_deref(),
            Some(&secure_ip.to_string()),
        )
        .await?;
    }

    let email = crate::utils::email::normalize_email(&payload.email);

    let today = chrono::Utc::now().date_naive();
    let dob =
        crate::modules::auth_v1::validator::parse_date_of_birth(&payload.date_of_birth, today)
            .map_err(|_| {
                ErrorResponse::new(ErrorCode::InvalidInput)
                    .with_message("Enter a valid date of birth")
            })?;
    let is_minor = crate::modules::auth_v1::validator::is_minor_on(dob, today);

    if registration_admission::is_disposable_email(&email) {
        return Err(ErrorResponse::new(ErrorCode::InvalidInput)
            .with_message("Use a permanent email address"));
    }

    registration_admission::admit_creation(
        &state.gate_store,
        &secure_ip.to_string(),
        CreationCaps::configured(),
        chrono::Utc::now(),
    )
    .await?;

    let code = email_verification::Entity::generate_code();
    let code_hash = crate::utils::code_hash::hash_code(&state.secret_key, &code);

    let outcome =
        user::Entity::create(&state.sea_db, payload.into_new_user(is_minor), code_hash).await;

    match classify_register_outcome(outcome) {
        RegisterOutcome::Created(user) => {
            info!(user_id = user.id, "User registered successfully");
            tracing::Span::current().record("user_id", user.id);
            tracing::Span::current().record("result", "success");

            if matches!(crate::config::settings::is_production(), Ok(false)) {
                info!(
                    user_id = user.id,
                    verification_code = %code,
                    "DEV delivery: email-verification code (non-production build)"
                );
            } else {
                let app_state = state.clone();
                let user_id = user.id;
                let email_for_task = email.clone();
                let code_for_task = code.clone();
                tokio::spawn(async move {
                    if let Err(err) = send_email_verification_code(
                        &app_state.mailer,
                        &email_for_task,
                        &code_for_task,
                    )
                    .await
                    {
                        tracing::error!(user_id, "Failed to send verification email: {}", err);
                    }
                });
            }
        }
        RegisterOutcome::DuplicateEmail => {
            warn!("Registration on an existing email answered with the generic success envelope");
            tracing::Span::current().record("result", "duplicate_masked");
        }
        RegisterOutcome::Failed(err) => {
            warn!(error = ?err, "Registration failed");
            tracing::Span::current().record("result", "failure");
            return Err(registration_failure(err));
        }
    }

    Ok((StatusCode::CREATED, Json(register_accepted_body())))
}

enum RegisterOutcome {
    Created(user::Model),
    DuplicateEmail,
    Failed(ErrorResponse),
}

fn registration_failure(error: ErrorResponse) -> ErrorResponse {
    if error.code == ErrorCode::RateLimited {
        return error;
    }
    ErrorResponse::new(ErrorCode::InternalServerError)
        .with_message("Registration could not be completed at this time")
}

fn classify_register_outcome(outcome: Result<user::Model, ErrorResponse>) -> RegisterOutcome {
    match outcome {
        Ok(user) => RegisterOutcome::Created(user),
        Err(err) if err.code == ErrorCode::DuplicateEntry => RegisterOutcome::DuplicateEmail,
        Err(err) => RegisterOutcome::Failed(err),
    }
}

fn register_accepted_body() -> serde_json::Value {
    json!({ "message": "Registration accepted" })
}

#[debug_handler]
#[instrument(skip(state, auth, _payload), fields(user_id))]
pub async fn twofa_setup(
    State(state): State<AppState>,
    auth: AuthSession,
    _payload: OptionalValidatedJson<V1TwoFASetupPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    tracing::Span::current().record("user_id", user.id);
    let existing = user::Entity::find_by_id_with_404(&state.sea_db, user.id).await?;
    if existing.two_fa_enabled {
        let key_prefix = totp_setup_limiter_key(user.id);
        abuse_limiter::limiter(&state.gate_store, &key_prefix, ABUSE_LIMITER_CONFIG).await?;
    }
    crate::services::fresh_auth::consume(&auth, &state.sea_db).await?;
    let setup = prepare_twofa_setup(&state.sea_db, &existing).await?;
    let current = user::Entity::find_by_id_with_404(&state.sea_db, user.id).await?;
    crate::services::fresh_auth::issue_setup(&auth, &current).await?;
    Ok((StatusCode::OK, session_rotated_headers(false), Json(setup)))
}

pub async fn prepare_twofa_setup(
    db: &DatabaseConnection,
    existing: &user::Model,
) -> Result<serde_json::Value, ErrorResponse> {
    if existing.two_fa_enabled {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("Disable existing 2FA before setting up a replacement"));
    }
    let secret_b32 = twofa::generate_secret_base32(20).ok_or_else(|| {
        ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("Failed to generate 2FA secret")
    })?;
    let otpauth_url = twofa::build_otpauth_url(
        &existing.email,
        "Ruxlog",
        &secret_b32,
        twofa::DEFAULT_TOTP_DIGITS,
    );

    let backup_codes = twofa::generate_backup_codes(10).ok_or_else(|| {
        ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("Failed to generate backup codes")
    })?;
    let backup_hashes = {
        let codes_for_hash = backup_codes.clone();
        crate::services::password_work::run_authenticated(move || {
            twofa::hash_backup_codes(&codes_for_hash)
        })
        .await?
    };
    let backup_hashes_json = serde_json::json!(backup_hashes);

    let encrypted_secret = crate::utils::field_crypto::encrypt(&secret_b32).map_err(|_| {
        ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("Failed to protect 2FA secret")
    })?;
    let secret_matches = match &existing.two_fa_secret {
        Some(secret) => user::Column::TwoFaSecret.eq(secret.clone()),
        None => user::Column::TwoFaSecret.is_null(),
    };
    let counter_matches = match existing.two_fa_last_totp_counter {
        Some(counter) => user::Column::TwoFaLastTotpCounter.eq(counter),
        None => user::Column::TwoFaLastTotpCounter.is_null(),
    };
    let mut active: user::ActiveModel = existing.clone().into();
    active.two_fa_secret = sea_orm::Set(Some(encrypted_secret));
    active.two_fa_backup_codes = sea_orm::Set(Some(backup_hashes_json));
    active.updated_at = sea_orm::Set(chrono::Utc::now().fixed_offset());
    let changed = user::Entity::update_many()
        .set(active)
        .filter(user::Column::Id.eq(existing.id))
        .filter(user::Column::SessionAuthSecret.eq(existing.session_auth_secret.clone()))
        .filter(user::Column::TwoFaEnabled.eq(false))
        .filter(secret_matches)
        .filter(counter_matches)
        .exec(db)
        .await?;
    if changed.rows_affected != 1 {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("2FA state changed; try again"));
    }

    Ok(json!({
        "secret": secret_b32,
        "otpauth_url": otpauth_url,
        "backup_codes": backup_codes,
    }))
}

async fn advance_totp_for_unchanged_user(
    db: &DatabaseConnection,
    existing: &user::Model,
    new_counter: i64,
) -> Result<bool, ErrorResponse> {
    let factor_matches = match &existing.two_fa_secret {
        Some(secret) => user::Column::TwoFaSecret.eq(secret.clone()),
        None => user::Column::TwoFaSecret.is_null(),
    };
    let watermark = user::Column::TwoFaLastTotpCounter
        .is_null()
        .or(user::Column::TwoFaLastTotpCounter.lt(new_counter));
    let result = user::Entity::update_many()
        .col_expr(
            user::Column::TwoFaLastTotpCounter,
            sea_orm::sea_query::Expr::value(new_counter),
        )
        .filter(user::Column::Id.eq(existing.id))
        .filter(user::Column::SessionAuthSecret.eq(existing.session_auth_secret.clone()))
        .filter(user::Column::TwoFaEnabled.eq(existing.two_fa_enabled))
        .filter(factor_matches)
        .filter(watermark)
        .exec(db)
        .await?;
    Ok(result.rows_affected == 1)
}

async fn verify_current_second_factor(
    db: &DatabaseConnection,
    existing: &user::Model,
    code: &str,
) -> Result<(), ErrorResponse> {
    let secret = match existing.two_fa_secret_plain() {
        Ok(Some(s)) => s,
        Ok(None) => String::new(),
        Err(e) => {
            warn!(user_id = existing.id, error = %e, "second-factor gate: TOTP secret unreadable");
            String::new()
        }
    };
    let totp_matched = if secret.is_empty() {
        None
    } else {
        twofa::verify_totp_code_now(&secret, code)
    };
    let totp_fresh = match totp_matched {
        Some(matched) => twofa::is_fresh_counter(matched, existing.two_fa_last_totp_counter),
        None => false,
    };

    if totp_fresh {
        let matched = totp_matched.expect("totp_matched is Some when totp_fresh");
        let advanced = advance_totp_for_unchanged_user(db, existing, matched).await?;
        if !advanced {
            warn!(
                user_id = existing.id,
                matched_counter = matched,
                "second-factor gate lost the watermark race (concurrent advance); rejecting as replay"
            );
            return Err(ErrorResponse::new(ErrorCode::InvalidToken)
                .with_message("Invalid 2FA or backup code"));
        }
        return Ok(());
    }

    if let Some(stored) = &existing.two_fa_backup_codes {
        let stored_vec: Vec<String> =
            serde_json::from_value(stored.clone()).unwrap_or_else(|_| vec![]);
        let updated_hashes = {
            let stored_clone = stored_vec;
            let code_clone = code.to_string();
            crate::services::password_work::run_authenticated(move || {
                twofa::consume_backup_code(&stored_clone, &code_clone)
            })
            .await?
        };
        if let Some(updated_hashes) = updated_hashes {
            let factor_matches = match &existing.two_fa_secret {
                Some(secret) => user::Column::TwoFaSecret.eq(secret.clone()),
                None => user::Column::TwoFaSecret.is_null(),
            };
            let changed = user::Entity::update_many()
                .col_expr(
                    user::Column::TwoFaBackupCodes,
                    sea_orm::sea_query::Expr::value(json!(updated_hashes)),
                )
                .filter(user::Column::Id.eq(existing.id))
                .filter(user::Column::SessionAuthSecret.eq(existing.session_auth_secret.clone()))
                .filter(user::Column::TwoFaEnabled.eq(existing.two_fa_enabled))
                .filter(factor_matches)
                .filter(user::Column::TwoFaBackupCodes.eq(stored.clone()))
                .exec(db)
                .await?;
            if changed.rows_affected == 1 {
                return Ok(());
            }
        }
    }

    Err(ErrorResponse::new(ErrorCode::InvalidToken).with_message("Invalid 2FA or backup code"))
}

async fn enable_twofa_for_unchanged_user(
    db: &DatabaseConnection,
    existing: &user::Model,
    backup_hashes: Option<Vec<String>>,
) -> Result<user::Model, ErrorResponse> {
    let factor_matches = match &existing.two_fa_secret {
        Some(secret) => user::Column::TwoFaSecret.eq(secret.clone()),
        None => user::Column::TwoFaSecret.is_null(),
    };
    let mut update = user::Entity::update_many()
        .col_expr(
            user::Column::TwoFaEnabled,
            sea_orm::sea_query::Expr::value(true),
        )
        .col_expr(
            user::Column::UpdatedAt,
            sea_orm::sea_query::Expr::value(chrono::Utc::now().fixed_offset()),
        )
        .filter(user::Column::Id.eq(existing.id))
        .filter(user::Column::SessionAuthSecret.eq(existing.session_auth_secret.clone()))
        .filter(user::Column::TwoFaEnabled.eq(existing.two_fa_enabled))
        .filter(factor_matches);
    if let Some(hashes) = backup_hashes {
        let stored = existing
            .two_fa_backup_codes
            .clone()
            .ok_or_else(|| ErrorResponse::new(ErrorCode::InvalidToken))?;
        update = update
            .col_expr(
                user::Column::TwoFaBackupCodes,
                sea_orm::sea_query::Expr::value(json!(hashes)),
            )
            .filter(user::Column::TwoFaBackupCodes.eq(stored));
    }
    if update.exec(db).await?.rows_affected != 1 {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("2FA state changed; try again"));
    }
    user::Entity::find_by_id_with_404(db, existing.id).await
}

#[debug_handler]
pub async fn twofa_verify(
    State(state): State<AppState>,
    mut auth: AuthSession,
    payload: ValidatedJson<V1TwoFAVerifyPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user_id = auth.user_required()?.id;
    let payload = payload.0;

    let totp_key = totp_limiter_key(user_id);
    abuse_limiter::gate(
        &state.gate_store,
        &totp_key,
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
    )
    .await?;
    let outcome = twofa_verify_inner(&state, &mut auth, user_id, payload).await;
    settle_credential(
        &state.gate_store,
        &totp_key,
        abuse_limiter::attempt_of(&outcome),
    )
    .await;
    outcome
}

async fn twofa_verify_inner(
    state: &AppState,
    auth: &mut AuthSession,
    user_id: i32,
    payload: V1TwoFAVerifyPayload,
) -> Result<impl IntoResponse, ErrorResponse> {
    let existing = user::Entity::find_by_id_with_404(&state.sea_db, user_id).await?;
    if !existing.two_fa_enabled
        && !crate::services::fresh_auth::setup_available(auth, &state.sea_db).await?
    {
        return Err(crate::services::fresh_auth::required());
    }
    let secret = match existing.two_fa_secret_plain() {
        Ok(Some(s)) => s,
        Ok(None) => {
            return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
                .with_message("2FA not initialized"))
        }
        Err(e) => {
            warn!(user_id = existing.id, error = %e, "2fa/verify: TOTP secret unreadable");
            return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("Unable to verify second factor"));
        }
    };

    let totp_counter = twofa::verify_totp_code_now(&secret, &payload.code);

    if let Some(matched) = totp_counter {
        if twofa::is_fresh_counter(matched, existing.two_fa_last_totp_counter) {
            let advanced =
                advance_totp_for_unchanged_user(&state.sea_db, &existing, matched).await?;
            if !advanced {
                warn!(
                    user_id = user_id,
                    matched_counter = matched,
                    "TOTP code lost the watermark race (concurrent advance); rejecting as replay"
                );
                return Err(
                    ErrorResponse::new(ErrorCode::InvalidToken).with_message("Invalid 2FA code")
                );
            }
            if !existing.two_fa_enabled {
                crate::services::fresh_auth::consume_setup(auth, &state.sea_db).await?;
            }
            let updated = enable_twofa_for_unchanged_user(&state.sea_db, &existing, None).await?;
            let rotated = rotate_session_after_trust_change(&state.sea_db, auth).await?;
            return Ok((
                StatusCode::OK,
                session_rotated_headers(rotated),
                Json(json!(updated)),
            ));
        } else {
            warn!(
                user_id = user_id,
                matched_counter = matched,
                "TOTP code replayed (counter already used); rejecting"
            );
            return Err(
                ErrorResponse::new(ErrorCode::InvalidToken).with_message("Invalid 2FA code")
            );
        }
    }

    if let Some(backup_code) = payload.backup_code {
        if let Some(stored) = &existing.two_fa_backup_codes {
            let stored_vec: Vec<String> =
                serde_json::from_value(stored.clone()).unwrap_or_else(|_| vec![]);
            let consume_result = {
                let stored_clone = stored_vec;
                let code_clone = backup_code.clone();
                crate::services::password_work::run(move || {
                    twofa::consume_backup_code(&stored_clone, &code_clone)
                })
                .await?
            };
            if let Some(updated_hashes) = consume_result {
                if !existing.two_fa_enabled {
                    crate::services::fresh_auth::consume_setup(auth, &state.sea_db).await?;
                }
                let updated =
                    enable_twofa_for_unchanged_user(&state.sea_db, &existing, Some(updated_hashes))
                        .await?;
                let rotated = rotate_session_after_trust_change(&state.sea_db, auth).await?;
                return Ok((
                    StatusCode::OK,
                    session_rotated_headers(rotated),
                    Json(json!(updated)),
                ));
            }
        }
    }

    Err(ErrorResponse::new(ErrorCode::InvalidToken).with_message("Invalid 2FA code"))
}

#[debug_handler]
pub async fn twofa_disable(
    State(state): State<AppState>,
    mut auth: AuthSession,
    payload: ValidatedJson<V1TwoFADisablePayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user_id = auth.user_required()?.id;
    let payload = payload.0;

    let totp_key = totp_limiter_key(user_id);
    abuse_limiter::gate(
        &state.gate_store,
        &totp_key,
        ABUSE_LIMITER_CONFIG,
        FailureMode::Credential,
    )
    .await?;
    let outcome = twofa_disable_inner(&state, &mut auth, user_id, payload).await;
    settle_credential(
        &state.gate_store,
        &totp_key,
        abuse_limiter::attempt_of(&outcome),
    )
    .await;
    outcome
}

async fn twofa_disable_inner(
    state: &AppState,
    auth: &mut AuthSession,
    user_id: i32,
    payload: V1TwoFADisablePayload,
) -> Result<impl IntoResponse, ErrorResponse> {
    let existing = user::Entity::find_by_id_with_404(&state.sea_db, user_id).await?;

    if existing.two_fa_enabled {
        let Some(code) = payload.code.clone() else {
            return Err(ErrorResponse::new(ErrorCode::MissingRequiredField)
                .with_message("code is required"));
        };
        verify_current_second_factor(&state.sea_db, &existing, &code).await?;
    }

    crate::services::fresh_auth::consume(auth, &state.sea_db).await?;

    let factor_matches = match &existing.two_fa_secret {
        Some(secret) => user::Column::TwoFaSecret.eq(secret.clone()),
        None => user::Column::TwoFaSecret.is_null(),
    };
    let changed = user::Entity::update_many()
        .col_expr(
            user::Column::TwoFaEnabled,
            sea_orm::sea_query::Expr::value(false),
        )
        .col_expr(
            user::Column::TwoFaSecret,
            sea_orm::sea_query::Expr::value(Option::<String>::None),
        )
        .col_expr(
            user::Column::TwoFaBackupCodes,
            sea_orm::sea_query::Expr::value(Option::<serde_json::Value>::None),
        )
        .col_expr(
            user::Column::UpdatedAt,
            sea_orm::sea_query::Expr::value(chrono::Utc::now().fixed_offset()),
        )
        .filter(user::Column::Id.eq(existing.id))
        .filter(user::Column::SessionAuthSecret.eq(existing.session_auth_secret.clone()))
        .filter(user::Column::TwoFaEnabled.eq(existing.two_fa_enabled))
        .filter(factor_matches)
        .exec(&state.sea_db)
        .await?;
    if changed.rows_affected != 1 {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("2FA state changed; try again"));
    }
    let updated = user::Entity::find_by_id_with_404(&state.sea_db, existing.id).await?;

    let rotated = rotate_session_after_trust_change(&state.sea_db, auth).await?;

    Ok((
        StatusCode::OK,
        session_rotated_headers(rotated),
        Json(json!(updated)),
    ))
}

#[debug_handler]
pub async fn sessions_list(
    State(state): State<AppState>,
    auth: AuthSession,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    let page = 1;

    let current_audit_id = match auth.session().id() {
        Some(id) => {
            auth.backend()
                .lookup_session_mapping_by_tower(&state.sea_db, &id.to_string())
                .await
        }
        None => None,
    };

    match user_session::Entity::list_by_user(&state.sea_db, user.id, Some(page)).await {
        Ok(result) => {
            let data = sessions_list_payload(result.data, current_audit_id);
            Ok((
                StatusCode::OK,
                Json(json!({
                    "data": data,
                    "total": result.total,
                    "page": page,
                })),
            ))
        }
        Err(err) => Err(err),
    }
}

fn sessions_list_payload(
    rows: Vec<user_session::Model>,
    current_audit_id: Option<i32>,
) -> Vec<serde_json::Value> {
    rows.into_iter()
        .filter(|row| row.revoked_at.is_none())
        .map(|row| {
            let is_current = Some(row.id) == current_audit_id;
            annotate_session_row(row, is_current)
        })
        .collect()
}

fn annotate_session_row(row: user_session::Model, is_current: bool) -> serde_json::Value {
    let mut v = serde_json::to_value(&row).unwrap_or(serde_json::Value::Null);
    if let Some(obj) = v.as_object_mut() {
        obj.insert("isCurrent".to_string(), serde_json::Value::Bool(is_current));
    }
    v
}

#[debug_handler]
pub async fn sessions_terminate(
    State(state): State<AppState>,
    auth: AuthSession,
    Path(id): Path<i32>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user_id = auth.user.as_ref().map(|u| u.id).unwrap_or(0);

    let _existing = match user_session::Entity::find_by_id(id)
        .one(&state.sea_db)
        .await
    {
        Ok(Some(model)) if model.user_id == user_id => model,
        Ok(Some(_)) => return Err(ErrorResponse::new(ErrorCode::Unauthorized)),
        Ok(None) => return Err(ErrorResponse::new(ErrorCode::RecordNotFound)),
        Err(err) => return Err(err.into()),
    };
    terminate_session(&state, &auth, id).await?;
    Ok((
        StatusCode::OK,
        Json(json!({ "message": "Session terminated" })),
    ))
}

pub(crate) async fn terminate_session(
    state: &AppState,
    auth: &AuthSession,
    id: i32,
) -> Result<(), ErrorResponse> {
    user_session::Entity::revoke(&state.sea_db, id).await?;

    {
        if let Some(tower_sid) = auth
            .backend()
            .lookup_tower_by_audit_id(&state.sea_db, id)
            .await
        {
            auth.backend().terminate(&tower_sid).await;
            if let Err(e) = auth
                .backend()
                .clear_session_mapping(&state.sea_db, &tower_sid)
                .await
            {
                warn!(
                    error = ?e,
                    session_id = id,
                    "sessions_terminate: failed to clear durable binding"
                );
            }
        } else {
            warn!(
                session_id = id,
                "No durable tower-session binding for session; live record could not be DEL'd — cookie valid until 14-day expiry (revoked_at is audit-only)"
            );
        }
        Ok(())
    }
}

pub(crate) const SESSION_ROTATED: HeaderName = HeaderName::from_static("x-eq-session-rotated");

pub(crate) fn session_rotated_headers(rotated: bool) -> HeaderMap {
    let mut h = HeaderMap::new();
    if rotated {
        h.insert(SESSION_ROTATED, HeaderValue::from_static("1"));
    }
    h
}

pub(crate) async fn create_bound_session(
    db: &DatabaseConnection,
    auth: &mut AuthSession,
    user_id: i32,
    device: Option<String>,
    ip: Option<String>,
) -> Result<(), ErrorResponse> {
    let audit_row = match user_session::Entity::create(
        db,
        user_session::NewUserSession::new(user_id, device, ip),
    )
    .await
    {
        Ok(row) => row,
        Err(err) => {
            error!(error = ?err, user_id, "session audit row creation failed; destroying tower session (fail-closed)");
            let _ = auth.logout().await;
            return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("An error occurred while logging in"));
        }
    };

    if let Err(err) = auth.session().save().await {
        error!(error = %err, user_id, audit_row_id = audit_row.id, "tower session save failed; revoking audit row (fail-closed)");
        let _ = user_session::Entity::revoke(db, audit_row.id).await;
        return Err(ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("An error occurred while logging in"));
    }

    let tower_sid = match auth.session().id() {
        Some(id) => id.to_string(),
        None => {
            warn!(user_id, audit_row_id = audit_row.id, "tower session id missing after save; revoking audit row and deleting tower session (fail-closed)");
            let _ = user_session::Entity::revoke(db, audit_row.id).await;
            let _ = auth.session().delete().await;
            return Err(ErrorResponse::new(ErrorCode::InternalServerError)
                .with_message("An error occurred while logging in"));
        }
    };

    let record = auth
        .backend()
        .record_session_mapping(db, audit_row.id, &tower_sid)
        .await;
    if let Err(err) = record {
        error!(error = ?err, user_id, audit_row_id = audit_row.id, "durable session binding failed; destroying tower session (fail-closed)");
        let _ = user_session::Entity::revoke(db, audit_row.id).await;
        let _ = auth.logout().await;
        return Err(ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("An error occurred while logging in"));
    }

    let current = user::Entity::find_by_id_with_404(db, user_id).await?;
    if let Err(err) = crate::services::fresh_auth::issue(auth, &current).await {
        let _ = user_session::Entity::revoke(db, audit_row.id).await;
        let _ = auth.logout().await;
        return Err(err);
    }
    if let Err(err) = crate::middlewares::auth_marker::stage_login(auth.session()).await {
        warn!(error = %err, user_id, "login marker not staged; reader cache falls back to the no-marker path");
    }
    Ok(())
}

async fn rotate_session_after_trust_change(
    db: &DatabaseConnection,
    auth: &mut AuthSession,
) -> Result<bool, ErrorResponse> {
    let old_tower = auth.session().id().map(|id| id.to_string());

    if let Err(err) = auth.session().cycle_id().await {
        warn!(error = %err, "F#16: failed to rotate session id at trust transition; CSRF token NOT rebound");
        return Ok(false);
    }
    if let Err(err) = auth.session().save().await {
        warn!(error = %err, "F#16: failed to persist rotated session id at trust transition");
        return Ok(false);
    }

    let new_tower = match auth.session().id() {
        Some(id) => id.to_string(),
        None => return Ok(false),
    };

    let Some(old) = old_tower else {
        return Ok(true);
    };

    let audit_id = auth
        .backend()
        .lookup_session_mapping_by_tower(db, &old)
        .await;
    let Some(audit_id) = audit_id else {
        warn!("W8e: no durable binding for prior tower id at rotation; session rotated, binding not moved (reconciled at boot)");
        return Ok(true);
    };

    if let Err(err) = auth
        .backend()
        .replace_session_mapping(db, audit_id, &old, &new_tower)
        .await
    {
        warn!(error = %err, audit_id, "W8e: durable binding replace failed; destroying rotated session (fail-closed)");
        let _ = user_session::Entity::revoke(db, audit_id).await;
        let _ = auth.backend().clear_session_mapping(db, &old).await;
        let _ = auth.session().delete().await;
        return Err(ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("Session rotation could not be completed"));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::annotate_session_row;
    use super::sessions_list_payload;
    use super::totp_limiter_key;
    use super::totp_setup_limiter_key;
    use super::verify_current_second_factor;
    use super::ABUSE_LIMITER_CONFIG;
    use super::{classify_register_outcome, register_accepted_body, RegisterOutcome};

    use axum::http::StatusCode;

    use crate::error::{ErrorCode, ErrorResponse};
    use crate::utils::twofa;

    fn sample_row(id: i32) -> crate::db::sea_models::user_session::Model {
        crate::db::sea_models::user_session::Model {
            id,
            user_id: 100,
            device: Some(format!("dev-{id}")),
            ip_address: None,
            last_seen: chrono::Utc::now().fixed_offset(),
            revoked_at: None,
            device_id: None,
        }
    }

    fn sample_revoked_row(id: i32) -> crate::db::sea_models::user_session::Model {
        crate::db::sea_models::user_session::Model {
            revoked_at: Some(chrono::Utc::now().fixed_offset()),
            ..sample_row(id)
        }
    }

    #[test]
    fn annotate_session_row_marks_current_for_matching_audit_id() {
        let v = annotate_session_row(sample_row(7), true);
        assert_eq!(v["isCurrent"], serde_json::Value::Bool(true));
        assert_eq!(v["id"], 7, "audit row id must be present as the public id");
    }

    #[test]
    fn annotate_session_row_marks_non_current_for_other_audit_id() {
        let v = annotate_session_row(sample_row(7), false);
        assert_eq!(v["isCurrent"], serde_json::Value::Bool(false));
    }

    #[test]
    fn annotate_session_row_never_exposes_tower_session_id() {
        let v = annotate_session_row(sample_row(1), true);
        let obj = v.as_object().expect("row must serialize to a JSON object");
        assert!(
            !obj.contains_key("tower_session_id") && !obj.contains_key("towerSessionId"),
            "opaque tower session id must not appear in sessions_list response"
        );
    }

    #[test]
    fn sessions_iscurrent_marks_exactly_the_current_row() {
        let rows = vec![sample_row(1), sample_row(2), sample_row(3)];
        let current_audit_id: Option<i32> = Some(2);
        let annotated: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|r| {
                let is_current = Some(r.id) == current_audit_id;
                annotate_session_row(r, is_current)
            })
            .collect();
        let currents: Vec<&serde_json::Value> = annotated
            .iter()
            .filter(|v| v["isCurrent"] == serde_json::Value::Bool(true))
            .collect();
        assert_eq!(currents.len(), 1, "exactly one row must be current");
        assert_eq!(currents[0]["id"], 2);

        let rows = vec![sample_row(10), sample_row(11)];
        let annotated: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|r| annotate_session_row(r, false))
            .collect();
        assert!(
            annotated
                .iter()
                .all(|v| v["isCurrent"] == serde_json::Value::Bool(false)),
            "no row is current when current_audit_id is None"
        );
    }

    #[test]
    fn sessions_list_payload_excludes_revoked_sessions() {
        let rows = vec![
            sample_row(1),
            sample_revoked_row(2),
            sample_row(3),
            sample_revoked_row(4),
        ];
        let payload = sessions_list_payload(rows, None);
        let ids: Vec<i64> = payload.iter().filter_map(|v| v["id"].as_i64()).collect();
        assert_eq!(ids, vec![1, 3], "revoked sessions must be filtered out");
        assert!(
            payload.iter().all(|v| v["revoked_at"].is_null()),
            "no row in the payload should carry a revoked_at value once filtered"
        );
    }

    #[test]
    fn sessions_list_payload_keeps_active_sessions_and_marks_current() {
        let rows = vec![sample_row(10), sample_row(11), sample_revoked_row(12)];
        let payload = sessions_list_payload(rows, Some(11));
        let ids: Vec<i64> = payload.iter().filter_map(|v| v["id"].as_i64()).collect();
        assert_eq!(ids, vec![10, 11], "active sessions are retained");
        let current = payload
            .iter()
            .filter(|v| v["isCurrent"] == serde_json::Value::Bool(true))
            .collect::<Vec<_>>();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0]["id"], 11);
    }

    #[test]
    fn sessions_list_payload_empty_when_all_revoked() {
        let rows = vec![sample_revoked_row(1), sample_revoked_row(2)];
        let payload = sessions_list_payload(rows, Some(1));
        assert!(payload.is_empty(), "no active rows means no payload");
    }

    fn registered_user_model() -> crate::db::sea_models::user::Model {
        crate::db::sea_models::user::Model {
            id: 7,
            name: "New User".to_string(),
            email: "new@example.com".to_string(),
            password: None,
            avatar_id: None,
            is_verified: false,
            role: crate::db::sea_models::user::UserRole::User,
            two_fa_enabled: false,
            two_fa_secret: None,
            two_fa_backup_codes: None,
            two_fa_last_totp_counter: None,
            google_id: None,
            oauth_provider: None,
            session_auth_secret: "s".repeat(64),
            verification_identity_hash: None,
            is_minor: false,
            age_declared_at: None,
            created_at: chrono::Utc::now().fixed_offset(),
            updated_at: chrono::Utc::now().fixed_offset(),
        }
    }

    #[test]
    fn register_classify_routes_only_duplicate_entry_to_masked_arm() {
        assert!(matches!(
            classify_register_outcome(Err(ErrorResponse::new(ErrorCode::DuplicateEntry))),
            RegisterOutcome::DuplicateEmail
        ));
        assert!(matches!(
            classify_register_outcome(Err(ErrorResponse::new(ErrorCode::QueryError))),
            RegisterOutcome::Failed(_)
        ));
        assert!(matches!(
            classify_register_outcome(Err(ErrorResponse::new(ErrorCode::InternalServerError))),
            RegisterOutcome::Failed(_)
        ));
        assert!(matches!(
            classify_register_outcome(Ok(registered_user_model())),
            RegisterOutcome::Created(_)
        ));
    }

    #[test]
    fn saturated_registration_preserves_password_admission_rate_limit() {
        let error: ErrorResponse = crate::services::password_work::PasswordWorkError::Busy.into();
        let RegisterOutcome::Failed(error) = classify_register_outcome(Err(error)) else {
            panic!("password saturation must be a registration failure");
        };
        assert_eq!(super::registration_failure(error).code.status_code(), 429);
    }

    #[test]
    fn registration_database_failure_remains_sanitized() {
        let error = ErrorResponse::new(ErrorCode::QueryError)
            .with_message("private database diagnostic")
            .with_context(serde_json::json!({"private": "database"}));
        let response = super::registration_failure(error);
        assert_eq!(response.code.status_code(), 500);
        assert!(!response.message.contains("private"));
        assert!(response.context.is_none());
    }

    #[test]
    fn register_duplicate_and_fresh_produce_identical_status_and_body() {
        let respond = |outcome: RegisterOutcome| match outcome {
            RegisterOutcome::Created(_) | RegisterOutcome::DuplicateEmail => {
                (StatusCode::CREATED, register_accepted_body())
            }
            RegisterOutcome::Failed(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, serde_json::Value::Null)
            }
        };

        let fresh = respond(classify_register_outcome(Ok(registered_user_model())));
        let duplicate = respond(classify_register_outcome(Err(ErrorResponse::new(
            ErrorCode::DuplicateEntry,
        ))));

        assert_eq!(fresh.0, duplicate.0, "status code must not be an oracle");
        assert_eq!(
            fresh.1, duplicate.1,
            "body must be byte-identical, not just same shape"
        );
        assert_eq!(fresh.0, StatusCode::CREATED);

        let obj = fresh
            .1
            .as_object()
            .expect("register envelope must be a JSON object");
        assert!(
            !obj.contains_key("id") && !obj.contains_key("email") && !obj.contains_key("name"),
            "register response must not echo account data"
        );
    }

    #[test]
    fn register_accepted_body_is_stable_across_calls() {
        assert_eq!(
            serde_json::to_string(&register_accepted_body()).unwrap(),
            serde_json::to_string(&register_accepted_body()).unwrap()
        );
    }

    fn enrolled_user(
        hashed_backup_codes: Option<Vec<String>>,
    ) -> crate::db::sea_models::user::Model {
        crate::db::sea_models::user::Model {
            id: 42,
            name: "Enrolled".to_string(),
            email: "enrolled@example.com".to_string(),
            password: None,
            avatar_id: None,
            is_verified: true,
            role: crate::db::sea_models::user::UserRole::User,
            two_fa_enabled: true,
            two_fa_secret: None,
            two_fa_backup_codes: hashed_backup_codes.map(|codes| serde_json::json!(codes)),
            two_fa_last_totp_counter: None,
            google_id: None,
            oauth_provider: None,
            session_auth_secret: "s".repeat(64),
            verification_identity_hash: None,
            is_minor: false,
            age_declared_at: None,
            created_at: chrono::Utc::now().fixed_offset(),
            updated_at: chrono::Utc::now().fixed_offset(),
        }
    }

    async fn schemaless_db() -> sea_orm::DatabaseConnection {
        sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite connects")
    }

    #[tokio::test]
    async fn second_factor_gate_accepts_current_backup_code() {
        use migration::{Migrator, MigratorTrait};
        use sea_orm::ActiveModelTrait;
        let db = schemaless_db().await;
        Migrator::up(&db, None).await.unwrap();
        let codes = twofa::generate_backup_codes(3).expect("CSPRNG available");
        let model = enrolled_user(Some(twofa::hash_backup_codes(&codes)));
        let active: crate::db::sea_models::user::ActiveModel = model.into();
        let model = active.reset_all().insert(&db).await.unwrap();
        verify_current_second_factor(&db, &model, &codes[1])
            .await
            .expect("a valid current backup code must pass the gate");
    }

    #[tokio::test]
    async fn second_factor_gate_rejects_wrong_code() {
        let db = schemaless_db().await;
        let codes = twofa::generate_backup_codes(3).expect("CSPRNG available");
        let model = enrolled_user(Some(twofa::hash_backup_codes(&codes)));
        let err = verify_current_second_factor(&db, &model, "WRONG-CODE-0000")
            .await
            .expect_err("a wrong code must be rejected");
        assert_eq!(err.code, ErrorCode::InvalidToken);
    }

    #[tokio::test]
    async fn second_factor_gate_fails_closed_with_nothing_stored() {
        let db = schemaless_db().await;
        let model = enrolled_user(None);
        let err = verify_current_second_factor(&db, &model, "123456")
            .await
            .expect_err("no secret and no backup codes must fail closed");
        assert_eq!(err.code, ErrorCode::InvalidToken);
    }

    #[test]
    fn setup_limiter_key_is_distinct_from_shared_totp_key() {
        assert_eq!(totp_limiter_key(42), "totp:42");
        assert_eq!(totp_setup_limiter_key(42), "totp_setup:42");
        assert_ne!(
            totp_limiter_key(42),
            totp_setup_limiter_key(42),
            "setup must not share the login/verify/disable limiter key"
        );
    }

    #[tokio::test]
    async fn failed_setups_never_touch_the_login_totp_budget() {
        let store = rux_request_gate::InMemoryStore::default();
        let user_id = 42;

        let attempts = ABUSE_LIMITER_CONFIG.block_retry_limit + 1;
        let mut saw_block = false;
        for _ in 0..attempts {
            let blocked = crate::services::abuse_limiter::limiter(
                &store,
                &totp_setup_limiter_key(user_id),
                ABUSE_LIMITER_CONFIG,
            )
            .await
            .is_err();
            saw_block = saw_block || blocked;
        }
        assert!(saw_block, "setup attempts must trip their own limiter");

        crate::services::abuse_limiter::limiter(
            &store,
            &totp_limiter_key(user_id),
            ABUSE_LIMITER_CONFIG,
        )
        .await
        .expect("login/verify TOTP budget must be untouched by setup attempts");
    }
}
