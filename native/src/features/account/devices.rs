//! Devices and sessions (PARITY I7; devices.md D4): each registered
//! device with rename and remote sign-out, then every session no listed
//! device owns, with revoke. Labels come only from fixed tables
//! (`eq_core::api::account`), never from the wire.

use std::time::Duration;

use eq_core::{
    api::{
        ApiError,
        account::{
            device_name_stamp, device_title, device_type_label, is_handheld,
            normalise_device_name_draft, session_device_label, unbound_sessions,
        },
        types::{DeviceView, SessionInfo},
    },
    i18n::keys,
    sync::clock::ms_from_iso,
};
use nsh_core::{
    element::{AnyElement, ImageSrc},
    prelude::*,
};
use nsh_query::{
    Query, QueryKey, QueryOptions, RefetchTrigger, RetryPolicy, query_client, use_query_with,
};

use super::{generic, go_sign_in, is_anonymous, section, sign_out};
use crate::{
    app::{auth_store, sync_store},
    features::{
        auth::form::{Msg, error_line},
        downloads::rows::{list_card, row_frame},
    },
    shell::{nav, routes::Route},
    stores::locale::{locale, t, t_args, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        field::{field, text_field},
        icons::{MORE, lucide},
        layout::{BadgeTone, badge},
        popups::{Action, action_icon_menu},
        text::muted,
        toast::notify,
        tokens,
    },
};

