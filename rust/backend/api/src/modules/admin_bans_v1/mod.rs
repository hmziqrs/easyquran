pub mod controller;
pub mod dto;

use axum::{
    middleware,
    routing::{delete, get},
    Router,
};

use crate::{middlewares::auth_guard, AppState};

pub fn routes() -> Router<AppState> {
    let session_admin = Router::<AppState>::new()
        .route(
            "/admin/bans",
            get(controller::list_bans).delete(controller::delete_ban),
        )
        .route(
            "/admin/bans/identity-limits",
            delete(controller::clear_identity_limits),
        )
        .route_layer(middleware::from_fn(
            auth_guard::verified_with_role::<{ auth_guard::ROLE_ADMIN }>,
        ));

    let token_or_admin = Router::<AppState>::new()
        .route("/admin/bans/export", get(controller::export_bans))
        .route_layer(middleware::from_fn(controller::admin_or_export_token));

    Router::<AppState>::new()
        .merge(session_admin)
        .merge(token_or_admin)
}
