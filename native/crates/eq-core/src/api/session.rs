use std::{cell::RefCell, rc::Rc};

use serde_json::Value;

use super::{ApiError, ApiFuture, HttpError, Secret, config::ApiConfig};
use crate::{
    kv::SecretStore,
    net::{HttpFailure, Method, NetError, NetFuture, Request, Transport},
    sync::transport::{SyncGet, SyncPost},
};

pub const SESSION_HEADER: &str = "x-eq-session";
pub const ROTATED_HEADER: &str = "x-eq-session-rotated";
pub const CSRF_HEADER: &str = "csrf-token";
pub const SESSION_KEY: &str = "eq.session";
pub const CSRF_PATH: &str = "/csrf/v1/generate";
pub const MAX_SESSION_BYTES: usize = 4096;

const CSRF_EXEMPT: &[&str] = &[
    CSRF_PATH,
    "/auth/google/v1/token",
    "/auth/google/v1/token/nonce",
    "/auth/apple/v1/token",
    "/auth/apple/v1/token/nonce",
    "/auth/facebook/v1/token",
    "/auth/github/v1/token",
    "/auth/discord/v1/token",
];

pub fn valid_session_value(value: &str) -> bool {
    value.len() <= MAX_SESSION_BYTES
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_' | b'.' | b'%')
        })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApiReply {
    pub status: u16,
    pub rotated: bool,
    pub body: Value,
}

type Listener = Rc<dyn Fn()>;

pub struct ApiClient {
    config: ApiConfig,
    transport: Rc<dyn Transport>,
    secrets: Rc<dyn SecretStore>,
    csrf: RefCell<Option<Secret>>,
    lost: RefCell<Vec<Listener>>,
}

impl std::fmt::Debug for ApiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiClient")
            .field("config", &self.config)
            .field("has_session", &self.has_session())
            .field("has_csrf", &self.csrf.borrow().is_some())
            .finish_non_exhaustive()
    }
}

impl ApiClient {
    pub fn new(
        config: ApiConfig,
        transport: Rc<dyn Transport>,
        secrets: Rc<dyn SecretStore>,
    ) -> Self {
        Self {
            config,
            transport,
            secrets,
            csrf: RefCell::new(None),
            lost: RefCell::new(Vec::new()),
        }
    }

    pub fn config(&self) -> &ApiConfig {
        &self.config
    }

    pub fn secrets(&self) -> &Rc<dyn SecretStore> {
        &self.secrets
    }

    pub fn has_session(&self) -> bool {
        self.session().is_some()
    }

    pub(super) fn session(&self) -> Option<Secret> {
        self.secrets
            .get(SESSION_KEY)
            .filter(|v| !v.is_empty())
            .map(Secret::from)
    }

    fn keep_session(&self, value: &str) {
        if value.is_empty() {
            self.secrets.remove(SESSION_KEY);
            return;
        }
        if !valid_session_value(value) {
            return;
        }
        if self.secrets.get(SESSION_KEY).as_deref() != Some(value) {
            let _ = self.secrets.set(SESSION_KEY, value);
        }
    }

    pub fn clear_session(&self) {
        self.secrets.remove(SESSION_KEY);
        self.clear_csrf();
    }

    pub fn clear_csrf(&self) {
        *self.csrf.borrow_mut() = None;
    }

    pub fn has_csrf(&self) -> bool {
        self.csrf.borrow().is_some()
    }

    pub fn on_session_lost(&self, listener: impl Fn() + 'static) {
        self.lost.borrow_mut().push(Rc::new(listener));
    }

