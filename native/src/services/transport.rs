use std::{future::Future, pin::Pin, task::Poll, time::Duration};

use eq_core::net::{NetError, NetFuture, Request, Response, Transport};
use nsh_core::element::{HttpRequest, fetch, timer};

fn forbidden(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "cookie" || name == "origin" || name.starts_with("sec-fetch-")
}

const API_TIMEOUT: Duration = Duration::from_secs(20);

const CHUNK_TIMEOUT: Duration = Duration::from_secs(60);

fn time_limit(request: &HttpRequest) -> Duration {
    let ranged = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("range"));
    if ranged { CHUNK_TIMEOUT } else { API_TIMEOUT }
}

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
