//! `eq_core::net::Transport` over NSH `fetch` (PARITY I1, B4): the one
//! network path for API calls, under the `network` capability hosts.
//!
//! What the engines add (NSH 0.5.1 source): nothing of `Origin`,
//! `Sec-Fetch-*` or `Cookie` on desktop (`nsh-engine/src/net.rs`, ureq 3
//! agents without the `cookies` feature) or Android (`Net.java`,
//! `HttpURLConnection` with no `CookieHandler`). Apple platforms use an
//! `NSURLSession` with the default configuration
//! (`nsh-platform-{macos,ios}/src/net.rs` `UrlSessionNetwork::new`), whose
//! shared cookie storage would attach cookies it holds for the host; the
//! API never sends `Set-Cookie` to a native request and replaces any
//! `Cookie` with the `x-eq-session` value, so the session is unaffected.
//! As a guard this transport drops any such header before sending.
//!
//! The session header is added by `eq_core::api`; nothing here logs a
//! request or response.

use std::{future::Future, pin::Pin, task::Poll, time::Duration};

use eq_core::net::{NetError, NetFuture, Request, Response, Transport};
use nsh_core::element::{HttpRequest, fetch, timer};

/// Headers a native request must never carry (devices.md D6).
fn forbidden(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "cookie" || name == "origin" || name.starts_with("sec-fetch-")
}

/// How long an API call may take before it counts as offline: a stalled
/// network fails into the offline states instead of spinning forever.
const API_TIMEOUT: Duration = Duration::from_secs(20);

/// A ranged download chunk (Quran artifacts, 512 KiB) gets longer on a
/// slow line; a timed-out chunk resumes where it stopped.
const CHUNK_TIMEOUT: Duration = Duration::from_secs(60);

/// The time limit for `request`: the engine's `fetch` has none of its own.
fn time_limit(request: &HttpRequest) -> Duration {
    let ranged = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("range"));
    if ranged { CHUNK_TIMEOUT } else { API_TIMEOUT }
}

/// `call`'s output, or [`NetError::Offline`] once `limit` passes first
/// (dropping the call).
async fn within<F: Future + Unpin>(limit: Duration, mut call: F) -> Result<F::Output, NetError> {
    let mut deadline = Box::pin(timer(limit));
    std::future::poll_fn(move |cx| {
        if let Poll::Ready(out) = Pin::new(&mut call).poll(cx) {
            return Poll::Ready(Ok(out));
        }
        if deadline.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(NetError::Offline(format!(
                "timed out after {}s",
                limit.as_secs()
            ))));
        }
        Poll::Pending
    })
    .await
}

/// [`Transport`] over the engine's `fetch`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NshTransport;

impl Transport for NshTransport {
    fn send(&self, request: Request) -> NetFuture<'_, Response> {
        let mut http = HttpRequest::new(request.method.as_str(), request.url);
        for (name, value) in request.headers {
            if !forbidden(&name) {
                http = http.header(name, value);
            }
        }
        if !request.body.is_empty() {
            http = http.body(request.body);
        }
        let limit = time_limit(&http);
        Box::pin(async move {
            let response = within(limit, fetch(http)).await?.map_err(|reason| {
                // `Fetch` merges a capability refusal into its message.
                if reason.contains("capabilit") || reason.contains("not granted") {
                    return NetError::Refused(reason);
                }
                NetError::Offline(reason)
            })?;
            Ok(Response {
                status: response.status(),
                headers: response.head.headers,
                body: response.body,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::forbidden;

    #[test]
    fn browser_headers_are_dropped() {
        assert!(forbidden("Cookie") && forbidden("origin") && forbidden("Sec-Fetch-Mode"));
        assert!(!forbidden("x-eq-session") && !forbidden("csrf-token"));
    }
}