/// `device-phone`.
const PHONE_ICON: &str =
    lucide!(r#"<rect width="14" height="20" x="5" y="2" rx="2" ry="2"/><path d="M12 18h.01"/>"#);
/// `device-monitor`.
const MONITOR_ICON: &str = lucide!(
    r#"<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoadError {
    Anonymous,
    Failed,
}

fn account_key(account_id: i32) -> QueryKey {
    QueryKey::new(["account-devices", &account_id.to_string()])
}

/// The section's state, one owner (the section).
#[derive(Clone, Copy)]
struct Devices {
    account_id: i32,
    devices: Query<Vec<DeviceView>, LoadError>,
    sessions: Query<Vec<SessionInfo>, LoadError>,
    device_pending: Signal<Option<String>>,
    rename_id: Signal<Option<String>>,
    rename_draft: Signal<String>,
    rename_error: Signal<Option<Msg>>,
    rename_pending: Signal<bool>,
    terminate_pending: Signal<Option<i64>>,
    terminate_error: Signal<bool>,
    logout: Signal<bool>,
}

impl Devices {
    fn new(account_id: i32, logout: Signal<bool>) -> Self {
        let key = account_key(account_id);
        let options = QueryOptions::new()
            .gc_time(Duration::ZERO)
            .refetch_on_mount(RefetchTrigger::Always)
            .refetch_on_foreground(RefetchTrigger::Never)
            .refetch_on_reconnect(RefetchTrigger::Never)
            .retry(RetryPolicy::no_retries());
        let auth = auth_store();
        let client = move || {
            if !auth.user().is_some_and(|user| user.id == account_id) {
                return Err(LoadError::Failed);
            }
            auth.client().ok_or(LoadError::Failed)
        };
        let owner = Owner::current();
        let load_error = move |error: ApiError| {
            if !is_anonymous(&error) {
                return LoadError::Failed;
            }
            if owner.is_live() && nav::current() == Route::Account {
                go_sign_in();
            }
            LoadError::Anonymous
        };
        Self {
            account_id,
            devices: use_query_with(
                key.join("registered"),
                options.clone(),
                move |_| async move { client()?.devices().await.map_err(load_error) },
            ),
            sessions: use_query_with(key.join("sessions"), options, move |_| async move {
                client()?.sessions_list().await.map_err(load_error)
            }),
            device_pending: signal(None),
            rename_id: signal(None),
            rename_draft: signal(String::new()),
            rename_error: signal(None),
            rename_pending: signal(false),
            terminate_pending: signal(None),
            terminate_error: signal(false),
            logout,
        }
    }

    fn refresh_all(self) {
        query_client().invalidate(account_key(self.account_id));
    }

    fn terminate(self, id: i64, is_current: bool) {
        if self.terminate_pending.get_untracked().is_some() {
            return;
        }
        let Some(client) = auth_store().client() else {
            return;
        };
        self.terminate_pending.set(Some(id));
        self.terminate_error.set(false);
        spawn(async move {
            let result = client.sessions_terminate(id).await;
            let _ = self.terminate_pending.try_set(None);
            match result {
                Ok(()) if is_current => sign_out(self.logout),
                Ok(()) => self.refresh_all(),
                Err(err) if is_anonymous(&err) => go_sign_in(),
                Err(_) => {
                    let _ = self.terminate_error.try_set(true);
                }
            }
        });
    }

    /// Remote sign-out (devices.md D4): acts at once, with a toast and no
    /// dialog.
    fn sign_out_device(self, device: DeviceView) {
        if self.device_pending.get_untracked().is_some() {
            return;
        }
        let auth = auth_store();
        let (Some(user), Some(client)) = (auth.user(), auth.client()) else {
            return;
        };
        self.device_pending.set(Some(device.id.clone()));
        spawn(async move {
            let result = client.device_delete(user.id, &device.id).await;
            let _ = self.device_pending.try_set(None);
            match result {
                Ok(_) => {
                    let name = title_of(&device);
                    notify(crate::features::bookmarks::fmt(
                        keys::ACCOUNT_DEVICE_SIGNED_OUT,
                        &[("name", name.into())],
                    ));
                    self.refresh_all();
                }
                Err(err) if is_anonymous(&err) => go_sign_in(),
                Err(_) => notify(tr(keys::ACCOUNT_GENERIC_ERROR)),
            }
        });
    }

    fn start_rename(self, device: &DeviceView) {
        self.rename_id.set(Some(device.id.clone()));
        self.rename_draft
            .set(device.display_name.clone().unwrap_or_default());
        self.rename_error.set(None);
    }

    fn cancel_rename(self) {
        self.rename_id.set(None);
        self.rename_error.set(None);
    }

    fn save_rename(self, device_id: String) {
        if self.rename_pending.get_untracked() {
            return;
        }
        let auth = auth_store();
        let (Some(user), Some(client)) = (auth.user(), auth.client()) else {
            return;
        };
        let Some(name) = normalise_device_name_draft(&self.rename_draft.get_untracked()) else {
            self.rename_error
                .set(Some(Msg::Key(keys::ACCOUNT_DEVICE_NAME_INVALID)));
            return;
        };
        self.rename_pending.set(true);
        self.rename_error.set(None);
        // The stamp comes from this account's sync clock, so a newer name
        // always wins (contracts/sync.md).
        sync_store().run(device_name_stamp, move |stamp| {
            let Ok(Some(stamp)) = stamp else {
                let _ = self.rename_pending.try_set(false);
                let _ = self.rename_error.try_set(Some(generic()));
                return;
            };
            spawn(async move {
                let result = client
                    .device_rename(user.id, &device_id, &name, &stamp)
                    .await;
                let _ = self.rename_pending.try_set(false);
                match result {
                    Ok(_) => {
                        let _ = self.rename_id.try_set(None);
                        query_client().invalidate(account_key(self.account_id).join("registered"));
                    }
                    Err(err) if is_anonymous(&err) => go_sign_in(),
                    Err(_) => {
                        let _ = self.rename_error.try_set(Some(generic()));
                    }
                }
            });
        });
    }
}

fn title_of(device: &DeviceView) -> String {
    device_title(device).unwrap_or_else(|| tr(keys::ACCOUNT_DEVICE_UNKNOWN).to_owned())
}

/// `sessionLastSeenLabel`: "Oct 12, 07:47" in this device's time zone;
/// `None` for a missing or unreadable stamp. A stamp with no zone is read
/// as UTC.
fn last_seen_label(iso: Option<&str>) -> Option<String> {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const AR: [&str; 12] = [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ];
    let iso = iso.filter(|s| !s.is_empty())?;
    let ms = ms_from_iso(iso).or_else(|| ms_from_iso(&format!("{iso}Z")))?;
    let at = chrono::DateTime::from_timestamp_millis(ms)?.with_timezone(&chrono::Local);
    use chrono::{Datelike, Timelike};
    let month = usize::try_from(at.month0()).unwrap_or(0).min(11);
    let (day, hour, minute) = (at.day(), at.hour(), at.minute());
    Some(match locale() {
        eq_core::i18n::Locale::Ar => format!("{day} {}، {hour:02}:{minute:02}", AR[month]),
        eq_core::i18n::Locale::En => format!("{} {day}, {hour:02}:{minute:02}", EN[month]),
    })
}

fn last_seen_line(iso: Option<&str>) -> Option<AnyElement> {
    let label = last_seen_label(iso)?;
    Some(
        text(t_args(keys::ACCOUNT_SESSION_LAST_SEEN, move || {
            vec![("date", label.clone().into())]
        }))
        .text_xs()
        .text_color(tokens::muted_text)
        .into_element(),
    )
}

fn row_title(label: String, current: Option<eq_core::i18n::Key>) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            text(SharedString::from(label))
                .text_sm()
                .font_weight(FontWeight::MEDIUM),
        )
        .child(current.map(|key| badge(t(key), BadgeTone::Primary)))
}

/// One row of the devices list: icon or text leading, actions trailing.
fn list_row() -> nsh_core::element::View {
    row_frame().flex_row().items_center().gap_3()
}

