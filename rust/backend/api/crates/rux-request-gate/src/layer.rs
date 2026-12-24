use std::collections::BTreeMap;
use std::future::Future;
use std::net::{IpAddr, Ipv6Addr};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::http::{HeaderName, HeaderValue};
use axum::response::{IntoResponse, Response};
use tower::{Layer, Service};
use tracing::warn;

use crate::ip::{ClientIpIdentitySource, IdentitySource, RequestIdentity};
use crate::store::RateLimitStore;

static X_RATELIMIT_LIMIT: HeaderName = HeaderName::from_static("x-ratelimit-limit");
static X_RATELIMIT_REMAINING: HeaderName = HeaderName::from_static("x-ratelimit-remaining");
static X_RATELIMIT_RESET: HeaderName = HeaderName::from_static("x-ratelimit-reset");

const MAX_429_PATH_LABELS: usize = 64;
const OTHER_429_PATH: &str = "(other)";
static BLOCKED_BY_PATH: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

fn record_429(path: &str) {
    if let Ok(mut map) = BLOCKED_BY_PATH.lock() {
        count_bounded(&mut map, path, MAX_429_PATH_LABELS);
    }
}

fn count_bounded(map: &mut BTreeMap<String, u64>, path: &str, max_labels: usize) {
    if let Some(n) = map.get_mut(path) {
        *n += 1;
        return;
    }
    let label = if map.len() < max_labels {
        path.to_string()
    } else {
        OTHER_429_PATH.to_string()
    };
    *map.entry(label).or_insert(0) += 1;
}

pub fn blocked_by_path() -> Vec<(String, u64)> {
    match BLOCKED_BY_PATH.lock() {
        Ok(map) => map.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        Err(_) => Vec::new(),
    }
}

pub const LOW_SUBJECT_SCORE: f64 = 0.5;

pub fn scaled_max(max: u64, subject_score: f64) -> u64 {
    if subject_score >= LOW_SUBJECT_SCORE {
        return max;
    }
    (max / 2).max(1)
}

#[async_trait::async_trait]
pub trait Escalation: Send + Sync {
    async fn active_ban(&self, identity: &RequestIdentity) -> Option<u64>;

    fn observe_allowed(&self, identity: &RequestIdentity, count: u64, response: &Response);

    async fn on_first_block(&self, identity: &RequestIdentity) -> Option<u64>;
}

#[derive(Debug, Clone, Copy)]
pub struct BlockInfo {
    pub retry_after_secs: u64,
    pub max_requests: u64,
    pub window_secs: u64,
    pub count: u64,
    pub ttl: u64,
}

type BlockFn = Arc<dyn Fn(BlockInfo) -> Response + Send + Sync>;
type UnavailableFn = Arc<dyn Fn() -> Response + Send + Sync>;
type AppliesFn = Arc<dyn Fn(&axum::extract::Request) -> bool + Send + Sync>;

#[derive(Clone)]
pub enum PathKey {
    Raw,
    Fixed(&'static str),
    Matched,
}

#[derive(Clone)]
pub struct RateLimitLayer {
    store: Arc<dyn RateLimitStore>,
    max_requests: u64,
    window_secs: u64,
    identity_source: Arc<dyn IdentitySource>,
    path_key: PathKey,
    applies: AppliesFn,
    on_block: BlockFn,
    on_unavailable: UnavailableFn,
    escalation: Option<Arc<dyn Escalation>>,
    retry_after_cap: Option<u64>,
    subject_score: f64,
}

impl RateLimitLayer {
    pub fn new(store: Arc<dyn RateLimitStore>, max_requests: u64, window_secs: u64) -> Self {
        Self {
            store,
            max_requests,
            window_secs,
            identity_source: Arc::new(ClientIpIdentitySource),
            path_key: PathKey::Raw,
            applies: Arc::new(|_| true),
            on_block: Arc::new(default_on_block),
            on_unavailable: Arc::new(default_on_unavailable),
            escalation: None,
            retry_after_cap: None,
            subject_score: 1.0,
        }
    }

    pub fn with_identity(
        store: Arc<dyn RateLimitStore>,
        max_requests: u64,
        window_secs: u64,
        identity_source: Arc<dyn IdentitySource>,
    ) -> Self {
        Self {
            store,
            max_requests,
            window_secs,
            identity_source,
            path_key: PathKey::Raw,
            applies: Arc::new(|_| true),
            on_block: Arc::new(default_on_block),
            on_unavailable: Arc::new(default_on_unavailable),
            escalation: None,
            retry_after_cap: None,
            subject_score: 1.0,
        }
    }