    fn session_lost(&self) {
        self.clear_session();
        let listeners: Vec<Listener> = self.lost.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    pub async fn refresh_csrf(&self) -> Result<(), ApiError> {
        self.clear_csrf();
        let reply = self.send(Method::Post, CSRF_PATH, None, false).await?;
        let token = reply
            .body
            .get("token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ApiError::Decode("csrf generate returned no token".into()))?;
        *self.csrf.borrow_mut() = Some(Secret::new(token));
        Ok(())
    }

    async fn ensure_csrf(&self) -> Result<(), ApiError> {
        if self.has_csrf() {
            return Ok(());
        }
        self.refresh_csrf().await
    }

    pub async fn get(&self, path: &str) -> Result<ApiReply, ApiError> {
        self.call(Method::Get, path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<ApiReply, ApiError> {
        self.call(Method::Post, path, Some(body)).await
    }

    pub async fn post_empty(&self, path: &str) -> Result<ApiReply, ApiError> {
        self.call(Method::Post, path, None).await
    }

    pub async fn delete(&self, path: &str) -> Result<ApiReply, ApiError> {
        self.call(Method::Delete, path, None).await
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<ApiReply, ApiError> {
        let unsafe_method = method != Method::Get;
        if unsafe_method && !CSRF_EXEMPT.contains(&path) {
            self.ensure_csrf().await?;
        }
        match self.send(method, path, body.as_ref(), true).await {
            Err(ApiError::Http(e)) if e.is_csrf_refusal() && unsafe_method => {
                self.refresh_csrf().await?;
                self.send(method, path, body.as_ref(), false).await
            }
            other => other,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        may_retry: bool,
    ) -> Result<ApiReply, ApiError> {
        let session = self.session();
        let sent_session = session.is_some();
        let mut request = Request::new(method, self.config.url(path))
            .header("accept", "application/json")
            .header(
                SESSION_HEADER,
                session.as_ref().map(Secret::expose).unwrap_or_default(),
            );
        if method != Method::Get
            && let Some(token) = self.csrf.borrow().as_ref()
        {
            request = request.header(CSRF_HEADER, token.expose());
        }
        if let Some(body) = body {
            request.body = serde_json::to_vec(body).map_err(|e| ApiError::Decode(e.to_string()))?;
            request = request.header("content-type", "application/json");
        }

        let response = self.transport.send(request).await?;
        let current = self.session() == session;
        if current && let Some(value) = response.header(SESSION_HEADER) {
            self.keep_session(value);
        }
        let rotated = response.header(ROTATED_HEADER) == Some("1");
        let parsed: Value = if response.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&response.body).unwrap_or(Value::Null)
        };

        if !response.ok() {
            let retry_after = response
                .header("retry-after")
                .and_then(|v| v.trim().parse::<u64>().ok());
            let error = HttpError::decode(response.status, &parsed, retry_after);
            if error.is_csrf_refusal() {
                self.clear_csrf();
                if may_retry {
                    return Err(ApiError::Http(Box::new(error)));
                }
            }
            if error.is_session_lost() && sent_session && current {
                self.session_lost();
            }
            return Err(ApiError::Http(Box::new(error)));
        }

        if rotated && path != CSRF_PATH {
            let refresh: ApiFuture<'_, ()> = Box::pin(self.refresh_csrf());
            if refresh.await.is_err() {
                self.clear_csrf();
            }
        }
        Ok(ApiReply {
            status: response.status,
            rotated,
            body: parsed,
        })
    }
}

fn to_net_error(error: ApiError) -> NetError {
    match error {
        ApiError::Net(net) => net,
        ApiError::Http(http) => NetError::Http(HttpFailure {
            status: http.status,
            retry_after: http.retry_after,
            reason: http.context_str("reason").map(str::to_owned),
            message: http.message,
        }),
        ApiError::Decode(message) => NetError::Decode(message),
    }
}

impl SyncPost for ApiClient {
    fn post_json(&self, path: &str, body: Value) -> NetFuture<'_, Value> {
        let path = path.to_owned();
        Box::pin(async move {
            self.post(&path, body)
                .await
                .map(|reply| reply.body)
                .map_err(to_net_error)
        })
    }
}

impl SyncGet for ApiClient {
    fn get_json(&self, path: &str) -> NetFuture<'_, Value> {
        let path = path.to_owned();
        Box::pin(async move {
            self.get(&path)
                .await
                .map(|reply| reply.body)
                .map_err(to_net_error)
        })
    }
}

impl SyncPost for Rc<ApiClient> {
    fn post_json(&self, path: &str, body: Value) -> NetFuture<'_, Value> {
        self.as_ref().post_json(path, body)
    }
}

impl SyncGet for Rc<ApiClient> {
    fn get_json(&self, path: &str) -> NetFuture<'_, Value> {
        self.as_ref().get_json(path)
    }
}
