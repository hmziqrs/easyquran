use std::{future::Future, pin::Pin};

pub mod account;
pub mod auth_state;
pub mod config;
pub mod endpoints;
pub mod error;
pub mod secret;
pub mod session;
pub mod types;

pub use auth_state::{AuthMachine, AuthPhase, SignInStep, TransitionKind};
pub use config::ApiConfig;
pub use endpoints::SessionProbe;
pub use error::{ApiError, BanNotice, ErrorKind, HttpError};
pub use secret::Secret;
pub use session::{ApiClient, ApiReply};

pub type ApiFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + 'a>>;

#[cfg(test)]
mod tests;
