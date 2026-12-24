pub mod login;
pub mod native_relay;
pub mod redirect;
pub mod state;

use std::sync::LazyLock;

use axum::http::{header::ORIGIN, HeaderMap};
use tracing::{error, warn};

use crate::error::{ErrorCode, ErrorResponse};

pub use login::{
    ensure_native_link_ready, find_or_create_user_for_oauth, finish_native_link,
    finish_oauth_login, generate_oauth_nonce, OAuthProvider,
};
pub use redirect::build_allowed_success_redirect;
pub use state::{
    consume_native_token_nonce, consume_oauth_state, issue_native_token_challenge,
    oauth_session_id, store_oauth_state, ConsumedOauthState, NativeTokenProvider,
    NATIVE_TOKEN_NONCE_TTL_SECS,
};

pub async fn consume_oauth_state_guarded(
    state: &crate::AppState,
    client_ip: std::net::IpAddr,
    session: &tower_sessions::Session,
    state_secret: &str,
) -> Result<ConsumedOauthState, ErrorResponse> {
    use crate::services::abuse_limiter::{self, FailureMode, FINISH_FAILURE_CONFIG};

    let key = format!(
        "oauth_finish:{}",
        rux_request_gate::canonical_unit_key(client_ip)
    );
    abuse_limiter::gate(
        &state.gate_store,
        &key,
        FINISH_FAILURE_CONFIG,
        FailureMode::Ip,
    )
    .await?;
    let consumed = consume_oauth_state(session, state_secret).await;
    abuse_limiter::settle(
        &state.gate_store,
        &key,
        FINISH_FAILURE_CONFIG,
        FailureMode::Ip,
        abuse_limiter::attempt_of(&consumed),
    )
    .await;
    consumed
}

pub fn redirect_uri(env_key: &str, provider: &str) -> Result<String, ErrorResponse> {
    crate::config::settings::provider_redirect_uri(env_key, provider)
        .map_err(|error| ErrorResponse::new(ErrorCode::ConfigurationError).with_message(error))
}

pub fn provider_env_base(key: &str, default: &str) -> String {
    if !matches!(crate::config::settings::is_production(), Ok(false)) {
        return default.to_string();
    }
    std::env::var(key)
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

static TOKEN_EXCHANGE_HTTP_CLIENT: LazyLock<Result<reqwest::Client, String>> =
    LazyLock::new(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(15))
            .pool_idle_timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|error| error.to_string())
    });

pub fn token_exchange_http_client() -> Result<&'static reqwest::Client, ErrorResponse> {
    TOKEN_EXCHANGE_HTTP_CLIENT.as_ref().map_err(|error| {
        error!(error = %error, "Failed to build OAuth token-exchange HTTP client");
        ErrorResponse::new(ErrorCode::InternalServerError)
            .with_message("Failed to initialize OAuth HTTP client")
    })
}

pub fn ensure_native_token_request(headers: &HeaderMap) -> Result<(), ErrorResponse> {
    if headers.contains_key(ORIGIN) {
        warn!("Rejecting browser-origin request to native provider-token endpoint");
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("This endpoint accepts native app requests only"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::http::{header::ORIGIN, HeaderMap};

    use super::*;

    #[test]
    fn native_token_request_rejects_browser_origin() {
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, "https://easyquran.fyi".parse().unwrap());

        let result = ensure_native_token_request(&headers);

        assert!(result.is_err(), "browser-origin token login must fail");
    }

    #[test]
    fn native_token_request_accepts_missing_origin() {
        let result = ensure_native_token_request(&HeaderMap::new());

        assert!(result.is_ok(), "native requests omit Origin");
    }
}
