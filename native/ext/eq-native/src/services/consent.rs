use std::sync::{Mutex, OnceLock};

use crate::services::storage::{kv_get, kv_set};
use serde_json::{Value, json};

pub const STORAGE_KEY: &str = "easyquran.consent";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsentFlags {
    pub analytics: bool,
    pub advertising: bool,
}

impl ConsentFlags {
    pub fn decode(raw: &Value) -> Self {
        Self {
            analytics: raw.get("analytics") == Some(&Value::Bool(true)),
            advertising: raw.get("advertising") == Some(&Value::Bool(true)),
        }
    }

    pub fn to_value(self) -> Value {
        json!({ "analytics": self.analytics, "advertising": self.advertising })
    }
}

#[derive(Clone, Default)]
struct State {
    loaded: bool,
    flags: ConsentFlags,
    minor: bool,
    auth_resolved: bool,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn lock() -> std::sync::MutexGuard<'static, State> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Copy)]
pub struct ConsentStore;

impl ConsentStore {
    pub fn get() -> ConsentStore {
        let mut s = lock();
        if !s.loaded {
            let flags = kv_get(STORAGE_KEY)
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .map(|v| ConsentFlags::decode(&v))
                .unwrap_or_default();
            s.loaded = true;
            s.flags = flags;
        }
        ConsentStore
    }

    pub fn current(self) -> ConsentFlags {
        lock().flags
    }

    pub fn analytics(self) -> bool {
        let s = lock();
        s.flags.analytics && !s.minor
    }

    pub fn advertising(self) -> bool {
        let s = lock();
        s.flags.advertising && !s.minor
    }

    pub fn analytics_allowed(self) -> bool {
        let s = lock();
        s.flags.analytics && !s.minor && s.auth_resolved
    }

    pub fn advertising_allowed(self) -> bool {
        let s = lock();
        s.flags.advertising && !s.minor && s.auth_resolved
    }

    pub fn minor_gate(self) -> bool {
        lock().minor
    }

    pub fn set(self, analytics: Option<bool>, advertising: Option<bool>) {
        let flags = {
            let mut s = lock();
            if let Some(on) = analytics {
                s.flags.analytics = on;
            }
            if let Some(on) = advertising {
                s.flags.advertising = on;
            }
            s.flags
        };
        if let Err(e) = kv_set(STORAGE_KEY, &flags.to_value().to_string()) {
            log::warn!("consent not saved: {e:?}");
        }
    }

    pub fn set_analytics(self, on: bool) {
        self.set(Some(on), None);
    }

    pub fn allow_all(self) {
        self.set(Some(true), Some(true));
    }

    pub fn deny_all(self) {
        self.set(Some(false), Some(false));
    }

    pub fn set_minor_account(self, on: bool) {
        lock().minor = on;
    }

    pub fn mark_auth_resolved(self) {
        lock().auth_resolved = true;
    }
}
