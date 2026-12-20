use nsh_core::{prelude::*, storage::Storage};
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

#[derive(Clone, Copy)]
pub struct ConsentStore {
    state: Signal<State>,
}

impl ConsentStore {
    pub fn get() -> ConsentStore {
        let state = global::<State>();
        if !state.with_untracked(|s| s.loaded) {
            let flags = Storage::get_item(STORAGE_KEY)
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .map(|v| ConsentFlags::decode(&v))
                .unwrap_or_default();
            state.update(|s| {
                s.loaded = true;
                s.flags = flags;
            });
        }
        ConsentStore { state }
    }

    pub fn current(self) -> ConsentFlags {
        self.state.with(|s| s.flags)
    }

    pub fn analytics(self) -> bool {
        self.state.with(|s| s.flags.analytics && !s.minor)
    }

    pub fn advertising(self) -> bool {
        self.state.with(|s| s.flags.advertising && !s.minor)
    }

    pub fn analytics_allowed(self) -> bool {
        self.state
            .with(|s| s.flags.analytics && !s.minor && s.auth_resolved)
    }

    pub fn advertising_allowed(self) -> bool {
        self.state
            .with(|s| s.flags.advertising && !s.minor && s.auth_resolved)
    }

    pub fn minor_gate(self) -> bool {
        self.state.with(|s| s.minor)
    }

    pub fn set(self, analytics: Option<bool>, advertising: Option<bool>) {
        let mut flags = self.state.with_untracked(|s| s.flags);
        if let Some(on) = analytics {
            flags.analytics = on;
        }
        if let Some(on) = advertising {
            flags.advertising = on;
        }
        if let Err(e) = Storage::set_item(STORAGE_KEY, flags.to_value().to_string()) {
            log::warn!("consent not saved: {e:?}");
        }
        self.state.update(|s| s.flags = flags);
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
        if self.state.with_untracked(|s| s.minor) != on {
            self.state.update(|s| s.minor = on);
        }
    }

    pub fn mark_auth_resolved(self) {
        if !self.state.with_untracked(|s| s.auth_resolved) {
            self.state.update(|s| s.auth_resolved = true);
        }
    }
}
