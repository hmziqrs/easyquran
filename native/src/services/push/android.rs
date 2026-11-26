//! Firebase Messaging SDK calls on Android. Runtime lookups allow the
//! app to start even when its package has no Firebase SDK or config.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use futures_channel::oneshot;
use nsh::jni::{
    JNIEnv,
    errors::Result as JniResult,
    objects::{JClass, JObject, JString, JValue},
};

use crate::services::android_jni::{load_class, with_env};

use super::{DeleteGuard, Event, Permit};

/// How long the service has to answer.
const WAIT: Duration = Duration::from_secs(60);
static REQUESTED: AtomicBool = AtomicBool::new(false);

pub(super) fn configured() -> bool {
    with_env(|env| {
        let app = load_class(env, "com.google.firebase.FirebaseApp")?;
        let app = env
            .call_static_method(
                &app,
                "getInstance",
                "()Lcom/google/firebase/FirebaseApp;",
                &[],
            )?
            .l()?;
        load_class(env, "com.google.firebase.messaging.FirebaseMessaging")?;
        Ok(!app.is_null())
    })
    .unwrap_or(false)
}

pub(super) async fn request_token(permit: Permit) -> Option<String> {
    let (answer, token) = oneshot::channel();
    worker(move || {
        if permit.load(Ordering::Acquire) {
            REQUESTED.store(true, Ordering::Release);
            let _ = answer.send(fetch().ok().flatten());
        }
    });
    token.await.ok().flatten()
}

pub(super) fn delete_token(guard: DeleteGuard, known_token: bool) {
    if !known_token && !REQUESTED.load(Ordering::Acquire) {
        return;
    }
    worker(move || {
        let _guard = guard;
        let _ = with_env(|env| {
            let messaging = messaging(env)?;
            let task = task(env, &messaging, "deleteToken")?;
            wait(env, &task).map(drop)
        });
    });
}

/// Runs `job` on a thread of its own: waiting for the service blocks it.
fn worker(job: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("push-fcm".into())
        .spawn(job);
    if let Err(error) = spawned {
        log::warn!("push: no thread to ask FCM on: {error}");
    }
}

/// `FirebaseMessaging.getInstance().getToken()`, awaited.
fn fetch() -> JniResult<Option<String>> {
    with_env(|env| {
        let messaging = messaging(env)?;
        let task = task(env, &messaging, "getToken")?;
        let token = wait(env, &task)?;
        if token.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(token))?.into()))
    })
}

fn messaging<'local>(env: &mut JNIEnv<'local>) -> JniResult<JObject<'local>> {
    let class = load_class(env, "com.google.firebase.messaging.FirebaseMessaging")?;
    env.call_static_method(
        &class,
        "getInstance",
        "()Lcom/google/firebase/messaging/FirebaseMessaging;",
        &[],
    )?
    .l()
}

fn task<'local>(
    env: &mut JNIEnv<'local>,
    messaging: &JObject<'_>,
    method: &str,
) -> JniResult<JObject<'local>> {
    env.call_method(
        messaging,
        method,
        "()Lcom/google/android/gms/tasks/Task;",
        &[],
    )?
    .l()
}

/// `Tasks.await(task, 60, SECONDS)`: the task's result, or the exception it
/// ended with. Off the UI thread.
fn wait<'local>(env: &mut JNIEnv<'local>, task: &JObject<'_>) -> JniResult<JObject<'local>> {
    let tasks = load_class(env, "com.google.android.gms.tasks.Tasks")?;
    let seconds = env
        .get_static_field(
            "java/util/concurrent/TimeUnit",
            "SECONDS",
            "Ljava/util/concurrent/TimeUnit;",
        )?
        .l()?;
    let limit = i64::try_from(WAIT.as_secs()).unwrap_or(i64::MAX);
    env.call_static_method(
        &tasks,
        "await",
        "(Lcom/google/android/gms/tasks/Task;JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;",
        &[
            JValue::Object(task),
            JValue::Long(limit),
            JValue::Object(&seconds),
        ],
    )?
    .l()
}

#[unsafe(no_mangle)]
extern "system" fn Java_fyi_easyquran_push_FcmService_nativeToken(
    _: JNIEnv<'_>,
    _: JClass<'_>,
    _: JString<'_>,
) {
    if super::configured() {
        super::emit(Event::Refresh);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_fyi_easyquran_push_FcmService_nativeMessage(_: JNIEnv<'_>, _: JClass<'_>) {
    if super::configured() {
        super::emit(Event::Message);
    }
}