fn rename_form(s: Devices, device_id: String) -> AnyElement {
    let save = move || s.save_rename(device_id.clone());
    let save_press = save.clone();
    row_frame()
        .gap_3()
        .child(field(
            t(keys::ACCOUNT_DEVICE_RENAME_LABEL),
            text_field(s.rename_draft, "")
                .max_length(40_u32)
                .auto_correct(false)
                .disabled(move || s.rename_pending.get())
                .on_submit(move |_: &str| save()),
        ))
        .child(error_line(s.rename_error))
        .child(
            view()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(button_with(
                    t(keys::ACCOUNT_DEVICE_RENAME_CANCEL),
                    ButtonVariant::Ghost,
                    ButtonSize::Small,
                    false,
                    None,
                    move || s.cancel_rename(),
                ))
                .child(button_with(
                    t(keys::ACCOUNT_DEVICE_RENAME_SAVE),
                    ButtonVariant::Primary,
                    ButtonSize::Small,
                    move || s.rename_pending.get(),
                    None,
                    save_press,
                )),
        )
        .into_element()
}

fn device_action_label(s: Devices, id: String, current: bool) -> impl Fn() -> SharedString {
    move || {
        if s.device_pending.with(|p| p.as_deref() == Some(id.as_str())) {
            return t(keys::ACCOUNT_SIGNING_OUT)();
        }
        if current {
            return t(keys::ACCOUNT_SIGN_OUT)();
        }
        t(keys::ACCOUNT_DEVICE_SIGN_OUT)()
    }
}

fn device_row(s: Devices, device: DeviceView) -> AnyElement {
    let renaming = device.id.clone();
    let is_renaming = move || {
        s.rename_id
            .with(|r| r.as_deref() == Some(renaming.as_str()))
    };
    let id = device.id.clone();
    when(is_renaming, move || rename_form(s, id.clone()))
        .otherwise(move || device_summary(s, device.clone()))
        .into_element()
}

fn device_summary(s: Devices, device: DeviceView) -> AnyElement {
    let icon = if is_handheld(&device) {
        PHONE_ICON
    } else {
        MONITOR_ICON
    };
    let current = device.is_current;
    let type_label = device
        .display_name
        .as_ref()
        .map(|_| device_type_label(&device).unwrap_or_else(|| tr(keys::ACCOUNT_DEVICE_UNKNOWN)));
    let pending_id = device.id.clone();
    let pending = move || {
        s.device_pending
            .with(|p| p.as_deref() == Some(pending_id.as_str()))
    };
    list_row()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex_row()
                .items_start()
                .gap_3()
                .child(
                    svg(ImageSrc::svg_markup(icon))
                        .size(px(18.0))
                        .flex_none()
                        .text_color(tokens::muted_text),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap_0p5()
                        .child(row_title(
                            title_of(&device),
                            current.then_some(keys::ACCOUNT_DEVICE_THIS),
                        ))
                        .child(type_label.map(|label| {
                            text(SharedString::from(label))
                                .text_xs()
                                .text_color(tokens::foreground_secondary)
                        }))
                        .child(last_seen_line(Some(device.last_seen_at.as_str()))),
                ),
        )
        .child(device_actions(s, device.clone(), current, pending))
        .into_element()
}

/// Renames on phones: the system's alert with the name in its field.
fn rename_in_alert(s: Devices, device: DeviceView) {
    spawn(async move {
        let answer = nsh_base::alert_dialog()
            .title(tr(keys::ACCOUNT_DEVICE_RENAME_LABEL))
            .input(
                nsh_base::AlertDialogInput::new()
                    .default_value(device.display_name.clone().unwrap_or_default())
                    .select_text_on_focus(true)
                    .required(true),
            )
            .cancel("cancel", tr(keys::ACCOUNT_DEVICE_RENAME_CANCEL))
            .action("save", tr(keys::ACCOUNT_DEVICE_RENAME_SAVE))
            .show()
            .await;
        let Ok(result) = answer else { return };
        if result.action.as_deref() != Some("save") {
            return;
        }
        s.rename_draft
            .set(result.value.map(|v| v.to_string()).unwrap_or_default());
        s.rename_error.set(None);
        s.save_rename(device.id);
    });
}