    pub fn builder(
        store: Arc<dyn RateLimitStore>,
        max_requests: u64,
        window_secs: u64,
    ) -> RateLimitLayerBuilder {
        RateLimitLayerBuilder {
            layer: Self::new(store, max_requests, window_secs),
        }
    }

    pub fn with_escalation(mut self, escalation: Option<Arc<dyn Escalation>>) -> Self {
        self.escalation = escalation;
        self
    }
}

pub struct RateLimitLayerBuilder {
    layer: RateLimitLayer,
}

impl RateLimitLayerBuilder {
    pub fn identity_source(mut self, src: Arc<dyn IdentitySource>) -> Self {
        self.layer.identity_source = src;
        self
    }
    pub fn path_key(mut self, mode: PathKey) -> Self {
        self.layer.path_key = mode;
        self
    }
    pub fn applies<F>(mut self, predicate: F) -> Self
    where
        F: Fn(&axum::extract::Request) -> bool + Send + Sync + 'static,
    {
        self.layer.applies = Arc::new(predicate);
        self
    }
    pub fn on_block<F>(mut self, f: F) -> Self
    where
        F: Fn(BlockInfo) -> Response + Send + Sync + 'static,
    {
        self.layer.on_block = Arc::new(f);
        self
    }
    pub fn on_unavailable<F>(mut self, f: F) -> Self
    where
        F: Fn() -> Response + Send + Sync + 'static,
    {
        self.layer.on_unavailable = Arc::new(f);
        self
    }
    pub fn subject_score(mut self, score: f64) -> Self {
        let score = if score.is_finite() {
            score.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if score < LOW_SUBJECT_SCORE {
            warn!(
                subject_score = score,
                "rate-limit subject score is low: budget halved (operator event)"
            );
        }
        self.layer.subject_score = score;
        self
    }
    pub fn retry_after_cap(mut self, secs: u64) -> Self {
        self.layer.retry_after_cap = Some(secs);
        self
    }
    pub fn build(self) -> RateLimitLayer {
        self.layer
    }
}

impl<Inner> Layer<Inner> for RateLimitLayer {
    type Service = RateLimitMiddleware<Inner>;

    fn layer(&self, inner: Inner) -> Self::Service {
        RateLimitMiddleware {
            inner,
            layer: self.clone(),
        }
    }
}

#[derive(Clone)]
pub struct RateLimitMiddleware<Inner> {
    inner: Inner,
    layer: RateLimitLayer,
}

impl<Inner> Service<axum::extract::Request> for RateLimitMiddleware<Inner>
where
    Inner: Service<axum::extract::Request, Response = Response> + Clone + Send + 'static,
    Inner::Future: Send + 'static,
{
    type Response = Inner::Response;
    type Error = Inner::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: axum::extract::Request) -> Self::Future {
        let layer = self.layer.clone();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let max = scaled_max(layer.max_requests, layer.subject_score);
            if !(layer.applies)(&req) {
                return inner.call(req).await;
            }
            let identity = layer.identity_source.resolve(&req);
            let id_key = match &identity {
                Some(RequestIdentity::External(ip)) => canonical_unit_key(*ip),
                Some(id) => id.bucket_key(),
                None => "unknown".to_string(),
            };

            let path = match layer.path_key {
                PathKey::Raw => req.uri().path().to_string(),
                PathKey::Fixed(c) => c.to_string(),
                PathKey::Matched => req
                    .extensions()
                    .get::<axum::extract::MatchedPath>()
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_else(|| req.uri().path().to_string()),
            };

            if let Some(esc) = &layer.escalation {
                if let Some(id) = identity.as_ref().filter(|i| i.is_external_ip()) {
                    if let Some(retry_after) = esc.active_ban(id).await {
                        record_429(&path);
                        return Ok(blocked_response(
                            &layer,
                            BlockInfo {
                                retry_after_secs: retry_after,
                                max_requests: max,
                                window_secs: layer.window_secs,
                                count: max + 1,
                                ttl: retry_after,
                            },
                        ));
                    }
                }
            }

            let key = format!("ratelimit:{}:{}", id_key, path);

            let (count, ttl) = match layer
                .store
                .incr_expire(&key, Duration::from_secs(layer.window_secs))
                .await
            {
                Ok(values) => values,
                Err(err) => {
                    warn!(
                        error = %err,
                        key = %key,
                        "Rate-limit store error, rejecting (fail-closed)"
                    );
                    return Ok((layer.on_unavailable)());
                }
            };

            if count > max {
                if count == max + 1 {
                    if let Some(esc) = &layer.escalation {
                        if let Some(id) = identity.as_ref().filter(|i| i.is_external_ip()) {
                            if let Some(retry_after) = esc.on_first_block(id).await {
                                record_429(&path);
                                return Ok(blocked_response(
                                    &layer,
                                    BlockInfo {
                                        retry_after_secs: retry_after,
                                        max_requests: max,
                                        window_secs: layer.window_secs,
                                        count,
                                        ttl: retry_after,
                                    },
                                ));
                            }
                        }
                    }
                }

                record_429(&path);
                warn!(
                    identity = %id_key,
                    path,
                    count,
                    limit = max,
                    window_secs = layer.window_secs,
                    "Rate limit exceeded"
                );

                return Ok(blocked_response(
                    &layer,
                    BlockInfo {
                        retry_after_secs: ttl,
                        max_requests: max,
                        window_secs: layer.window_secs,
                        count,
                        ttl,
                    },
                ));
            }

            let response = inner.call(req).await?;

            if let Some(esc) = &layer.escalation {
                if let Some(id) = identity.as_ref().filter(|i| i.is_external_ip()) {
                    esc.observe_allowed(id, count, &response);
                }
            }

            let remaining = max.saturating_sub(count);
            let mut response = response;
            let headers = response.headers_mut();
            insert_header(headers, &X_RATELIMIT_LIMIT, max);
            insert_header(headers, &X_RATELIMIT_REMAINING, remaining);
            insert_header(headers, &X_RATELIMIT_RESET, ttl);

            Ok(response)
        })
    }
}

