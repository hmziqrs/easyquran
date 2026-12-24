#![allow(dead_code)]

mod reading_common;

use axum::{
    body::Body,
    extract::State,
    http::{header, Request, StatusCode},
};
use migration::{Migrator, MigratorTrait};
use reading_common::{login_cookie, router_with_state, seed_user, state};
use ruxlog::db::sea_models::{forgot_password, user, user_oauth_identity, user_session};
use ruxlog::middlewares::native_session::mark_native_session;
use ruxlog::modules::{
    apple_auth_v1, auth_v1, discord_auth_v1, facebook_auth_v1, github_auth_v1, google_auth_v1,
};
use ruxlog::services::auth::{AuthBackend, AuthSession};
use ruxlog::services::oauth::{login::finish_oauth_login_with_db, OAuthProvider};
use ruxlog::services::pending_login;
use ruxlog::state::AppState;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, Set};
use tower::ServiceExt;
use tower_sessions::{session::Id, Session, SessionStore};

const SECRET: &str = "JBSWY3DPEHPK3PXP";

async fn migrated_state() -> AppState {
    let _ = ruxlog::utils::field_crypto::set_key(&[0x6b; 32]);
    let state = state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    state
}

async fn request(state: &AppState, id: Option<Id>) -> AuthSession {
    let backend = AuthBackend::new(
        &state.sea_db,
        state.session_store.clone(),
        state.revoked_sessions.clone(),
    );
    let session = Session::new(id, state.session_store.clone(), None);
    AuthSession::new(backend, session).await
}

async fn signed_in(state: &AppState, owner: &user::Model) -> Id {
    let mut auth = request(state, None).await;
    finish_oauth_login_with_db(&state.sea_db, &mut auth, owner, OAuthProvider::Google)
        .await
        .unwrap();
    auth.session().save().await.unwrap();
    auth.session().id().unwrap()
}

