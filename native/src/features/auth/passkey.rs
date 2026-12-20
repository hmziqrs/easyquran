use eq_core::{
    api::{ApiError, SignInStep, TransitionKind, types::PasskeyView},
    i18n::keys,
    passkey::{CodecError, CreationOptions, RequestOptions},
};

use super::form::{self, Failure, Msg, copy::GENERIC_TRY_AGAIN};
use crate::{
    app::auth_store,
    services::passkeys::{self, PasskeyError},
};

pub(crate) enum PasskeyFailure {
    Cancelled,
    Unavailable,
    Broken,
    Api(ApiError),
}

impl From<PasskeyError> for PasskeyFailure {
    fn from(error: PasskeyError) -> Self {
        match error {
            PasskeyError::Cancelled => Self::Cancelled,
            PasskeyError::Unsupported => Self::Unavailable,
            PasskeyError::Failed => Self::Broken,
        }
    }
}

impl From<CodecError> for PasskeyFailure {
    fn from(error: CodecError) -> Self {
        log::warn!("passkeys: malformed options or response: {error}");
        Self::Broken
    }
}

impl From<ApiError> for PasskeyFailure {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl PasskeyFailure {
    pub(crate) fn message(&self) -> Option<Msg> {
        match self {
            Self::Cancelled => None,
            Self::Unavailable => Some(Msg::Key(keys::ACCOUNT_PASSKEYS_UNSUPPORTED)),
            Self::Broken => Some(Msg::Key(GENERIC_TRY_AGAIN)),
            Self::Api(error) => match form::failure(error, &[]) {
                Failure::Message(message) => Some(message),
                Failure::Banned(_) | Failure::Fields(_) => Some(Msg::Key(GENERIC_TRY_AGAIN)),
            },
        }
    }
}

pub(crate) async fn sign_in() -> Result<SignInStep, PasskeyFailure> {
    let store = auth_store();
    let client = store.client().ok_or(PasskeyFailure::Broken)?;
    let begin = match client.passkey_login_begin().await {
        Ok(begin) => begin,
        Err(error) => {
            return Ok(store
                .complete_sign_in(Err(error), TransitionKind::Passkey)
                .await?);
        }
    };
    validate_handle(&begin.state_handle)?;
    let options = RequestOptions::decode(&begin.challenge)?;
    let challenge = options.challenge.clone();
    let assertion = passkeys::assert(options).await?;
    assertion.validate(&challenge)?;
    let result = client
        .passkey_login_finish(assertion.credential(), &begin.state_handle)
        .await;
    Ok(store
        .complete_sign_in(result, TransitionKind::Passkey)
        .await?)
}

pub(crate) async fn register() -> Result<PasskeyView, PasskeyFailure> {
    let client = auth_store().client().ok_or(PasskeyFailure::Broken)?;
    let begin = client.passkey_register_begin().await?;
    validate_handle(&begin.state_handle)?;
    let options = CreationOptions::decode(&begin.challenge)?;
    let challenge = options.challenge.clone();
    let attestation = passkeys::register(options).await?;
    attestation.validate(&challenge)?;
    let made = client
        .passkey_register_finish(
            attestation.credential(),
            &begin.state_handle,
            None,
            attestation.transports(),
        )
        .await?;
    Ok(made)
}

fn validate_handle(handle: &eq_core::api::Secret) -> Result<(), CodecError> {
    if (1..=128).contains(&handle.expose().len()) {
        return Ok(());
    }
    Err(CodecError("state_handle"))
}
