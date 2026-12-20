use eq_core::routes::{Link, SCHEME, StaticPage, link_path};
use nsh_core::{
    notifications::Notification,
    prelude::{next_notification_press, show_notification, spawn},
};

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg(target_os = "macos")]
mod foreign;
#[cfg(target_os = "windows")]
mod windows;

const PUSH_TITLE: &str = "EasyQuran";
const PUSH_BODY: &str = "Open EasyQuran to view notifications.";
const PUSH_TAG: &str = "easyquran-notifications";

pub async fn show_push_hint() -> bool {
    show_notification(Notification::new(PUSH_TAG, PUSH_TITLE, PUSH_BODY)).await
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyReminder {
    pub id: &'static str,
    pub title: String,
    pub body: String,
    pub minute: u16,
    pub zone: String,
    pub quiet: Option<(u16, u16)>,
}

#[cfg(debug_assertions)]
pub struct DebugReminderScheduler {
    pub schedule: fn(&DailyReminder),
    pub cancel: fn(&str),
}

impl DailyReminder {
    #[cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(dead_code))]
    fn clock(&self) -> (u8, u8) {
        let part = |n: u16| u8::try_from(n).unwrap_or(0);
        let minute = self.minute.min(1439);
        (part(minute / 60), part(minute % 60))
    }
}

#[cfg_attr(
    not(any(target_os = "android", target_os = "windows")),
    allow(dead_code)
)]
fn press_link() -> String {
    let path = link_path(&Link::Page(StaticPage::Account)).unwrap_or_default();
    format!("{SCHEME}{}", path.trim_start_matches('/'))
}

pub async fn schedule_daily_reminder(reminder: &DailyReminder) -> bool {
    #[cfg(debug_assertions)]
    if let Some(scheduler) = nsh_core::element::engine_context::<DebugReminderScheduler>() {
        (scheduler.schedule)(reminder);
        return true;
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        apple::schedule_daily(reminder).await
    }
    #[cfg(target_os = "android")]
    {
        android::schedule_daily(reminder)
    }
    #[cfg(target_os = "windows")]
    {
        windows::schedule_daily(reminder).await
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "windows"
    )))]
    {
        let _ = reminder;
        false
    }
}

pub fn cancel_daily_reminder(id: &str) {
    #[cfg(debug_assertions)]
    if let Some(scheduler) = nsh_core::element::engine_context::<DebugReminderScheduler>() {
        (scheduler.cancel)(id);
        return;
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    apple::cancel(id);
    #[cfg(target_os = "android")]
    android::cancel(id);
    #[cfg(target_os = "windows")]
    windows::cancel(id);
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "windows"
    )))]
    let _ = id;
}

pub fn listen_for_presses(open: impl Fn() + Copy + 'static) {
    spawn(async move {
        loop {
            let _ = next_notification_press().await;
            open();
        }
    });
    #[cfg(target_os = "macos")]
    {
        foreign::install();
        spawn(async move {
            while foreign::next_press().await {
                open();
            }
        });
    }
}