#[tokio::test]
async fn unverified_account_cannot_plant_a_second_factor_or_a_linked_identity() {
    let state = migrated_state().await;
    let mut owner: user::ActiveModel = seed_user(&state, "planter").await.into();
    owner.is_verified = Set(false);
    let owner = owner.update(&state.sea_db).await.unwrap();
    let cookie = login_cookie(&state, &owner).await;

    for (routes, path) in [
        (auth_v1::routes(), "/2fa/setup"),
        (auth_v1::routes(), "/2fa/verify"),
        (auth_v1::routes(), "/2fa/disable"),
        (google_auth_v1::routes(), "/link"),
        (google_auth_v1::routes(), "/token/link"),
        (github_auth_v1::routes(), "/link"),
        (github_auth_v1::routes(), "/native/link"),
        (discord_auth_v1::routes(), "/link"),
        (discord_auth_v1::routes(), "/token/link"),
        (apple_auth_v1::routes(), "/token/link"),
        (facebook_auth_v1::routes(), "/token/link"),
    ] {
        let call = Request::post(path)
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap();
        let response = router_with_state(state.clone(), routes)
            .oneshot(call)
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn password_reset_drops_credentials_planted_only_on_an_unverified_account() {
    for verified in [false, true] {
        let state = migrated_state().await;
        let mut owner: user::ActiveModel = seed_user(&state, "owner").await.into();
        owner.is_verified = Set(verified);
        owner.two_fa_enabled = Set(true);
        owner.two_fa_secret = Set(Some(SECRET.into()));
        let owner = owner.update(&state.sea_db).await.unwrap();
        user_oauth_identity::Entity::link(
            &state.sea_db,
            user_oauth_identity::NewOauthIdentity {
                user_id: owner.id,
                provider: "github".into(),
                provider_user_id: "planted".into(),
                created_at: chrono::Utc::now().fixed_offset(),
            },
        )
        .await
        .unwrap();

        forgot_password::Entity::reset(
            &state.sea_db,
            owner.id,
            "a-brand-new-password".into(),
            &owner.session_auth_secret,
        )
        .await
        .unwrap();

        let after = user::Entity::find_by_id(owner.id)
            .one(&state.sea_db)
            .await
            .unwrap()
            .unwrap();
        let identities = user_oauth_identity::Entity::list_for_user(&state.sea_db, owner.id)
            .await
            .unwrap();
        assert_eq!(after.two_fa_enabled, verified);
        assert_eq!(after.two_fa_secret.is_some(), verified);
        assert_eq!(identities.len(), usize::from(verified));
    }
}

#[tokio::test]
async fn a_late_save_cannot_revive_a_signed_out_session() {
    let state = migrated_state().await;
    let owner = seed_user(&state, "late-save").await;
    let id = signed_in(&state, &owner).await;
    let in_flight = request(&state, Some(id)).await;
    assert!(in_flight.user.is_some());

    let logout = request(&state, Some(id)).await;
    assert!(auth_v1::controller::log_out(State(state.clone()), logout)
        .await
        .is_ok());
    in_flight.session().insert("late", true).await.unwrap();
    in_flight.session().save().await.unwrap();

    assert!(request(&state, Some(id)).await.user.is_none());
}

#[tokio::test]
async fn signed_in_two_factor_owner_can_finish_a_provider_confirmation() {
    let state = migrated_state().await;
    let owner = seed_user(&state, "confirm").await;
    let old = signed_in(&state, &owner).await;
    let mut enrolled: user::ActiveModel = owner.into();
    enrolled.two_fa_enabled = Set(true);
    enrolled.two_fa_secret = Set(Some(SECRET.into()));
    let enrolled = enrolled.update(&state.sea_db).await.unwrap();

    let pending = signed_in_pending(&state, &enrolled, old).await;
    let mut factor = request(&state, Some(pending)).await;
    assert!(factor.user.is_none());
    let body = pending_login::response(&factor).await.unwrap().unwrap();
    let code = ruxlog::utils::twofa::generate_totp_code_now(
        SECRET,
        ruxlog::utils::twofa::DEFAULT_TOTP_DIGITS,
    )
    .unwrap();
    auth_v1::controller::complete_pending_totp_login(
        &state.sea_db,
        &state.gate_store,
        &mut factor,
        auth_v1::validator::V1LoginTotpPayload {
            totp_token: body["totp_token"].as_str().unwrap().to_string(),
            code,
        },
    )
    .await
    .unwrap();

    assert!(request(&state, Some(old)).await.user.is_none());
    let live = user_session::Entity::find()
        .filter(user_session::Column::RevokedAt.is_null())
        .count(&state.sea_db)
        .await
        .unwrap();
    assert_eq!(live, 1);
}

async fn signed_in_pending(state: &AppState, owner: &user::Model, current: Id) -> Id {
    let mut confirm = request(state, Some(current)).await;
    finish_oauth_login_with_db(&state.sea_db, &mut confirm, owner, OAuthProvider::Google)
        .await
        .unwrap();
    confirm.session().save().await.unwrap();
    let pending = confirm.session().id().unwrap();
    assert_ne!(pending, current);
    pending
}

#[tokio::test]
async fn only_keyed_native_sessions_outlive_the_absolute_age_cap() {
    let state = migrated_state().await;
    let owner = seed_user(&state, "idle").await;
    for keyed in [false, true] {
        let id = signed_in(&state, &owner).await;
        let device = request(&state, Some(id)).await;
        if keyed {
            mark_native_session(device.session()).await.unwrap();
            device.expire_on_idle_only().await.unwrap();
        }
        let mut aged: serde_json::Value = device.session().get("rux_auth").await.unwrap().unwrap();
        aged["authenticated_at"] =
            serde_json::json!((chrono::Utc::now() - chrono::Duration::days(30)).to_rfc3339());
        device.session().insert("rux_auth", aged).await.unwrap();
        device.session().save().await.unwrap();

        let later = request(&state, Some(id)).await;
        assert_eq!(later.user.is_some(), keyed);
        if keyed {
            later.session().insert("unrelated", true).await.unwrap();
            later.session().save().await.unwrap();
            let stored = state.session_store.load(&id).await.unwrap().unwrap();
            let floor = time::OffsetDateTime::now_utc() + time::Duration::days(170);
            assert!(stored.expiry_date > floor);
        }
    }
}
