//! Goal reminders (PARITY G7, M1 local part; web
//! `settings/_components/GoalReminders.svelte`, `lib/reminders/*`).
//!
//! The schedule lives on the server (`notification/v1/reminder/{get,set}`),
//! one per account: on/off, a minute of the day in the device's zone, and
//! optional quiet hours. Signed out the row says to sign in.
//!
//! Delivery: the web's reminder is a server push. The server sends it to the
//! account's most recently seen device with a push token, once a day, so an
//! install that registered a token shows none of its own
//! (`reminder_delivery`). Any other install tells the user itself: the system
//! shows it, the app closed or not, where `services::notifications` can hand
//! it over; elsewhere an in-app timer shows it while the app runs.

use eq_core::{
    api::{AuthPhase, types::ReminderSchedule},
    home::schedule::{
        DEFAULT_REMINDER_MINUTE, REMINDER_KIND, ReminderDelivery, clock_from_minutes,
        minutes_from_clock, next_reminder_fire, reminder_can_fire, reminder_delivery,
        reminder_problem,
    },
    i18n::keys,
};
use nsh_base::SelectItem;
use nsh_core::{
    element::AnyElement,
    notifications::{Notification, NotificationPermission},
    prelude::*,
};

use crate::{
    app::auth_store,
    features::downloads::rows::{caption, row_frame, row_label},
    services::notifications::{self as local, DailyReminder},
    shell::{nav, routes::Route},
    stores::{
        home::now_ms,
        locale::{t, t_args, tr},
        push,
    },
    ui::{
        button::choice_button,
        field::field,
        popups::{Action, action_menu},
        select::select_field,
        tokens,
    },
};

const NOTIFICATION_ID: &str = "goal-reminder";

/// The device's zone name (`deviceTimeZone`).
pub fn device_time_zone() -> String {
    let zone = locale_settings().time_zone.as_str().to_owned();
    if zone.is_empty() { "UTC".into() } else { zone }
}

#[derive(Clone, Default)]
struct Armed {
    schedule: Option<ReminderSchedule>,
    generation: u64,
    revision: u64,
    owner: Option<Owner>,
    account: Option<i32>,
}

fn generation() -> u64 {
    global::<Armed>().with_untracked(|a| a.generation)
}

async fn fire_at_next(reminder: DailyReminder, armed: u64) {
    loop {
        let now = now_ms();
        let Some(at) = next_reminder_fire(reminder.minute, &reminder.zone, now) else {
            return;
        };
        loop {
            let now = now_ms();
            if now >= at {
                break;
            }
            let delay = (at - now).min(60_000) as u64;
            timer(std::time::Duration::from_millis(delay)).await;
            if generation() != armed {
                return;
            }
        }
        if reminder_can_fire(&reminder.zone, reminder.quiet, at, now_ms()) {
            let note = Notification::new(reminder.id, &reminder.title, &reminder.body);
            let _ = show_notification(note).await;
        }
        if generation() != armed {
            return;
        }
    }
}

/// Who shows `schedule`'s reminder, as this install's push token stands.
fn delivery(schedule: &ReminderSchedule) -> ReminderDelivery {
    reminder_delivery(schedule, push::current_token().is_some())
}

fn daily(schedule: &ReminderSchedule, minute: u16) -> DailyReminder {
    let minute_of = |m: Option<i32>| m.and_then(|m| u16::try_from(m).ok());
    DailyReminder {
        id: NOTIFICATION_ID,
        title: tr(keys::SETTINGS_PRIVACY_REMINDERS).to_owned(),
        body: tr(keys::SETTINGS_PRIVACY_REMINDERS_INTRO).to_owned(),
        minute,
        zone: schedule.time_zone.clone(),
        quiet: minute_of(schedule.quiet_start_minute).zip(minute_of(schedule.quiet_end_minute)),
    }
}

fn arm(schedule: Option<ReminderSchedule>) {
    global::<Armed>().update(|a| a.revision += 1);
    schedule_delivery(schedule);
}

fn schedule_delivery(schedule: Option<ReminderSchedule>) {
    let slot = global::<Armed>();
    let wanted = schedule.as_ref().and_then(|s| match delivery(s) {
        ReminderDelivery::Local(minute) => Some(daily(s, minute)),
        ReminderDelivery::None | ReminderDelivery::Server => None,
    });
    let armed = generation() + 1;
    slot.update(|a| {
        a.schedule = schedule;
        a.generation = armed;
    });
    let Some(reminder) = wanted else {
        local::cancel_daily_reminder(NOTIFICATION_ID);
        return;
    };
    if let Some(owner) = slot.with_untracked(|a| a.owner) {
        owner.run(|| {
            spawn(async move {
                if generation() != armed {
                    return;
                }
                if !local::schedule_daily_reminder(&reminder).await && generation() == armed {
                    fire_at_next(reminder, armed).await;
                }
            })
        });
    }
}

