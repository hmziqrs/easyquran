use std::cell::RefCell;

use nsh_core::prelude::*;
use serde_json::Value;

use super::{
    analytics, consent::ConsentStore, env, files, monitoring, notifications, passkeys, push,
    wake_lock::WakeLock,
};

thread_local! {
    static AWAKE: RefCell<Option<WakeLock>> = const { RefCell::new(None) };
}

#[module]
pub struct EqPlatform;

#[module]
impl EqPlatform {
    pub fn env(name: String) -> Option<String> {
        env::get(&name).map(str::to_owned)
    }

    pub fn env_names() -> Vec<String> {
        env::NAMES.iter().map(|name| (*name).to_owned()).collect()
    }

    // why: analytics spawns its send, which panics in a synchronous module call.
    pub async fn track(event: String, properties: Option<String>) {
        let properties = properties
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .unwrap_or(Value::Object(Default::default()));
        analytics::track(&event, properties);
    }

    pub async fn screen_view(path: String) {
        analytics::screen_view(&path);
    }

    pub async fn exception(description: String, fatal: bool) {
        analytics::exception(&monitoring::crash_description(&description, None), fatal);
    }

    pub fn breadcrumb(message: String) {
        monitoring::breadcrumb(&message);
    }

    pub fn analytics_allowed() -> bool {
        ConsentStore::get().analytics_allowed()
    }

    pub fn analytics_consent() -> bool {
        ConsentStore::get().current().analytics
    }

    pub fn set_consent(analytics: Option<bool>, advertising: Option<bool>) {
        ConsentStore::get().set(analytics, advertising);
    }

    pub fn set_minor_account(minor: bool) {
        ConsentStore::get().set_minor_account(minor);
    }

    pub fn mark_auth_resolved() {
        ConsentStore::get().mark_auth_resolved();
    }

    pub fn push_configured() -> bool {
        push::configure();
        push::configured()
    }

    pub fn is_fcm_token(token: String) -> bool {
        push::is_fcm_token(&token)
    }

    pub fn delete_push_token(known_token: bool) {
        push::delete_token(known_token);
    }

    pub async fn show_push_hint() -> bool {
        notifications::show_push_hint().await
    }

    pub async fn schedule_daily_reminder(
        title: String,
        body: String,
        minute: f64,
        zone: String,
        quiet_start: Option<f64>,
        quiet_end: Option<f64>,
    ) -> bool {
        let quiet = quiet_start
            .zip(quiet_end)
            .map(|(start, end)| (minute_of_day(start), minute_of_day(end)));
        let reminder = notifications::DailyReminder {
            id: REMINDER_ID,
            title,
            body,
            minute: minute_of_day(minute),
            zone,
            quiet,
        };
        notifications::schedule_daily_reminder(&reminder).await
    }

    pub fn cancel_daily_reminder() {
        notifications::cancel_daily_reminder(REMINDER_ID);
    }

    pub async fn passkeys_available() -> bool {
        passkeys::available().await
    }

    pub fn hold_screen_awake(on: bool) {
        AWAKE.with(|slot| {
            let mut slot = slot.borrow_mut();
            match (on, slot.is_some()) {
                (true, false) => *slot = Some(WakeLock::acquire()),
                (false, true) => *slot = None,
                _ => {}
            }
        });
    }

    pub fn asset_url(path: String) -> String {
        files::asset_url(&path)
    }

    pub fn app_data_dir() -> Option<String> {
        files::app_data_dir().map(|dir| dir.to_string_lossy().into_owned())
    }

    pub fn quran_dir() -> Option<String> {
        files::quran_dir().map(|dir| dir.to_string_lossy().into_owned())
    }
}

const REMINDER_ID: &str = "goal-reminder";

fn minute_of_day(value: f64) -> u16 {
    value.clamp(0.0, 1439.0) as u16
}