/// A device's commands. Desktops: Rename and Sign out as quiet push
/// buttons; phones: one "more" button opening the system's menu (Sign
/// out in the danger ink), so a narrow row never wraps its buttons.
fn device_actions(
    s: Devices,
    device: DeviceView,
    current: bool,
    pending: impl Fn() -> bool + 'static,
) -> AnyElement {
    let for_rename = device.clone();
    let for_sign_out = device.clone();
    let sign_out_now = move |d: DeviceView| {
        if current {
            sign_out(s.logout);
            return;
        }
        s.sign_out_device(d);
    };
    if !is_desktop() {
        return action_icon_menu(MORE, tr(keys::NATIVE_MENU_MORE), move || {
            let (rename, out) = (for_rename.clone(), for_sign_out.clone());
            let label = if current {
                tr(keys::ACCOUNT_SIGN_OUT)
            } else {
                tr(keys::ACCOUNT_DEVICE_SIGN_OUT)
            };
            vec![
                Action::new(tr(keys::ACCOUNT_DEVICE_RENAME), move || {
                    rename_in_alert(s, rename.clone());
                }),
                Action::new(label, move || sign_out_now(out.clone())).destructive(),
            ]
        });
    }
    view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .child(button_with(
            t(keys::ACCOUNT_DEVICE_RENAME),
            ButtonVariant::Ghost,
            ButtonSize::Small,
            false,
            None,
            move || s.start_rename(&for_rename),
        ))
        .child(button_with(
            device_action_label(s, device.id.clone(), current),
            ButtonVariant::Ghost,
            ButtonSize::Small,
            pending,
            None,
            move || sign_out_now(for_sign_out.clone()),
        ))
        .into_element()
}

fn session_action_label(s: Devices, id: i64, current: bool) -> impl Fn() -> SharedString {
    move || {
        if s.terminate_pending.get() == Some(id) {
            return t(keys::ACCOUNT_SESSION_ENDING)();
        }
        if current {
            return t(keys::ACCOUNT_SIGN_OUT)();
        }
        t(keys::ACCOUNT_SESSION_REVOKE)()
    }
}

fn session_row(s: Devices, session: SessionInfo) -> AnyElement {
    let label = session_device_label(session.device.as_deref())
        .unwrap_or_else(|| tr(keys::ACCOUNT_DEVICE_UNKNOWN).to_owned());
    let (id, current) = (session.id, session.is_current);
    list_row()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap_0p5()
                .child(row_title(
                    label,
                    current.then_some(keys::ACCOUNT_SESSION_THIS),
                ))
                .child(last_seen_line(session.last_seen.as_deref())),
        )
        .child(button_with(
            session_action_label(s, id, current),
            ButtonVariant::Ghost,
            ButtonSize::Small,
            move || s.terminate_pending.get() == Some(id),
            None,
            move || s.terminate(id, current),
        ))
        .into_element()
}

fn retry_line<T: 'static>(
    query: Query<T, LoadError>,
    on_retry: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    when(
        move || !query.is_fetching() && query.error() == Some(LoadError::Failed),
        move || {
            view()
                .flex_col()
                .gap_2()
                .child(error_line(signal(Some(generic()))))
                .child(view().flex_row().child(button_with(
                    t(keys::ACCOUNT_RETRY),
                    ButtonVariant::Ghost,
                    ButtonSize::Small,
                    false,
                    None,
                    on_retry,
                )))
                .into_element()
        },
    )
}

fn rows(s: Devices) -> AnyElement {
    dynamic(move || {
        let devices = s.devices.data().unwrap_or_default();
        let sessions = s
            .sessions
            .with(|list| list.map_or_else(Vec::new, |list| unbound_sessions(list, &devices)));
        if devices.is_empty() && sessions.is_empty() {
            if s.devices.is_pending()
                || s.sessions.is_pending()
                || s.devices.is_fetching()
                || s.sessions.is_fetching()
            {
                return muted(t(keys::ACCOUNT_DEVICES_LOADING)).into_element();
            }
            if s.devices.is_error() || s.sessions.is_error() {
                return view().into_element();
            }
            return muted(t(keys::ACCOUNT_SESSIONS_EMPTY)).into_element();
        }
        let rows: Vec<AnyElement> = devices
            .into_iter()
            .map(|d| device_row(s, d))
            .chain(sessions.into_iter().map(|x| session_row(s, x)))
            .collect();
        view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(list_card(rows))
            // Phones rename in the system's alert: its refusal shows here.
            .child(when(
                move || !is_desktop() && s.rename_error.with(Option::is_some),
                move || error_line(s.rename_error).into_element(),
            ))
            .child(when(
                move || s.terminate_error.get(),
                || error_line(signal(Some(generic()))).into_element(),
            ))
            .into_element()
    })
    .into_element()
}

pub(super) fn devices_section(account_id: i32, logout: Signal<bool>) -> AnyElement {
    let s = Devices::new(account_id, logout);
    section(
        keys::ACCOUNT_DEVICES_HEADING,
        Some(keys::ACCOUNT_DEVICES_DESCRIPTION),
    )
    .child(retry_line(s.devices, move || s.refresh_all()))
    .child(retry_line(s.sessions, move || s.sessions.refetch()))
    .child(rows(s))
    .into_element()
}
