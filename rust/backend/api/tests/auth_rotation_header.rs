use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    middleware,
    routing::post,
    Extension, Router,
};
use tower::ServiceExt;

use ruxlog::config::{
    HttpSettings, ObjectStorageConfig, OptimizerConfig, QuranSettings, RateLimitSettings, Settings,
    SiteSettings,
};
use ruxlog::middlewares::{auth_marker, client_ip::resolve_client_ip, static_csrf::csrf_guard};
use ruxlog::modules::google_auth_v1;
use ruxlog::modules::{apple_auth_v1, auth_v1, csrf_v1, facebook_auth_v1, github_auth_v1};
use ruxlog::quran::load_quran_store;
use ruxlog::services::billing::router::{BillingRouter, GeoRouter, GeoRulesConfig};
use ruxlog::services::mail::{router::MailRouterLimits, MailRouter};
use ruxlog::services::session_store::SqliteSessionStore;
use ruxlog::state::{build_http_client, AppState, QuranRuntimeMetrics, StorageState};

use migration::{Migrator, MigratorTrait};
use ruxlog::db::sea_models::user::{self, NewUser, UserRole};
use ruxlog::db::sea_models::user_ban;
use ruxlog::error::ErrorCode;
use ruxlog::services::auth::{AuthBackend, AuthSession};
use ruxlog::services::oauth::{self, OAuthProvider};
use ruxlog::utils::code_hash::hash_code;
use sea_orm::ActiveModelTrait;

static DEV_ENV: std::sync::OnceLock<()> = std::sync::OnceLock::new();
fn ensure_dev_env() {
    DEV_ENV.get_or_init(|| {
        std::env::set_var("APP_ENV", "development");
        std::env::set_var("COOKIE_KEY", "test-cookie-key-not-for-production-use-32+");
        std::env::set_var("FRONTEND_URL", "http://test.local");
    });
}

fn quran_settings() -> QuranSettings {
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../db/quran");
    QuranSettings {
        uthmani_path: format!("{base}/arabic/quran-uthmani.sqlite"),
        simple_clean_path: format!("{base}/arabic/quran-simple-clean.sqlite"),

        indopak_path: format!("{base}/arabic/quran-indopak.sqlite"),

        tajweed_path: format!("{base}/arabic/quran-tajweed.sqlite"),
        metadata_xml_path: format!("{base}/quran-data.xml"),
        translations_dir: format!("{base}/translations"),
        max_resident_translations: 8,
        max_resident_bytes: 48 * 1024 * 1024,
        translation_idle_ttl_secs: 1800,
    }
}