/// This install's push token came or went (`stores::push`): the server now
/// shows the reminder here, or no longer does. With a token and no schedule
/// loaded yet, the one the system keeps from the last run goes.
pub fn push_token_changed() {
    let schedule = global::<Armed>().with_untracked(|a| a.schedule.clone());
    if schedule.is_some() || push::current_token().is_some() {
        schedule_delivery(schedule);
    }
}

/// Loads the account's schedule, hands it to the system or the in-app timer,
/// and opens the account page for a press (the web's `data.url`). Call once
/// from the root (the timer lives with the caller's owner).
pub fn start() {
    local::listen_for_presses(|| nav::open(Route::Account));
    let auth = auth_store();
    let owner = Owner::current();
    global::<Armed>().update(|a| a.owner = Some(owner));
    effect(move || {
        // Not known yet (boot): the system keeps the schedule of the last run.
        if auth.phase() == AuthPhase::Unknown {
            return;
        }
        let account = auth.user().map(|user| user.id);
        let client = auth.client();
        untracked(move || {
            let previous = global::<Armed>().with_untracked(|a| a.account);
            if previous.is_some() && account.is_some() && account != previous {
                arm(None);
            }
            global::<Armed>().update(|a| a.account = account);
            let Some(client) = client.filter(|_| account.is_some()) else {
                arm(None);
                return;
            };
            let loading = global::<Armed>().with_untracked(|a| a.revision);
            spawn(async move {
                if let Ok(found) = client.reminder_get(REMINDER_KIND).await {
                    register_app().await;
                    let current = global::<Armed>().with_untracked(|a| a.revision);
                    if current == loading && auth.user().map(|user| user.id) == account {
                        arm(found);
                    }
                }
            });
        });
    });
}

/// Windows shows scheduled toasts of a registered app id only, and NSH
/// registers it when the app first asks about notifications. This asks for
/// the state alone: nothing prompts.
async fn register_app() {
    if cfg!(target_os = "windows") {
        let _ = notification_permission().await;
    }
}

fn hours() -> Vec<String> {
    (0..24).map(|h| format!("{h:02}")).collect()
}

fn minutes(current: &str) -> Vec<String> {
    let mut steps: Vec<String> = (0..12).map(|i| format!("{:02}", i * 5)).collect();
    if !current.is_empty() && !steps.iter().any(|m| m == current) {
        steps.push(current.to_owned());
        steps.sort();
    }
    steps
}

/// One half of the time picker: a select at the pointer, the platform's
/// menu on phones (a drawn popover lands as a strip under the tab bar).
fn time_part(
    name: &'static str,
    steps: Vec<String>,
    value: Signal<Option<SharedString>>,
) -> AnyElement {
    if is_desktop() {
        let items = steps
            .into_iter()
            .map(|v| SelectItem::new(v.clone(), v))
            .collect();
        return view()
            .w(px(72.0))
            .child(select_field(name, items, value, "--"))
            .into_element();
    }
    action_menu(
        move || value.get().unwrap_or_else(|| SharedString::from("--")),
        move || {
            let current = value.get();
            steps
                .iter()
                .map(|step| {
                    let picked = SharedString::from(step.clone());
                    let on = current.as_ref() == Some(&picked);
                    Action::new(picked.clone(), move || value.set(Some(picked.clone()))).checked(on)
                })
                .collect()
        },
    )
}

/// An `HH:MM` picker (web `TimeSelect.svelte`): hour 00-23 and minute in
/// steps of 5 (an off-grid stored minute stays selectable). Writes `value`
/// on every change and calls `on_change` after.
pub(crate) fn time_select(
    value: Signal<String>,
    hour_name: &'static str,
    minute_name: &'static str,
    on_change: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let initial = value.get_untracked();
    let (h0, m0) = initial.split_once(':').unwrap_or(("", ""));
    let hour = signal((!h0.is_empty()).then(|| SharedString::from(h0.to_owned())));
    let minute = signal((!m0.is_empty()).then(|| SharedString::from(m0.to_owned())));
    let synced = stored(initial);
    effect(move || {
        let next = value.get();
        if synced.get() == next {
            return;
        }
        let (h, m) = next.split_once(':').unwrap_or(("", ""));
        hour.set((!h.is_empty()).then(|| SharedString::from(h.to_owned())));
        minute.set((!m.is_empty()).then(|| SharedString::from(m.to_owned())));
        synced.replace(next);
    });
    let off_grid = computed(move || {
        value.with(|value| {
            let (_, part) = value.split_once(':')?;
            let minute = part.parse::<u8>().ok()?;
            (minute < 60 && minute % 5 != 0).then(|| part.to_owned())
        })
    });
    effect(move || {
        let (Some(h), Some(m)) = (hour.get(), minute.get()) else {
            return;
        };
        let next = format!("{h}:{m}");
        untracked(move || {
            if value.get_untracked() != next {
                synced.replace(next.clone());
                value.set(next);
                on_change();
            }
        });
    });
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(time_part(hour_name, hours(), hour))
        .child(text(":").text_color(tokens::muted_text))
        .child(dynamic(move || {
            let extra = off_grid.get();
            Some(time_part(
                minute_name,
                minutes(extra.as_deref().unwrap_or("")),
                minute,
            ))
        }))
}

