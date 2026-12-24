use std::sync::{Arc, LazyLock, Mutex};

use nsh_core::prelude::*;
use nsh_firebase_analytics::{
    Analytics as Remote, AnalyticsConfig, Consent, ConsentStatus, KeyValueStorage,
};
use nsh_firebase_core::{FirebaseOptions, app::initialize_app};
use serde_json::{Map, Value};

use super::consent::ConsentStore;
use super::time;

#[derive(Clone, Debug, PartialEq)]
pub struct AnalyticsEvent {
    pub name: String,
    pub properties: Value,
    pub at_ms: f64,
}

pub trait Analytics: Send + Sync {
    fn track(&self, event: &str, properties: Value);

    fn events(&self) -> Vec<AnalyticsEvent>;

    fn clear(&self);
}

#[derive(Debug, Default)]
pub struct MemoryAnalytics {
    events: Mutex<Vec<AnalyticsEvent>>,
}

const MEMORY_MAX: usize = 500;

impl Analytics for MemoryAnalytics {
    fn track(&self, event: &str, properties: Value) {
        let tracked = AnalyticsEvent {
            name: event.to_owned(),
            properties,
            at_ms: time::now_ms(),
        };
        let mut events = self.events.lock().expect("analytics events");
        events.push(tracked);
        if events.len() > MEMORY_MAX {
            events.remove(0);
        }
    }

    fn events(&self) -> Vec<AnalyticsEvent> {
        self.events.lock().expect("analytics events").clone()
    }

    fn clear(&self) {
        self.events.lock().expect("analytics events").clear();
    }
}

pub fn sink() -> Arc<dyn Analytics> {
    static SINK: LazyLock<Arc<dyn Analytics>> =
        LazyLock::new(|| Arc::new(MemoryAnalytics::default()));
    SINK.clone()
}

const MEASUREMENT_ID: Option<&str> = option_env!("EQ_GA_MEASUREMENT_ID");
const API_SECRET: Option<&str> = option_env!("EQ_GA_API_SECRET");
const PROJECT_ID: Option<&str> = option_env!("EQ_FIREBASE_PROJECT_ID");
const MP_BASE: &str = "https://www.google-analytics.com";

struct NshStorage;

impl KeyValueStorage for NshStorage {
    fn get(&self, key: &str) -> Option<String> {
        crate::services::storage::kv_get(key)
    }

    fn set(&self, key: &str, value: &str) {
        let _ = crate::services::storage::kv_set(key, value);
    }
}

fn configured(value: Option<&'static str>) -> Option<&'static str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

fn build_remote() -> Option<Remote> {
    let measurement_id = configured(MEASUREMENT_ID)?;
    let api_secret = configured(API_SECRET)?;
    let options = FirebaseOptions {
        project_id: configured(PROJECT_ID).unwrap_or("easyquran").to_owned(),
        ..FirebaseOptions::default()
    };
    let app = initialize_app(options, "[DEFAULT]").ok()?;
    let transport = Arc::new(nsh_firebase_analytics::MeasurementProtocolTransport::new(
        MP_BASE,
        api_secret,
        measurement_id,
    ));
    let remote = Remote::with_parts(
        &app,
        transport,
        Arc::new(nsh_firebase_analytics::SystemClock),
        Arc::new(NshStorage),
        AnalyticsConfig::default(),
    )
    .ok()?;
    remote.set_consent(consent(false));
    Some(remote)
}

thread_local! {
    static REMOTE: Option<Arc<Remote>> = build_remote().map(Arc::new);
}

fn remote() -> Option<Arc<Remote>> {
    REMOTE.with(Clone::clone)
}

fn consent(granted: bool) -> Consent {
    let status = if granted {
        ConsentStatus::Granted
    } else {
        ConsentStatus::Denied
    };
    Consent {
        analytics_storage: status,
        ..Consent::default()
    }
}

fn allowed() -> bool {
    ConsentStore::get().analytics_allowed()
}

fn forbidden_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    ["device", "hint", "session", "csrf", "token", "secret"]
        .iter()
        .any(|word| key.contains(word))
        || key == "key"
        || key.ends_with("_key")
        || key.ends_with("key_id")
}

pub fn scrub(properties: Value) -> Value {
    match properties {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(k, _)| !forbidden_key(k))
                .collect::<Map<String, Value>>(),
        ),
        _ => Value::Object(Map::new()),
    }
}

fn pump(remote: Arc<Remote>) {
    if try_os().is_none() {
        return;
    }
    spawn(async move {
        remote.set_consent(consent(allowed()));
        let now = u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0);
        let _ = remote.poll(now).await;
    });
}

pub fn track(event: &str, properties: Value) {
    let properties = scrub(properties);
    sink().track(event, properties.clone());
    let Some(remote) = remote() else {
        return;
    };
    let granted = allowed();
    remote.set_consent(consent(granted));
    if !granted {
        return;
    }
    let _ = remote.log_event(event, Some(properties));
    pump(remote);
    crate::services::monitoring::report_pending_crashes();
}

pub fn scrub_path(path: &str) -> String {
    if matches!(
        eq_core::routes::parse_path(path),
        Some(eq_core::routes::Link::Reader(_) | eq_core::routes::Link::Zikr { .. })
    ) {
        return "/reader".to_owned();
    }
    let trimmed = path.trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("/yours/cards/")
        && !rest.is_empty()
        && !rest.contains('/')
    {
        return "/yours/cards".to_owned();
    }
    path.to_owned()
}

pub fn screen_view(path: &str) {
    let reported = scrub_path(path);
    let screen = match reported.trim_matches('/') {
        "" => "home".to_owned(),
        other => other.to_owned(),
    };
    sink().track("screen_view", serde_json::json!({ "screen_name": screen }));
    let Some(remote) = remote() else {
        return;
    };
    let granted = allowed();
    remote.set_consent(consent(granted));
    if !granted {
        return;
    }
    let _ = remote.log_screen_view(&screen, Some(&screen));
    pump(remote);
    crate::services::monitoring::report_pending_crashes();
}

pub fn exception(description: &str, fatal: bool) {
    track(
        "exception",
        serde_json::json!({ "description": description, "fatal": fatal }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sending_from_outside_a_runtime_does_not_panic() {
        let app = initialize_app(FirebaseOptions::demo(), "pump-test").unwrap();
        let (remote, _) = Remote::recording(
            &app,
            Arc::new(nsh_firebase_analytics::SystemClock),
            Arc::new(NshStorage),
            AnalyticsConfig::default(),
        )
        .unwrap();
        pump(Arc::new(remote));
    }

    #[test]
    fn device_and_session_keys_never_leave() {
        let out = scrub(serde_json::json!({
            "device_id": "d", "deviceHint": "h", "x-eq-session": "s", "csrf": "c",
            "device_key": "k", "fcm_token": "t", "screen": "home", "fatal": true,
        }));
        assert_eq!(out, serde_json::json!({ "screen": "home", "fatal": true }));
    }
}
