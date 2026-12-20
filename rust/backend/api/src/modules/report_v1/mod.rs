use axum::{routing::post, Router};

use crate::AppState;

pub mod controller;
pub mod validator;

pub fn routes() -> Router<AppState> {
    Router::<AppState>::new().route("/submit", post(controller::submit))
}
