#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple;

#[cfg(target_os = "android")]
use android as platform;
#[cfg(any(target_os = "ios", target_os = "macos"))]
use apple as platform;
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
use unsupported as platform;

use eq_core::passkey::{Assertion, Attestation, CreationOptions, RequestOptions};

#[cfg(debug_assertions)]
pub struct DebugAuthenticator {
    pub register: fn(CreationOptions) -> Result<Attestation, PasskeyError>,
    pub assert: fn(RequestOptions) -> Result<Assertion, PasskeyError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasskeyError {
    Cancelled,
    Unsupported,
    Failed,
}

pub async fn available() -> bool {
    #[cfg(debug_assertions)]
    if nsh_core::element::engine_context::<DebugAuthenticator>().is_some() {
        return true;
    }
    platform::available()
}

pub async fn register(options: CreationOptions) -> Result<Attestation, PasskeyError> {
    #[cfg(debug_assertions)]
    if let Some(authenticator) = nsh_core::element::engine_context::<DebugAuthenticator>() {
        return (authenticator.register)(options);
    }
    if !platform::available() {
        return Err(PasskeyError::Unsupported);
    }
    platform::register(options).await
}

pub async fn assert(options: RequestOptions) -> Result<Assertion, PasskeyError> {
    #[cfg(debug_assertions)]
    if let Some(authenticator) = nsh_core::element::engine_context::<DebugAuthenticator>() {
        return (authenticator.assert)(options);
    }
    if !platform::available() {
        return Err(PasskeyError::Unsupported);
    }
    platform::assert(options).await
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
mod unsupported {
    use super::*;

    pub fn available() -> bool {
        false
    }

    pub async fn register(_: CreationOptions) -> Result<Attestation, PasskeyError> {
        Err(PasskeyError::Unsupported)
    }

    pub async fn assert(_: RequestOptions) -> Result<Assertion, PasskeyError> {
        Err(PasskeyError::Unsupported)
    }
}
