use std::{cell::RefCell, future::Future, pin::Pin, rc::Rc, task::Poll, time::Duration};

use eq_core::{
    kv::{KeyValue, KvError, SecretStore},
    net::{NetError, NetFuture, Request, Response, Transport},
};
use nsh_core::{
    JsonValue,
    element::{HttpRequest, fetch, timer},
};
use serde::Serialize;

pub(crate) fn now_ms() -> i64 {
    nsh_core::time::unix_ms() as i64
}

pub(crate) fn json<T: Serialize>(value: &T) -> JsonValue {
    serde_json::to_value(value).unwrap_or(JsonValue::Null)
}

pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn off_thread<R: Send + 'static>(
    f: impl FnOnce() -> R + Send + 'static,
) -> Result<R, String> {
    nsh_core::prelude::blocking(f)
        .await
        .map_err(|e| format!("worker: {e}"))
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn off_thread<R: Send + 'static>(
    f: impl FnOnce() -> R + Send + 'static,
) -> Result<R, String> {
    Ok(f())
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct BridgeKv;

impl KeyValue for BridgeKv {
    fn get(&self, key: &str) -> Option<String> {
        crate::services::storage::kv_get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        crate::services::storage::kv_set(key, value)
    }

    fn remove(&self, key: &str) {
        crate::services::storage::kv_remove(key);
    }

    fn keys(&self) -> Vec<String> {
        crate::services::storage::kv_keys()
    }
}

thread_local! {
    static SECRETS: RefCell<Option<Rc<dyn SecretStore>>> = const { RefCell::new(None) };
}

pub fn install_secrets(store: Rc<dyn SecretStore>) {
    SECRETS.with(|s| *s.borrow_mut() = Some(store));
}

pub(crate) fn secrets() -> Rc<dyn SecretStore> {
    SECRETS.with(|s| {
        let mut slot = s.borrow_mut();
        slot.get_or_insert_with(|| {
            let platform = crate::services::storage::PlatformSecrets::open(
                crate::services::files::app_data_dir(),
            );
            Rc::new(crate::services::storage::SharedSecrets(platform))
        })
        .clone()
    })
}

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
    if ranged {
        return CHUNK_TIMEOUT;
    }
    API_TIMEOUT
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
pub(crate) struct BridgeTransport;

impl Transport for BridgeTransport {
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

pub(crate) fn asset_url(path: &str) -> String {
    format!("asset:/@{}/{path}", env!("CARGO_PKG_NAME"))
}

pub(crate) async fn read_asset(path: &str) -> Result<Vec<u8>, String> {
    let response = fetch(asset_url(path)).await?;
    if !response.ok() {
        return Err(format!("asset {path}: status {}", response.status()));
    }
    Ok(response.body)
}