async fn state() -> AppState {
    ensure_dev_env();
    let quran = Arc::new(
        load_quran_store(&quran_settings())
            .await
            .expect("quran store loads"),
    );
    let sea_db = sea_orm::Database::connect("sqlite::memory:")
        .await
        .expect("in-memory db");
    ruxlog::services::rate_limit_store::ensure_table(&sea_db).await;
    let gate_store = Arc::new(rux_request_gate::InMemoryStore::default());
    let session_store = Arc::new(SqliteSessionStore::new(sea_db.clone()).await);
    let revoked_sessions = Arc::new(Mutex::new(HashSet::new()));
    let mailer = Arc::new(MailRouter::new(
        HashMap::new(),
        String::new(),
        gate_store.clone(),
        sea_db.clone(),
        MailRouterLimits::default(),
        false,
    ));
    let settings = Arc::new(Settings {
        cookie_key: "test_cookie_key_padded_to_more_than_32_bytes_for_tests".into(),
        http: HttpSettings {
            host: "0.0.0.0".into(),
            port: "0".into(),
            ip_source: "ConnectInfo".parse().unwrap(),
            cookie_secure: false,
            session_cookie_path: "/".into(),
            trusted_proxy_cidrs: Vec::new(),
        },
        site: SiteSettings {
            url: "http://localhost".into(),
            name: "test".into(),
            consumer_site_url: "http://localhost".into(),
        },
        object_storage: ObjectStorageConfig {
            region: "auto".into(),
            account_id: "test".into(),
            bucket: "test".into(),
            access_key: "test".into(),
            secret_key: "test".into(),
            public_url: "http://localhost.invalid".into(),
            endpoint: "http://localhost.invalid".into(),
        },
        optimizer: OptimizerConfig {
            enabled: false,
            max_pixels: 1,
            keep_original: false,
            default_webp_quality: 80,
        },
        rate_limit: RateLimitSettings {
            active_ban_max: 2_000,
            ban_export_token: String::new(),
            internal_token: String::new(),
            internal_requests_per_minute: 600,
            health_requests_per_minute: 120,
            internal_md_requests_per_minute: 600,
            internal_range_requests_per_minute: 600,
        },
        quran: quran_settings(),
    });
    let storage = StorageState {
        config: settings.object_storage.clone(),
        client: aws_sdk_s3::Client::new(&aws_config::SdkConfig::builder().build()),
        optimizer: settings.optimizer.clone(),
        image_moderator: None,
        known_hash_matcher: None,
    };
    let billing_router = Arc::new(BillingRouter::new(
        HashMap::new(),
        GeoRouter::new(GeoRulesConfig {
            default_provider: String::new(),
            rules: vec![],
        }),
    ));
    let translation_pool = {
        let qs = quran_settings();
        let catalogue_path = format!("{}/index.min.json", qs.translations_dir);
        let cat = ruxlog::quran::load_catalogue(&catalogue_path)
            .await
            .expect("translation catalogue loads");
        Arc::new(ruxlog::quran::TranslationPool::new(
            &cat,
            std::path::PathBuf::from(&qs.translations_dir),
            qs.max_resident_translations,
            qs.max_resident_bytes,
            std::time::Duration::from_secs(qs.translation_idle_ttl_secs),
            true,
            2,
        ))
    };

    AppState {
        sea_db,
        gate_store,
        session_store,
        revoked_sessions,
        mailer,
        settings,
        allowed_origins: ruxlog::utils::cors::build_allowed_origins(false, None, None, None)
            .expect("dev default origins parse"),
        storage,
        secret_key: b"test_secret_key".to_vec(),
        http_client: build_http_client(),
        billing_router,
        fcm: None,
        webauthn: None,
        quran,
        quran_runtime_metrics: QuranRuntimeMetrics {
            arabic_load_duration_ms: 7,
            translation_catalogue_load_duration_ms: 3,
            translation_catalogue_entries: 115,
        },
        quran_scripts: Arc::new(tokio::sync::Mutex::new(None)),
        translation_pool,
        quran_sources: Arc::new(tokio::sync::Mutex::new(None)),
        verified_artifacts: Default::default(),
    }
}

fn oauth_callback_router(state: AppState) -> Router {
    let cookie_key = tower_sessions::cookie::Key::derive_from(state.settings.cookie_key.as_bytes());
    let session_layer = tower_sessions::SessionManagerLayer::new((*state.session_store).clone())
        .with_secure(false)
        .with_http_only(true)
        .with_name("ruxlog.sid")
        .with_private(cookie_key);
    Router::new()
        .nest("/auth/google/v1", google_auth_v1::routes())
        .nest("/auth/apple/v1", apple_auth_v1::routes())
        .nest("/auth/facebook/v1", facebook_auth_v1::routes())
        .nest("/auth/github/v1", github_auth_v1::routes())
        .layer(session_layer)
        .layer(middleware::from_fn(resolve_client_ip))
        .layer(Extension(axum_client_ip::ClientIpSource::CfConnectingIp))
        .with_state(state)
}

fn assert_opaque_failure(location: &str, provider: &str, expected_ec: &str) {
    let path = location.split('?').next().unwrap_or(location);
    assert!(
        path.ends_with(&format!("/auth/{provider}/failure")),
        "cancellation must redirect to the {provider} failure path, got: {location}"
    );
    assert!(
        location.contains(&format!("ec={expected_ec}")),
        "expected ec={expected_ec} in {location}"
    );
    assert!(
        !location.contains("code="),
        "authorization code must not leak into the failure Location: {location}"
    );
    assert!(
        !location.contains("state="),
        "CSRF state must not leak into the failure Location: {location}"
    );
    assert!(
        !location.to_ascii_lowercase().contains("error"),
        "provider error params must not leak into the failure Location: {location}"
    );
    assert!(
        !location.contains("token"),
        "no token material must leak into the failure Location: {location}"
    );
}

async fn get_redirect(uri: &str) -> (StatusCode, Option<String>) {
    let app = oauth_callback_router(state().await);
    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .header("cf-connecting-ip", "203.0.113.50")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let location = resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (status, location)
}

#[tokio::test]
async fn google_callback_cancellation_redirects_opaque() {
    let (status, location) = get_redirect("/auth/google/v1/callback?error=access_denied").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("cancellation emits a Location");
    assert_opaque_failure(&location, "google", "cancel");
}

