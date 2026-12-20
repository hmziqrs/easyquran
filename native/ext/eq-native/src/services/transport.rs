use eq_core::net::{NetError, NetFuture, Request, Response, Transport};
use nsh_core::element::HttpRequest;
use nsh_http::{Error as HttpError, HttpClient, RetryPolicy};

fn forbidden(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "cookie" || name == "origin" || name.starts_with("sec-fetch-")
}

const API_TIMEOUT_MS: u64 = 20_000;

const CHUNK_TIMEOUT_MS: u64 = 60_000;

fn time_limit_ms(request: &HttpRequest) -> u64 {
    let ranged = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("range"));
    if ranged {
        CHUNK_TIMEOUT_MS
    } else {
        API_TIMEOUT_MS
    }
}

fn offline(error: HttpError, limit_ms: u64) -> NetError {
    match error {
        HttpError::Network { message } => NetError::Offline(message),
        HttpError::Timeout => NetError::Offline(format!("timed out after {}s", limit_ms / 1000)),
        other => NetError::Offline(other.to_string()),
    }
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
        let limit_ms = time_limit_ms(&http);
        let client = HttpClient::builder()
            .timeout_ms(limit_ms)
            .retry(RetryPolicy::off()) // why: nsh-http retries idempotent methods by default (2 times); the caller owns retries
            .build();
        Box::pin(async move {
            match client.send_request(http).await {
                Ok(response) => Ok(Response {
                    status: response.status(),
                    headers: response.head.headers,
                    body: response.body,
                }),
                Err(HttpError::HttpStatus {
                    status,
                    body,
                    headers,
                }) => Ok(Response {
                    status,
                    headers,
                    body: body.into_bytes(),
                }),
                Err(HttpError::RefusedByCapability { message }) => Err(NetError::Refused(message)),
                Err(error) => Err(offline(error, limit_ms)),
            }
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
