//! The goal reminder on Android: an inexact daily alarm (`AlarmManager`)
//! whose receiver shows it, the app's process running or not. The receiver is
//! the app's own class (`native/android/reminders`, packaged and declared by
//! `nsh.json` `android`), called over JNI; it keeps the schedule and sets its
//! alarm again after a restart, an update and a clock or zone change.
//!
//! A press opens [`press_link`](super::press_link), the app's own link.

use jni::objects::JValue;

use crate::services::android_jni::{context, load_class, with_env};

use super::{DailyReminder, press_link};

const RECEIVER: &str = "fyi.easyquran.reminders.ReminderReceiver";

fn minutes(quiet: Option<(u16, u16)>) -> (i32, i32) {
    quiet.map_or((-1, -1), |(start, end)| (start.into(), end.into()))
}

pub(super) fn schedule_daily(reminder: &DailyReminder) -> bool {
    let (quiet_start, quiet_end) = minutes(reminder.quiet);
    let scheduled = with_env(|env| {
        let class = load_class(env, RECEIVER)?;
        let context = context();
        let id = env.new_string(reminder.id)?;
        let title = env.new_string(&reminder.title)?;
        let body = env.new_string(&reminder.body)?;
        let link = env.new_string(press_link())?;
        let zone = env.new_string(&reminder.zone)?;
        env.call_static_method(
            class,
            "schedule",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;\
             Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;II)Z",
            &[
                JValue::Object(&context),
                JValue::Object(&id),
                JValue::Object(&title),
                JValue::Object(&body),
                JValue::Object(&link),
                JValue::Int(reminder.minute.min(1439).into()),
                JValue::Object(&zone),
                JValue::Int(quiet_start),
                JValue::Int(quiet_end),
            ],
        )?
        .z()
    });
    scheduled.unwrap_or_else(|error| {
        log::info!("notifications: no reminder receiver: {error}");
        false
    })
}

pub(super) fn cancel(id: &str) {
    let cancelled = with_env(|env| {
        let class = load_class(env, RECEIVER)?;
        let context = context();
        let id = env.new_string(id)?;
        env.call_static_method(
            class,
            "cancel",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(&context), JValue::Object(&id)],
        )?
        .v()
    });
    if let Err(error) = cancelled {
        log::info!("notifications: no reminder receiver: {error}");
    }
}
