pub mod controller;
pub mod validator;

use axum::{
    middleware,
    routing::{get, post},
    Router,
};

use crate::{middlewares::auth_guard, AppState};

pub fn routes() -> Router<AppState> {
    let mut public = Router::<AppState>::new();

    {
        public = public
            .route("/log_in", post(controller::log_in))
            .route("/login/totp/pending", get(controller::pending_login))
            .route("/login/totp", post(controller::login_totp));
    }

    {
        public = public.route("/register", post(controller::register));
    }

    let public = public.route_layer(middleware::from_fn(auth_guard::unauthenticated));

    let mut authenticated = Router::<AppState>::new().route("/log_out", post(controller::log_out));

    {
        authenticated = authenticated
            .route("/reauth", post(controller::reauthenticate))
            .route("/reauth/status", get(controller::fresh_auth_status));
    }

    let authenticated = authenticated
        .route(
            "/sessions/list",
            get(controller::sessions_list).post(controller::sessions_list),
        )
        .route(
            "/sessions/terminate/{id}",
            post(controller::sessions_terminate).delete(controller::sessions_terminate),
        )
        .route_layer(middleware::from_fn(auth_guard::authenticated));

    let verified = Router::<AppState>::new()
        .route("/2fa/setup", post(controller::twofa_setup))
        .route("/2fa/verify", post(controller::twofa_verify))
        .route("/2fa/disable", post(controller::twofa_disable))
        .route_layer(middleware::from_fn(auth_guard::verified));

    public.merge(authenticated).merge(verified)
}