/// The settings row (`GoalReminders.svelte`).
pub fn goal_reminders() -> AnyElement {
    let auth = auth_store();
    let saved = signal::<Option<ReminderSchedule>>(None);
    let load_failed = signal(false);
    let busy = signal(false);
    let saving = stored(false);
    let queued = stored(None::<ReminderSchedule>);
    let save_revision = stored(0_u64);
    let problem = signal::<Option<eq_core::i18n::Key>>(None);
    let clock = signal(clock_from_minutes(DEFAULT_REMINDER_MINUTE));
    let quiet_on = signal(false);
    let quiet_from = signal("22:00".to_owned());
    let quiet_until = signal("07:00".to_owned());
    let requested = signal(false);
    let enabled = move || saved.with(|s| s.as_ref().is_some_and(|s| s.enabled));
    let zone = move || {
        saved
            .with(|s| s.as_ref().map(|s| s.time_zone.clone()))
            .unwrap_or_else(device_time_zone)
    };

    let apply = move |s: ReminderSchedule| {
        clock.set(clock_from_minutes(i64::from(s.reminder_minute)));
        let quiet = s.quiet_start_minute.is_some() && s.quiet_end_minute.is_some();
        quiet_on.set(quiet);
        if let Some(m) = s.quiet_start_minute {
            quiet_from.set(clock_from_minutes(i64::from(m)));
        }
        if let Some(m) = s.quiet_end_minute {
            quiet_until.set(clock_from_minutes(i64::from(m)));
        }
        saved.set(Some(s.clone()));
        arm(Some(s));
    };

    effect(move || {
        let account = auth.user().map(|user| user.id);
        let client = auth.client().filter(|_| account.is_some());
        untracked(move || {
            let Some(client) = client else {
                return;
            };
            if requested.get_untracked() {
                return;
            }
            requested.set(true);
            let reading = save_revision.get();
            spawn(async move {
                let result = client.reminder_get(REMINDER_KIND).await;
                if auth.user().map(|user| user.id) != account || save_revision.get() != reading {
                    return;
                }
                match result {
                    Ok(Some(s)) => apply(s),
                    Ok(None) => {}
                    Err(_) => load_failed.set(true),
                }
            });
        });
    });

    let persist = move |next_enabled: bool| {
        problem.set(None);
        let Some(reminder) = minutes_from_clock(&clock.get_untracked()) else {
            problem.set(Some(keys::SETTINGS_PRIVACY_REMINDERS_INVALID));
            return;
        };
        let quiet = quiet_on.get_untracked();
        let start = quiet
            .then(|| minutes_from_clock(&quiet_from.get_untracked()))
            .flatten();
        let end = quiet
            .then(|| minutes_from_clock(&quiet_until.get_untracked()))
            .flatten();
        if (quiet && (start.is_none() || end.is_none()))
            || reminder_problem(reminder, start, end).is_some()
        {
            problem.set(Some(keys::SETTINGS_PRIVACY_REMINDERS_INVALID));
            return;
        }
        let Some(account) = auth.user().map(|user| user.id) else {
            return;
        };
        let Some(client) = auth.client() else {
            return;
        };
        let to_i32 = |m: i64| i32::try_from(m).unwrap_or(0);
        let schedule = ReminderSchedule {
            kind: REMINDER_KIND.into(),
            enabled: next_enabled,
            time_zone: zone(),
            reminder_minute: to_i32(reminder),
            quiet_start_minute: start.map(to_i32),
            quiet_end_minute: end.map(to_i32),
            updated_at: None,
        };
        save_revision.with(|revision| *revision += 1);
        queued.replace(Some(schedule));
        if saving.replace(true) {
            return;
        }
        busy.set(true);
        spawn(async move {
            while let Some(schedule) = queued.replace(None) {
                let result = client.reminder_set(&schedule).await;
                if auth.user().map(|user| user.id) != Some(account) {
                    queued.replace(None);
                    break;
                }
                match result {
                    Ok(stored) => {
                        arm(Some(stored.clone()));
                        saved.set(Some(stored));
                        problem.set(None);
                    }
                    Err(_) => problem.set(Some(keys::SETTINGS_PRIVACY_REMINDERS_ERROR)),
                }
            }
            saving.replace(false);
            busy.set(false);
        });
    };

    // Turning on asks for the notification permission first (the web's
    // push subscription step).
    let toggle_enabled = move || {
        if busy.get_untracked() {
            return;
        }
        if untracked(enabled) {
            persist(false);
            return;
        }
        busy.set(true);
        spawn(async move {
            let permission = request_notification_permission().await;
            busy.set(false);
            if permission != NotificationPermission::Granted {
                problem.set(Some(keys::SETTINGS_PRIVACY_REMINDERS_NEEDS_PUSH));
                return;
            }
            push::permissions_changed();
            persist(true);
        });
    };

    let toggle_quiet = move || {
        if busy.get_untracked() {
            return;
        }
        quiet_on.set(!quiet_on.get_untracked());
        if !quiet_on.get_untracked() {
            persist(untracked(enabled));
        }
    };

    let on_off = move || {
        let key = if enabled() {
            keys::READER_ON
        } else {
            keys::READER_OFF
        };
        SharedString::from(tr(key))
    };
    let after_edit = move || persist(untracked(enabled));

    let signed_in = move || auth.user().is_some();
    row_frame()
        .child(
            view()
                .w_full()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_0p5()
                        .child(row_label(t(keys::SETTINGS_PRIVACY_REMINDERS)))
                        .child(caption(t(keys::SETTINGS_PRIVACY_REMINDERS_INTRO))),
                )
                .child(when(signed_in, move || {
                    crate::ui::native::on_off(
                        tr(keys::SETTINGS_PRIVACY_REMINDERS),
                        on_off,
                        enabled,
                        move || busy.get(),
                        toggle_enabled,
                    )
                })),
        )
        .child(
            when(signed_in, move || {
                view()
                    .w_full()
                    .flex_col()
                    .gap_3()
                    .child(when(
                        move || load_failed.get(),
                        || {
                            caption(t(keys::SETTINGS_PRIVACY_REMINDERS_LOAD_ERROR))
                                .text_color(tokens::danger)
                                .into_element()
                        },
                    ))
                    // One setting per line: the time, the quiet-hours
                    // toggle, then its two times side by side.
                    .child(
                        view()
                            .w_full()
                            .flex_col()
                            .items_start()
                            .gap_3()
                            .child(field(
                                t(keys::SETTINGS_PRIVACY_REMINDERS_TIME),
                                time_select(
                                    clock,
                                    tr(keys::READER_CARDS_SCHEDULE_HOUR),
                                    tr(keys::READER_CARDS_SCHEDULE_MINUTE),
                                    after_edit,
                                ),
                            ))
                            .child(choice_button(
                                t(keys::SETTINGS_PRIVACY_REMINDERS_QUIET),
                                tr(keys::SETTINGS_PRIVACY_REMINDERS_QUIET),
                                move || quiet_on.get(),
                                move || busy.get(),
                                toggle_quiet,
                            ))
                            .child(when(
                                move || quiet_on.get(),
                                move || {
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap_4()
                                        .child(field(
                                            t(keys::SETTINGS_PRIVACY_REMINDERS_QUIET_FROM),
                                            time_select(
                                                quiet_from,
                                                tr(keys::READER_CARDS_SCHEDULE_HOUR),
                                                tr(keys::READER_CARDS_SCHEDULE_MINUTE),
                                                after_edit,
                                            ),
                                        ))
                                        .child(field(
                                            t(keys::SETTINGS_PRIVACY_REMINDERS_QUIET_UNTIL),
                                            time_select(
                                                quiet_until,
                                                tr(keys::READER_CARDS_SCHEDULE_HOUR),
                                                tr(keys::READER_CARDS_SCHEDULE_MINUTE),
                                                after_edit,
                                            ),
                                        ))
                                        .into_element()
                                },
                            )),
                    )
                    .child(caption(t_args(
                        keys::SETTINGS_PRIVACY_REMINDERS_ZONE,
                        move || vec![("zone", zone().into())],
                    )))
                    .child(dynamic(move || {
                        problem
                            .get()
                            .map(|key| caption(t(key)).text_color(tokens::danger).into_element())
                    }))
                    .into_element()
            })
            .otherwise(|| caption(t(keys::SETTINGS_PRIVACY_REMINDERS_SIGNED_OUT)).into_element()),
        )
        .into_element()
}