pub fn canonical_unit_key(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => format!("{v4}/32"),
        IpAddr::V6(v6) => {
            let mut net = v6.octets();
            net[8..].fill(0);
            format!("{}/64", Ipv6Addr::from(net))
        }
    }
}

fn blocked_response(layer: &RateLimitLayer, mut info: BlockInfo) -> Response {
    if let Some(cap) = layer.retry_after_cap {
        info.retry_after_secs = info.retry_after_secs.min(cap);
    }
    let retry_after = info.retry_after_secs;
    let mut response = (layer.on_block)(info);
    let headers = response.headers_mut();
    insert_header(headers, &X_RATELIMIT_LIMIT, info.max_requests);
    insert_header(headers, &X_RATELIMIT_REMAINING, 0u64);
    insert_header(headers, &X_RATELIMIT_RESET, info.ttl);
    insert_header(headers, &axum::http::header::RETRY_AFTER, retry_after);
    response
}

fn insert_header(headers: &mut axum::http::HeaderMap, name: &HeaderName, value: u64) {
    let val =
        HeaderValue::from_str(&value.to_string()).unwrap_or_else(|_| HeaderValue::from_static("0"));
    headers.insert(name, val);
}

fn default_on_block(info: BlockInfo) -> Response {
    (
        axum::http::StatusCode::TOO_MANY_REQUESTS,
        axum::Json(serde_json::json!({
            "error": "rate_limited",
            "message": format!("Too many requests. Try again in {} seconds.", info.retry_after_secs),
            "retryAfter": info.retry_after_secs,
        })),
    )
        .into_response()
}

