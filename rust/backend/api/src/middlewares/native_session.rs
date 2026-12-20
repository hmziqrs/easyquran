use axum::{
    extract::Request,
    http::{header, HeaderMap, HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use tower_sessions::{Expiry, Session};

use crate::error::CorsError;

pub const SESSION_HEADER: HeaderName = HeaderName::from_static("x-eq-session");
const SESSION_COOKIE: &str = "ruxlog.sid";
const SESSION_COOKIE_PREFIX: &str = "ruxlog.sid=";
const MAX_TOKEN_BYTES: usize = 4096;

pub const NATIVE_IDLE: time::Duration = time::Duration::days(180);

pub const NATIVE_MARKER: &str = "eq_native_refreshed_at";

const REFRESH_EVERY_SECS: i64 = 86_400;

#[derive(Debug, Clone, Copy)]
pub struct NativeClient;

fn browser_shaped(headers: &HeaderMap) -> bool {
    headers.contains_key(header::ORIGIN)
        || headers.contains_key("sec-fetch-site")
        || headers.contains_key("sec-fetch-mode")
        || headers.contains_key("sec-fetch-dest")
}

fn valid_token(value: &str) -> bool {
    value.len() <= MAX_TOKEN_BYTES
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_' | b'.' | b'%')
        })
}

pub async fn transport(mut req: Request, next: Next) -> Result<Response, CorsError> {
    let Some(raw) = req.headers().get(&SESSION_HEADER).cloned() else {
        return Ok(next.run(req).await);
    };
    if browser_shaped(req.headers()) {
        return Err(CorsError::NativeSessionOnBrowser);
    }
    let token = match raw.to_str() {
        Ok(value) if valid_token(value) => value.to_owned(),
        _ => return Err(CorsError::InvalidNativeSession),
    };

    let headers = req.headers_mut();
    headers.remove(&SESSION_HEADER);
    headers.remove(header::COOKIE);
    if !token.is_empty() {
        let cookie = HeaderValue::from_str(&format!("{SESSION_COOKIE}={token}"))
            .map_err(|_| CorsError::InvalidNativeSession)?;
        headers.insert(header::COOKIE, cookie);
    }
    req.extensions_mut().insert(NativeClient);

    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    let rotated = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|value| value.strip_prefix(SESSION_COOKIE_PREFIX))
        .map(|rest| rest.split(';').next().unwrap_or("").to_owned());
    headers.remove(header::SET_COOKIE);
    if let Some(value) = rotated {
        if let Ok(value) = HeaderValue::from_str(&value) {
            headers.insert(SESSION_HEADER, value);
        }
    }
    Ok(res)
}

pub async fn keep_native_alive(session: Session, req: Request, next: Next) -> Response {
    if req.extensions().get::<NativeClient>().is_some() {
        refresh_native_expiry(&session).await;
    }
    next.run(req).await
}

async fn refresh_native_expiry(session: &Session) {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let Ok(Some(last)) = session.get::<i64>(NATIVE_MARKER).await else {
        return;
    };
    if now - last < REFRESH_EVERY_SECS {
        return;
    }
    session.set_expiry(Some(Expiry::OnInactivity(NATIVE_IDLE)));
    if let Err(err) = session.insert(NATIVE_MARKER, now).await {
        tracing::warn!(error = %err, "native session marker refresh failed");
    }
}

pub async fn mark_native_session(session: &Session) -> Result<(), tower_sessions::session::Error> {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    session.set_expiry(Some(Expiry::OnInactivity(NATIVE_IDLE)));
    session.insert(NATIVE_MARKER, now).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_charset_blocks_cookie_injection() {
        assert!(valid_token(""));
        assert!(valid_token("AbC+/=_-.%09"));
        assert!(!valid_token("a;b=c"));
        assert!(!valid_token("a,b"));
        assert!(!valid_token("a b"));
        assert!(!valid_token("a\"b"));
        assert!(!valid_token("a\r\nSet-Cookie: x=y"));
        assert!(!valid_token(&"a".repeat(MAX_TOKEN_BYTES + 1)));
    }

    #[test]
    fn browser_shaped_detects_origin_and_fetch_metadata() {
        let mut h = HeaderMap::new();
        assert!(!browser_shaped(&h));
        h.insert(header::ORIGIN, HeaderValue::from_static("https://x.test"));
        assert!(browser_shaped(&h));
        let mut h = HeaderMap::new();
        h.insert("sec-fetch-site", HeaderValue::from_static("same-origin"));
        assert!(browser_shaped(&h));
    }
}