#[tokio::test]
async fn google_callback_success_shape_enters_exchange_opaquely() {
    let (status, location) =
        get_redirect("/auth/google/v1/callback?code=SENSITIVE_AUTH_CODE&state=SENSITIVE_STATE")
            .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("failure emits a Location");
    let ec = location.split("ec=").nth(1).unwrap_or_default();
    assert!(
        ec == "auth" || ec == "server",
        "success-shape must enter the exchange path and fail with ec=auth|server, got: {location}"
    );
    assert_ne!(
        ec, "cancel",
        "success-shape must not be treated as cancellation"
    );
    assert!(
        !location.contains("SENSITIVE_AUTH_CODE") && !location.contains("SENSITIVE_STATE"),
        "code/state must not leak into the Location: {location}"
    );
}

#[tokio::test]
async fn apple_callback_cancellation_redirects_opaque() {
    let (status, location) = get_redirect("/auth/apple/v1/callback?error=user_cancelled").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("cancellation emits a Location");
    assert_opaque_failure(&location, "apple", "cancel");
}

#[tokio::test]
async fn apple_callback_success_shape_enters_exchange_opaquely() {
    let (status, location) =
        get_redirect("/auth/apple/v1/callback?code=SENSITIVE_AUTH_CODE&state=SENSITIVE_STATE")
            .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("failure emits a Location");
    let ec = location.split("ec=").nth(1).unwrap_or_default();
    assert!(
        ec == "auth" || ec == "server",
        "success-shape must enter the exchange path and fail with ec=auth|server, got: {location}"
    );
    assert_ne!(ec, "cancel");
    assert!(
        !location.contains("SENSITIVE_AUTH_CODE") && !location.contains("SENSITIVE_STATE"),
        "code/state must not leak into the Location: {location}"
    );
}

#[tokio::test]
async fn facebook_callback_cancellation_redirects_opaque() {
    let (status, location) =
        get_redirect("/auth/facebook/v1/callback?error_reason=user_denied").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("cancellation emits a Location");
    assert_opaque_failure(&location, "facebook", "cancel");
}

#[tokio::test]
async fn facebook_callback_success_shape_enters_exchange_opaquely() {
    let (status, location) =
        get_redirect("/auth/facebook/v1/callback?code=SENSITIVE_AUTH_CODE&state=SENSITIVE_STATE")
            .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("failure emits a Location");
    let ec = location.split("ec=").nth(1).unwrap_or_default();
    assert!(
        ec == "auth" || ec == "server",
        "success-shape must enter the exchange path and fail with ec=auth|server, got: {location}"
    );
    assert_ne!(ec, "cancel");
    assert!(
        !location.contains("SENSITIVE_AUTH_CODE") && !location.contains("SENSITIVE_STATE"),
        "code/state must not leak into the Location: {location}"
    );
}

#[tokio::test]
async fn github_callback_cancellation_redirects_opaque() {
    let (status, location) = get_redirect("/auth/github/v1/callback?error=access_denied").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("cancellation emits a Location");
    assert_opaque_failure(&location, "github", "cancel");
}

#[tokio::test]
async fn github_callback_success_shape_enters_exchange_opaquely() {
    let (status, location) =
        get_redirect("/auth/github/v1/callback?code=SENSITIVE_AUTH_CODE&state=SENSITIVE_STATE")
            .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = location.expect("failure emits a Location");
    let ec = location.split("ec=").nth(1).unwrap_or_default();
    assert!(
        ec == "auth" || ec == "server",
        "success-shape must enter the exchange path and fail with ec=auth|server, got: {location}"
    );
    assert_ne!(ec, "cancel");
    assert!(
        !location.contains("SENSITIVE_AUTH_CODE") && !location.contains("SENSITIVE_STATE"),
        "code/state must not leak into the Location: {location}"
    );
}

fn login_router(state: AppState) -> Router {
    let cookie_key = tower_sessions::cookie::Key::derive_from(state.settings.cookie_key.as_bytes());
    let session_layer = tower_sessions::SessionManagerLayer::new((*state.session_store).clone())
        .with_secure(false)
        .with_http_only(true)
        .with_name("ruxlog.sid")
        .with_private(cookie_key);
    let state_ext = state.clone();
    Router::new()
        .nest(
            "/auth/v1",
            auth_v1::routes().layer(middleware::from_fn(auth_marker::emit_marker)),
        )
        .route("/csrf/v1/generate", post(csrf_v1::controller::generate))
        .layer(middleware::from_fn(csrf_guard))
        .layer(middleware::from_fn(resolve_client_ip))
        .layer(Extension(axum_client_ip::ClientIpSource::CfConnectingIp))
        .layer(axum::Extension(state_ext))
        .layer(session_layer)
        .with_state(state)
}

