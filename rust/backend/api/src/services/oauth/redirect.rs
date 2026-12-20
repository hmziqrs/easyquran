use tracing::warn;

use crate::error::{ErrorCode, ErrorResponse};

use super::login::OAuthProvider;

#[allow(clippy::result_large_err)]
pub fn build_allowed_success_redirect(path: &str) -> Result<String, ErrorResponse> {
    let origin = crate::config::settings::frontend_origin().map_err(|error| {
        warn!(error = %error, "Post-login redirect origin is not configured");
        ErrorResponse::new(ErrorCode::ConfigurationError).with_message(error)
    })?;
    let allowed = crate::config::settings::oauth_allowed_redirect_origins();
    if !allowed.contains(&origin) {
        warn!(origin = %origin, "FRONTEND_URL origin rejected by OAUTH_ALLOWED_REDIRECT_ORIGINS");
        return Err(ErrorResponse::new(ErrorCode::ConfigurationError)
            .with_message("Post-login redirect origin is not allowed"));
    }

    Ok(format!("{origin}{path}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailureCode(&'static str);

impl FailureCode {
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

pub const FAILURE_CANCELLED: FailureCode = FailureCode("cancel");
pub const FAILURE_AUTH: FailureCode = FailureCode("auth");
pub const FAILURE_LINK: FailureCode = FailureCode("link");
pub const FAILURE_SERVER: FailureCode = FailureCode("server");

pub fn success_path(provider: OAuthProvider) -> String {
    format!("/auth/{}/success", provider.as_str())
}

pub fn failure_path(provider: OAuthProvider, code: FailureCode) -> String {
    format!("/auth/{}/failure?ec={}", provider.as_str(), code.as_str())
}

pub fn error_to_failure_code(err: &ErrorResponse) -> FailureCode {
    match err.code {
        ErrorCode::OperationNotAllowed => FAILURE_LINK,
        ErrorCode::InvalidToken | ErrorCode::ExternalServiceError => FAILURE_AUTH,
        _ => FAILURE_SERVER,
    }
}

#[allow(clippy::result_large_err)]
pub fn build_success_redirect(provider: OAuthProvider) -> Result<String, ErrorResponse> {
    build_allowed_success_redirect(&success_path(provider))
}

pub fn totp_path(provider: OAuthProvider) -> String {
    format!("/auth/{}/totp", provider.as_str())
}

#[allow(clippy::result_large_err)]
pub fn build_totp_redirect(provider: OAuthProvider) -> Result<String, ErrorResponse> {
    build_allowed_success_redirect(&totp_path(provider))
}

#[allow(clippy::result_large_err)]
pub fn build_failure_redirect(
    provider: OAuthProvider,
    code: FailureCode,
) -> Result<String, ErrorResponse> {
    build_allowed_success_redirect(&failure_path(provider, code))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkFailureCode(&'static str);

impl LinkFailureCode {
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

pub const LINK_FAILURE_CANCELLED: LinkFailureCode = LinkFailureCode("cancelled");
pub const LINK_FAILURE_ALREADY_LINKED: LinkFailureCode = LinkFailureCode("already_linked");
pub const LINK_FAILURE_FAILED: LinkFailureCode = LinkFailureCode("link_failed");

pub fn link_success_path(provider: OAuthProvider) -> String {
    format!("/account?linked={}", provider.as_str())
}

pub fn link_failure_path(code: LinkFailureCode) -> String {
    format!("/account?link_error={}", code.as_str())
}

#[allow(clippy::result_large_err)]
pub fn build_link_success_redirect(provider: OAuthProvider) -> Result<String, ErrorResponse> {
    build_allowed_success_redirect(&link_success_path(provider))
}

#[allow(clippy::result_large_err)]
pub fn build_link_failure_redirect(code: LinkFailureCode) -> Result<String, ErrorResponse> {
    build_allowed_success_redirect(&link_failure_path(code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::codes::ErrorCode;

    #[test]
    fn success_path_is_provider_relative() {
        assert_eq!(success_path(OAuthProvider::Google), "/auth/google/success");
        assert_eq!(success_path(OAuthProvider::Apple), "/auth/apple/success");
        assert_eq!(
            success_path(OAuthProvider::Facebook),
            "/auth/facebook/success"
        );
        assert_eq!(success_path(OAuthProvider::Github), "/auth/github/success");
        assert_eq!(
            success_path(OAuthProvider::Discord),
            "/auth/discord/success"
        );
    }

    #[test]
    fn failure_path_carries_only_opaque_code() {
        let url = failure_path(OAuthProvider::Google, FAILURE_CANCELLED);
        assert_eq!(url, "/auth/google/failure?ec=cancel");
        assert!(!url.contains("code="));
        assert!(!url.contains("state="));
        assert!(!url.contains("error_description"));
        assert!(!url.contains("access_token"));
    }

    #[test]
    fn failure_path_each_provider() {
        assert_eq!(
            failure_path(OAuthProvider::Apple, FAILURE_AUTH),
            "/auth/apple/failure?ec=auth"
        );
        assert_eq!(
            failure_path(OAuthProvider::Facebook, FAILURE_LINK),
            "/auth/facebook/failure?ec=link"
        );
        assert_eq!(
            failure_path(OAuthProvider::Github, FAILURE_SERVER),
            "/auth/github/failure?ec=server"
        );
        assert_eq!(
            failure_path(OAuthProvider::Discord, FAILURE_CANCELLED),
            "/auth/discord/failure?ec=cancel"
        );
    }

    #[test]
    fn error_to_failure_code_maps_categories() {
        assert_eq!(
            error_to_failure_code(&ErrorResponse::new(ErrorCode::OperationNotAllowed)),
            FAILURE_LINK
        );
        assert_eq!(
            error_to_failure_code(&ErrorResponse::new(ErrorCode::InvalidToken)),
            FAILURE_AUTH
        );
        assert_eq!(
            error_to_failure_code(&ErrorResponse::new(ErrorCode::ExternalServiceError)),
            FAILURE_AUTH
        );
        assert_eq!(
            error_to_failure_code(&ErrorResponse::new(ErrorCode::InternalServerError)),
            FAILURE_SERVER
        );
        assert_eq!(
            error_to_failure_code(&ErrorResponse::new(ErrorCode::Unauthorized)),
            FAILURE_SERVER
        );
    }

    #[test]
    fn failure_codes_are_opaque_short_tokens() {
        for c in [
            FAILURE_CANCELLED,
            FAILURE_AUTH,
            FAILURE_LINK,
            FAILURE_SERVER,
        ] {
            let s = c.as_str();
            assert!(s.len() <= 8);
            assert!(!s.contains('@'));
        }
    }

    #[test]
    fn link_success_path_is_account_with_provider() {
        assert_eq!(
            link_success_path(OAuthProvider::Github),
            "/account?linked=github"
        );
        assert_eq!(
            link_success_path(OAuthProvider::Discord),
            "/account?linked=discord"
        );
        assert_eq!(
            link_success_path(OAuthProvider::Google),
            "/account?linked=google"
        );
    }

    #[test]
    fn link_failure_path_carries_only_opaque_code() {
        let url = link_failure_path(LINK_FAILURE_ALREADY_LINKED);
        assert_eq!(url, "/account?link_error=already_linked");
        assert!(!url.contains("code="));
        assert!(!url.contains("state="));
        assert!(!url.contains("error_description"));
        assert!(!url.contains("access_token"));
        assert!(!url.contains("email"));
    }

    #[test]
    fn link_failure_path_each_code() {
        assert_eq!(
            link_failure_path(LINK_FAILURE_CANCELLED),
            "/account?link_error=cancelled"
        );
        assert_eq!(
            link_failure_path(LINK_FAILURE_ALREADY_LINKED),
            "/account?link_error=already_linked"
        );
        assert_eq!(
            link_failure_path(LINK_FAILURE_FAILED),
            "/account?link_error=link_failed"
        );
    }

    #[test]
    fn link_failure_codes_are_opaque_short_tokens() {
        for c in [
            LINK_FAILURE_CANCELLED,
            LINK_FAILURE_ALREADY_LINKED,
            LINK_FAILURE_FAILED,
        ] {
            let s = c.as_str();
            assert!(s.len() <= 16);
            assert!(!s.contains('@'));
        }
    }
}
