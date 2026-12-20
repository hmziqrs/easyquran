use std::sync::{
    Arc, Mutex, MutexGuard, Once,
    atomic::{AtomicBool, Ordering},
};

use futures_channel::{mpsc, oneshot};
use nsh_core::{JsonValue, notifications::NotificationPermission};
use nsh_extra::push::{ForegroundPresentation, PushEvent};

#[cfg(all(feature = "fcm", target_os = "android"))]
#[path = "android.rs"]
mod binding;
#[cfg(all(feature = "fcm", target_os = "ios", not(target_abi = "macabi")))]
#[path = "ios.rs"]
mod binding;
#[cfg(not(all(
    feature = "fcm",
    any(
        target_os = "android",
        all(target_os = "ios", not(target_abi = "macabi"))
    )
)))]
#[path = "none.rs"]
mod binding;

const TOKEN_MAX: usize = 4096;

const PENDING_MAX: usize = 16;

#[derive(Clone, PartialEq, Eq)]
pub enum Event {
    Refresh,
    Message,
    Press,
    PushPress,
}

static INSTALL: Once = Once::new();
static CONFIGURED: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    sink: None,
    pending: Vec::new(),
});
static DELETING: Mutex<Deleting> = Mutex::new(Deleting {
    running: 0,
    waiting: Vec::new(),
});

#[cfg(debug_assertions)]
pub struct DebugPush {
    pub token: fn() -> Option<String>,
    pub permission: fn() -> NotificationPermission,
    pub delivery: fn(),
    pub deleted: fn(bool),
}

#[cfg(debug_assertions)]
fn debug_push() -> Option<Arc<DebugPush>> {
    nsh_core::element::engine_context()
}

pub async fn permission() -> NotificationPermission {
    #[cfg(debug_assertions)]
    if let Some(debug) = debug_push() {
        return (debug.permission)();
    }
    nsh_core::prelude::notification_permission().await
}

pub async fn show_hint() {
    #[cfg(debug_assertions)]
    if let Some(debug) = debug_push() {
        (debug.delivery)();
        return;
    }
    let _ = crate::services::notifications::show_push_hint().await;
}

struct Queue {
    sink: Option<mpsc::UnboundedSender<Event>>,
    pending: Vec<Event>,
}

fn lock<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn configured() -> bool {
    #[cfg(debug_assertions)]
    if debug_push().is_some() {
        return true;
    }
    CONFIGURED.load(Ordering::Acquire)
}

pub fn install() {
    INSTALL.call_once(|| {
        nsh_extra::push::on_event(observe);
        nsh_extra::push::set_foreground_presentation_decider(Some(Arc::new(
            |notification, shown| present(&notification.payload, shown),
        )));
    });
}

pub fn configure() {
    static CONFIGURE: Once = Once::new();
    CONFIGURE.call_once(|| CONFIGURED.store(binding::configured(), Ordering::Release));
}

fn present(payload: &JsonValue, shown: ForegroundPresentation) -> ForegroundPresentation {
    if !from_service(payload) {
        return shown;
    }
    shown.banner(false).list(false).sound(false).badge(false)
}

fn from_service(payload: &JsonValue) -> bool {
    payload.get("aps").is_some() || payload.get("google.message_id").is_some()
}

fn observe(event: &PushEvent<'_>) {
    match event {
        PushEvent::Notification(notification)
            if configured() && from_service(&notification.payload) =>
        {
            emit(Event::Message);
        }
        PushEvent::Press(notification) if from_service(&notification.payload) => {
            emit(Event::PushPress)
        }
        PushEvent::Press(_) if cfg!(target_os = "ios") => emit(Event::Press),
        _ => {}
    }
}

pub fn emit(event: Event) {
    let mut queue = lock(&QUEUE);
    let sent = queue
        .sink
        .as_ref()
        .is_some_and(|sink| sink.unbounded_send(event.clone()).is_ok());
    if sent {
        return;
    }
    queue.sink = None;
    if queue.pending.len() < PENDING_MAX {
        queue.pending.push(event);
    }
}

pub fn events() -> mpsc::UnboundedReceiver<Event> {
    let (sink, events) = mpsc::unbounded();
    let mut queue = lock(&QUEUE);
    for event in queue.pending.drain(..) {
        let _ = sink.unbounded_send(event);
    }
    queue.sink = Some(sink);
    events
}

pub type Permit = Arc<AtomicBool>;

pub async fn request_token(permit: Permit) -> Option<String> {
    if !configured() {
        return None;
    }
    settled().await;
    if !permit.load(Ordering::Acquire) {
        return None;
    }
    #[cfg(debug_assertions)]
    if let Some(debug) = debug_push() {
        return (debug.token)().filter(|token| is_fcm_token(token));
    }
    let token = binding::request_token(permit).await?;
    is_fcm_token(&token).then_some(token)
}

pub fn is_fcm_token(token: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-');
    let apns = token.len() >= 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
    !token.is_empty() && token.len() <= TOKEN_MAX && token.bytes().all(allowed) && !apns
}

pub fn delete_token(known_token: bool) {
    #[cfg(debug_assertions)]
    if let Some(debug) = debug_push() {
        (debug.deleted)(known_token);
        return;
    }
    if !configured() {
        return;
    }
    lock(&DELETING).running += 1;
    binding::delete_token(DeleteGuard, known_token);
}

struct Deleting {
    running: usize,
    waiting: Vec<oneshot::Sender<()>>,
}

struct DeleteGuard;

impl Drop for DeleteGuard {
    fn drop(&mut self) {
        let mut deleting = lock(&DELETING);
        deleting.running -= 1;
        if deleting.running > 0 {
            return;
        }
        for waiter in deleting.waiting.drain(..) {
            let _ = waiter.send(());
        }
    }
}

async fn settled() {
    let wait = {
        let mut deleting = lock(&DELETING);
        if deleting.running == 0 {
            return;
        }
        let (done, wait) = oneshot::channel();
        deleting.waiting.push(done);
        wait
    };
    let _ = wait.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_apns_token_is_never_an_fcm_token() {
        assert!(is_fcm_token("dGhpcyBpcyBh_-Zm:APA91bHx"));
        assert!(!is_fcm_token(&"0123456789abcdef".repeat(4)));
        assert!(!is_fcm_token(&"0123456789ABCDEF".repeat(10)));
        assert!(!is_fcm_token(""));
        assert!(!is_fcm_token("line\nbreak"));
    }

    #[test]
    fn only_a_push_service_s_notification_is_a_push() {
        assert!(from_service(&serde_json::json!({ "aps": {} })));
        assert!(from_service(
            &serde_json::json!({ "google.message_id": "0:1" })
        ));
        assert!(!from_service(&serde_json::json!({})));
        assert!(!from_service(&JsonValue::Null));
    }
}