async fn csrf_bootstrap(app: &Router) -> (String, String) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/csrf/v1/generate")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK, "csrf generate must succeed");
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .expect("generate sets a session cookie")
        .to_str()
        .unwrap()
        .to_string();
    let pair = set_cookie.split(';').next().unwrap_or(&set_cookie).trim();

    let bytes = to_bytes(res.into_body(), 4096).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let token = json["token"].as_str().unwrap().to_string();
    (pair.to_string(), token)
}

async fn seed_user(state: &AppState, email: &str, password: &str) {
    Migrator::up(&state.sea_db, None)
        .await
        .expect("schema migrates");
    let code_hash = hash_code(&state.secret_key, "dummy-verification-code");
    user::Entity::create(
        &state.sea_db,
        NewUser {
            name: email.to_string(),
            email: email.to_string(),
            password: password.to_string(),
            role: UserRole::User,
            is_minor: false,
            age_declared: false,
        },
        code_hash,
    )
    .await
    .expect("seed user created");
}

#[tokio::test]
async fn login_emits_session_rotated_header() {
    let state = state().await;
    let email = "rotation-test@test.local";
    let password = "super-secret-password";
    seed_user(&state, email, password).await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;

    let body = serde_json::json!({
        "email": email,
        "password": password,
    });
    let body_bytes = body.to_string();
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/v1/log_in")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, body_bytes.len())
                .header(header::COOKIE, cookie)
                .header("csrf-token", token)
                .header("cf-connecting-ip", "203.0.113.50")
                .body(Body::from(body_bytes))
                .unwrap(),
        )
        .await
        .unwrap();

    let status = res.status();
    let rotated = res
        .headers()
        .get("x-eq-session-rotated")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    if status != StatusCode::OK {
        let body = to_bytes(res.into_body(), 8192).await.unwrap_or_default();
        panic!(
            "login must succeed (seeded user + valid CSRF); got {status}, body: {}",
            String::from_utf8_lossy(&body)
        );
    }
    assert_eq!(
        rotated.as_deref(),
        Some("1"),
        "a successful login rotates the session and must emit X-EQ-Session-Rotated: 1"
    );
}

async fn ban_account(state: &AppState, email: &str, reason: &str) -> i32 {
    let uid = user::Entity::find_by_email(&state.sea_db, email.to_string())
        .await
        .unwrap()
        .unwrap()
        .id;
    user_ban::ActiveModel {
        user_id: sea_orm::Set(uid),
        reason: sea_orm::Set(Some(reason.to_string())),
        banned_by: sea_orm::Set(None),
        expires_at: sea_orm::Set(None),
        created_at: sea_orm::Set(chrono::Utc::now().fixed_offset()),
        revoked_at: sea_orm::Set(None),
        revoked_by: sea_orm::Set(None),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("ban inserted");
    uid
}

async fn post_login(
    app: &Router,
    cookie: &str,
    token: &str,
    email: &str,
    password: &str,
) -> (StatusCode, serde_json::Value) {
    let body = serde_json::json!({ "email": email, "password": password }).to_string();
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/v1/log_in")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, body.len())
                .header(header::COOKIE, cookie)
                .header("csrf-token", token)
                .header("cf-connecting-ip", "203.0.113.50")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 8192).await.unwrap_or_default();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn banned_login_with_correct_password_gets_the_banned_response() {
    let state = state().await;
    let email = "banned-login@test.local";
    let password = "super-secret-password";
    seed_user(&state, email, password).await;
    ban_account(&state, email, "spam").await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;
    let (status, body) = post_login(&app, &cookie, &token, email, password).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "banned login: {body}");
    assert_eq!(body["type"], "AUTH_006", "banned login: {body}");
    assert_eq!(body["context"]["reasonCode"], "spam", "reason code: {body}");
}

#[tokio::test]
async fn banned_login_with_wrong_password_looks_like_any_wrong_password() {
    let state = state().await;
    let email = "banned-oracle@test.local";
    seed_user(&state, email, "super-secret-password").await;
    ban_account(&state, email, "spam").await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;
    let (status, body) = post_login(&app, &cookie, &token, email, "wrong-password").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "wrong password: {body}");
    assert_ne!(
        body["type"], "AUTH_006",
        "ban must not show before the password: {body}"
    );
}