fn default_on_unavailable() -> Response {
    (
        axum::http::StatusCode::SERVICE_UNAVAILABLE,
        axum::Json(serde_json::json!({
            "error": "rate limit service unavailable",
            "message": "Could not reach the rate-limit store. Try again shortly."
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ip::IdentitySource;
    use crate::store::InMemoryStore;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use tower::Service;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct OkService;
    impl Service<axum::extract::Request> for OkService {
        type Response = Response;
        type Error = std::convert::Infallible;
        type Future = Pin<Box<dyn Future<Output = Result<Response, Self::Error>> + Send>>;
        fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, _: axum::extract::Request) -> Self::Future {
            Box::pin(async { Ok(Response::new(axum::body::Body::empty())) })
        }
    }

    struct StaticExternal;
    impl IdentitySource for StaticExternal {
        fn resolve(&self, _: &axum::extract::Request) -> Option<RequestIdentity> {
            Some(RequestIdentity::External(IpAddr::V4(Ipv4Addr::new(
                203, 0, 113, 5,
            ))))
        }
    }

    struct CountingEscalation {
        first_blocks: AtomicU32,
        observes: AtomicU32,
        active_bans: AtomicU32,
    }
    #[async_trait::async_trait]
    impl Escalation for CountingEscalation {
        async fn active_ban(&self, _: &RequestIdentity) -> Option<u64> {
            self.active_bans.fetch_add(1, Ordering::Relaxed);
            None
        }
        fn observe_allowed(&self, _: &RequestIdentity, _: u64, _: &Response) {
            self.observes.fetch_add(1, Ordering::Relaxed);
        }
        async fn on_first_block(&self, _: &RequestIdentity) -> Option<u64> {
            self.first_blocks.fetch_add(1, Ordering::Relaxed);
            None
        }
    }

    fn req() -> axum::extract::Request {
        axum::http::Request::builder()
            .method("GET")
            .uri("/quran/x")
            .body(axum::body::Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn flood_calls_on_first_block_once_per_window() {
        let store = Arc::new(InMemoryStore::default()) as Arc<dyn RateLimitStore>;
        let esc = Arc::new(CountingEscalation {
            first_blocks: AtomicU32::new(0),
            observes: AtomicU32::new(0),
            active_bans: AtomicU32::new(0),
        });
        let layer = RateLimitLayer::builder(store, 5, 60)
            .identity_source(Arc::new(StaticExternal))
            .path_key(PathKey::Fixed("quran-v1"))
            .build()
            .with_escalation({
                let esc_dyn: Arc<dyn Escalation> = esc.clone();
                Some(esc_dyn)
            });
        let svc = layer.layer(OkService);

        let mut blocked = 0u32;
        let mut allowed = 0u32;
        for _ in 0..10 {
            let resp = svc.clone().oneshot(req()).await.unwrap();
            if resp.status() == axum::http::StatusCode::OK {
                allowed += 1;
            } else {
                blocked += 1;
            }
        }
        assert_eq!(allowed, 5);
        assert_eq!(blocked, 5);

        assert_eq!(
            esc.first_blocks.load(Ordering::Relaxed),
            1,
            "on_first_block must fire exactly once per window (count == max+1)"
        );
        assert_eq!(
            esc.observes.load(Ordering::Relaxed),
            5,
            "observe_allowed runs once per allowed request"
        );
        assert_eq!(esc.active_bans.load(Ordering::Relaxed), 10);
    }

    #[tokio::test]
    async fn escalation_none_preserves_exact_legacy_path() {
        let store = Arc::new(InMemoryStore::default()) as Arc<dyn RateLimitStore>;
        let layer = RateLimitLayer::builder(store.clone(), 2, 60)
            .identity_source(Arc::new(StaticExternal))
            .path_key(PathKey::Fixed("quran-v1"))
            .build();
        let svc = layer.layer(OkService);

        let r1 = svc.clone().oneshot(req()).await.unwrap();
        assert_eq!(r1.status(), axum::http::StatusCode::OK);
        let r3 = svc.clone().oneshot(req()).await.unwrap();
        let r3b = svc.clone().oneshot(req()).await.unwrap();
        assert_eq!(r3.status(), axum::http::StatusCode::OK);
        assert_eq!(r3b.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
    }

    #[test]
    fn canonical_unit_key_mirrors_ban_unit() {
        assert_eq!(
            canonical_unit_key(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5))),
            "203.0.113.5/32"
        );
        assert_eq!(
            canonical_unit_key(IpAddr::V6(Ipv6Addr::new(
                0x2001, 0x0db8, 0, 0, 0, 0, 0, 0x1
            ))),
            "2001:db8::/64"
        );
        let a = canonical_unit_key(IpAddr::V6(Ipv6Addr::new(
            0x2001, 0x0db8, 0, 0, 0, 0, 0, 0x1,
        )));
        let b = canonical_unit_key(IpAddr::V6(Ipv6Addr::new(
            0x2001, 0x0db8, 0, 0, 0, 0, 0, 0xabcd,
        )));
        assert_eq!(a, b, "a /64 range must key to one fixed bucket");
    }

    #[test]
    fn subject_score_default_keeps_the_budget() {
        for max in [1u64, 2, 60, 600] {
            assert_eq!(scaled_max(max, 1.0), max);
        }
        assert_eq!(
            scaled_max(60, 0.5),
            60,
            "0.5 is not low: the floor is strict"
        );
    }

    #[test]
    fn subject_score_low_halves_budget_never_below_one() {
        assert_eq!(scaled_max(60, 0.25), 30);
        assert_eq!(scaled_max(3, 0.0), 1);
        assert_eq!(scaled_max(1, 0.0), 1);
    }

    #[test]
    fn subject_score_builder_clamps_and_defaults_non_finite() {
        let store = Arc::new(InMemoryStore::default()) as Arc<dyn RateLimitStore>;
        let base = || RateLimitLayer::builder(store.clone(), 5, 60);
        assert_eq!(base().build().subject_score, 1.0);
        assert_eq!(base().subject_score(f64::NAN).build().subject_score, 1.0);
        assert_eq!(base().subject_score(2.5).build().subject_score, 1.0);
        assert_eq!(base().subject_score(-3.0).build().subject_score, 0.0);
    }

    #[tokio::test]
    async fn low_subject_score_lowers_the_budget_but_default_does_not() {
        let store = Arc::new(InMemoryStore::default()) as Arc<dyn RateLimitStore>;
        let default = RateLimitLayer::builder(store.clone(), 4, 60)
            .path_key(PathKey::Fixed("a7-default"))
            .build()
            .layer(OkService);
        let mut ok = 0;
        for _ in 0..5 {
            if default.clone().oneshot(req()).await.unwrap().status() == axum::http::StatusCode::OK
            {
                ok += 1;
            }
        }
        assert_eq!(ok, 4);

        let low = RateLimitLayer::builder(store, 4, 60)
            .path_key(PathKey::Fixed("a7-low"))
            .subject_score(0.25)
            .build()
            .layer(OkService);
        let mut ok = 0;
        let mut limit_header = None;
        for _ in 0..5 {
            let resp = low.clone().oneshot(req()).await.unwrap();
            if resp.status() == axum::http::StatusCode::OK {
                ok += 1;
            } else {
                limit_header = resp.headers().get("x-ratelimit-limit").cloned();
            }
        }
        assert_eq!(ok, 2);
        assert_eq!(
            limit_header.unwrap(),
            "2",
            "emitted limit follows the budget"
        );
    }

    #[test]
    fn path_label_map_is_bounded_and_overflow_is_counted() {
        let mut map = BTreeMap::new();
        for i in 0..200 {
            count_bounded(&mut map, &format!("/spray/{i}"), 8);
        }
        assert_eq!(map.len(), 9);
        assert_eq!(map.get(OTHER_429_PATH), Some(&192));
        assert_eq!(map.values().sum::<u64>(), 200);
    }

    #[derive(Clone)]
    struct SharedBuf(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for SharedBuf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn route_level_429_logs_at_warn_and_is_counted() {
        let buf = Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
        let sink = SharedBuf(buf.clone());
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || sink.clone())
            .with_ansi(false)
            .with_max_level(tracing::Level::DEBUG)
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);

        let store = Arc::new(InMemoryStore::default()) as Arc<dyn RateLimitStore>;
        let layer = RateLimitLayer::builder(store, 1, 60)
            .identity_source(Arc::new(StaticExternal))
            .path_key(PathKey::Fixed("a5-warn-route"))
            .build();
        let mut svc = layer.layer(OkService);
        let first = svc.call(req()).await.unwrap();
        assert_eq!(first.status(), axum::http::StatusCode::OK);
        let second = svc.call(req()).await.unwrap();
        assert_eq!(second.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);

        let logged = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
        let line = logged
            .lines()
            .find(|l| l.contains("Rate limit exceeded"))
            .unwrap_or_else(|| panic!("no 429 log line in: {logged}"));
        assert!(line.contains("WARN"), "429 must log at warn: {line}");
        assert!(line.contains("a5-warn-route"), "path field missing: {line}");
        assert!(line.contains("limit=1"), "limit field missing: {line}");
        assert!(line.contains("count=2"), "count field missing: {line}");

        assert!(
            blocked_by_path()
                .iter()
                .any(|(p, n)| p == "a5-warn-route" && *n >= 1),
            "route 429 not counted"
        );
    }
}
