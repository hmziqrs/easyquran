use axum::{extract::Request, http::HeaderName, middleware::Next, response::Response};
use tracing::{instrument, warn};

use crate::error::CorsError;
use crate::state::AppState;

#[instrument(skip(req, next), fields(origin))]
pub async fn origin_guard(req: Request, next: Next) -> Result<Response, CorsError> {
    let origin_header = match req.headers().get(axum::http::header::ORIGIN) {
        None => return Ok(next.run(req).await),
        Some(header) => header,
    };
    if req.method() == axum::http::Method::POST
        && req.uri().path() == crate::services::oauth::native_relay::APPLE_RELAY_PATH
    {
        return Ok(next.run(req).await);
    }

    let origin_str = origin_header.to_str().unwrap_or("<invalid>").to_string();
    tracing::Span::current().record("origin", &*origin_str);

    let is_allowed = req
        .extensions()
        .get::<AppState>()
        .map(|state| state.allowed_origins.contains_header(origin_header))
        .unwrap_or(false);

    if is_allowed {
        Ok(next.run(req).await)
    } else {
        warn!(origin = %origin_str, "Origin not allowed by CORS");
        Err(CorsError::OriginNotAllowed { origin: origin_str })
    }
}

pub async fn private_no_store(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    resp.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    resp
}

pub fn private_request_headers() -> Vec<HeaderName> {
    vec![
        HeaderName::from_static("csrf-token"),
        axum::http::header::ACCEPT,
        axum::http::header::CONTENT_TYPE,
        axum::http::header::ACCEPT_ENCODING,
        axum::http::header::CONTENT_ENCODING,
    ]
}