#[tokio::test]
async fn banned_login_after_failures_is_banned_not_throttled() {
    let state = state().await;
    let email = "banned-throttle@test.local";
    let password = "super-secret-password";
    seed_user(&state, email, password).await;
    ban_account(&state, email, "spam").await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;
    for _ in 0..2 {
        let (status, _) = post_login(&app, &cookie, &token, email, "wrong-password").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, body) = post_login(&app, &cookie, &token, email, password).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "banned after failures: {body}"
    );
    assert_eq!(body["type"], "AUTH_006", "banned after failures: {body}");
}

async fn seed_user_model(state: &AppState, email: &str) -> user::Model {
    seed_user(state, email, "super-secret-password").await;
    user::Entity::find_by_email(&state.sea_db, email.to_string())
        .await
        .expect("find seeded user")
        .expect("seeded user exists")
}

async fn build_auth(state: &AppState) -> AuthSession {
    let backend = AuthBackend::new(
        &state.sea_db,
        state.session_store.clone(),
        state.revoked_sessions.clone(),
    );
    let session = tower_sessions::Session::new(None, state.session_store.clone(), None);
    AuthSession::new(backend, session).await
}

#[tokio::test]
async fn oauth_login_rejects_banned_user() {
    let state = state().await;
    let user = seed_user_model(&state, "oauth-banned@test.local").await;

    let now = chrono::Utc::now().fixed_offset();
    user_ban::ActiveModel {
        user_id: sea_orm::Set(user.id),
        reason: sea_orm::Set(Some("abuse".to_string())),
        banned_by: sea_orm::Set(None),
        expires_at: sea_orm::Set(None),
        created_at: sea_orm::Set(now),
        revoked_at: sea_orm::Set(None),
        revoked_by: sea_orm::Set(None),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("ban row inserted");

    let mut auth = build_auth(&state).await;
    let err = oauth::finish_oauth_login(&state, &mut auth, &user, OAuthProvider::Github)
        .await
        .expect_err("banned user must not obtain an OAuth session");
    assert_eq!(
        err.code,
        ErrorCode::AccountLocked,
        "banned OAuth login must surface AccountLocked"
    );
    assert!(
        err.message.contains("banned"),
        "expected the same ban message password-login returns, got: {}",
        err.message
    );
}

#[tokio::test]
async fn oauth_login_allows_non_banned_user() {
    let state = state().await;
    let user = seed_user_model(&state, "oauth-clean@test.local").await;

    let mut auth = build_auth(&state).await;
    oauth::finish_oauth_login(&state, &mut auth, &user, OAuthProvider::Github)
        .await
        .expect("non-banned user must complete OAuth login (guard must not fire)");
    let staged = auth
        .session()
        .get::<bool>(ruxlog::middlewares::auth_marker::STAGED_KEY)
        .await
        .expect("session readable");
    assert_eq!(
        staged,
        Some(true),
        "OAuth login must stage the ruxlog.auth marker"
    );
}

async fn post_log_in(
    app: &Router,
    cookie: String,
    token: String,
    email: &str,
    password: &str,
) -> axum::response::Response {
    let body = serde_json::json!({ "email": email, "password": password }).to_string();
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/v1/log_in")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, body.len())
                .header(header::COOKIE, cookie)
                .header("csrf-token", token)
                .header("cf-connecting-ip", "203.0.113.51")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

fn marker_cookies(res: &axum::response::Response) -> Vec<String> {
    res.headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter(|s| s.starts_with("ruxlog.auth="))
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn successful_login_sets_auth_marker_cookie_once() {
    let state = state().await;
    let email = "marker-ok@test.local";
    let password = "super-secret-password";
    seed_user(&state, email, password).await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;
    let res = post_log_in(&app, cookie, token, email, password).await;
    assert_eq!(res.status(), StatusCode::OK, "login must succeed");

    let markers = marker_cookies(&res);
    assert_eq!(
        markers.len(),
        1,
        "exactly one marker per login: {markers:?}"
    );
    assert!(markers[0].starts_with("ruxlog.auth=1;"), "{markers:?}");
    assert!(markers[0].contains("Path=/"), "{markers:?}");
    assert!(
        !markers[0].contains("Secure"),
        "cookie_secure=false in this harness"
    );
}

#[tokio::test]
async fn failed_login_sets_no_auth_marker_cookie() {
    let state = state().await;
    let email = "marker-bad@test.local";
    seed_user(&state, email, "super-secret-password").await;

    let app = login_router(state);
    let (cookie, token) = csrf_bootstrap(&app).await;
    let res = post_log_in(&app, cookie, token, email, "wrong-password-entirely").await;
    assert_ne!(
        res.status(),
        StatusCode::OK,
        "wrong password must not log in"
    );
    assert!(marker_cookies(&res).is_empty(), "no marker on failed login");
}
