use eq_core::i18n::{Key, keys};
use nsh_core::{element::AnyElement, notifications::NotificationPermission, prelude::*};

use super::{
    groups,
    kit::{Tone, action_row, control_row, group, group_note, value_row},
    section_frame,
};
use crate::{
    app::auth_store,
    features::downloads::rows::caption,
    services::push as push_service,
    shell::routes::SettingsSection,
    stores::{
        consent::ConsentStore,
        locale::{t, tr},
        push as push_store,
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        tokens,
    },
};

pub fn goal_reminders() -> AnyElement {
    crate::features::reminders::goal_reminders()
}

fn analytics_row() -> AnyElement {
    let consent = ConsentStore::get();
    let label = move || {
        let key = if consent.analytics() {
            keys::READER_ON
        } else {
            keys::READER_OFF
        };
        SharedString::from(tr(key))
    };
    let toggle = crate::ui::native::on_off(
        tr(keys::READER_ANALYTICS),
        label,
        move || consent.analytics(),
        move || consent.minor_gate(),
        move || {
            if !consent.minor_gate() {
                consent.set_analytics(!consent.analytics());
            }
        },
    );
    control_row(t(keys::READER_ANALYTICS), None, toggle)
}

fn notification_status_key(
    permission: Option<NotificationPermission>,
    subscribed: bool,
    has_error: bool,
) -> Key {
    let Some(permission) = permission else {
        return keys::READER_NOTIFICATIONS_CHECKING;
    };
    if permission == NotificationPermission::Denied {
        return keys::READER_NOTIFICATIONS_BLOCKED;
    }
    if has_error && !subscribed {
        return keys::READER_NOTIFICATIONS_ERROR;
    }
    if subscribed {
        return keys::READER_NOTIFICATIONS_ON;
    }
    if permission == NotificationPermission::Default {
        return keys::READER_NOTIFICATIONS_OFF_UPDATES;
    }
    keys::READER_NOTIFICATIONS_OFF
}

fn notification_action_key(
    permission: Option<NotificationPermission>,
    subscribed: bool,
    busy: bool,
) -> Key {
    if busy {
        return keys::SETTINGS_NOTIFICATIONS_BUSY;
    }
    if subscribed {
        return keys::SETTINGS_NOTIFICATIONS_DISABLE;
    }
    if permission == Some(NotificationPermission::Denied) {
        return keys::SETTINGS_NOTIFICATIONS_BLOCKED;
    }
    keys::SETTINGS_NOTIFICATIONS_ENABLE
}

fn notification_action_disabled(
    permission: Option<NotificationPermission>,
    subscribed: bool,
    busy: bool,
    can_subscribe: bool,
) -> bool {
    if busy {
        return true;
    }
    if subscribed {
        return false;
    }
    !can_subscribe
        || !matches!(
            permission,
            Some(NotificationPermission::Granted | NotificationPermission::Default)
        )
}

fn notifications_row() -> AnyElement {
    if !push_service::configured() {
        return value_row(
            t(keys::READER_NOTIFICATIONS),
            t(keys::READER_NOTIFICATIONS_UNAVAILABLE),
        );
    }
    let auth = auth_store();
    let permission = signal::<Option<NotificationPermission>>(None);
    effect(move || {
        let _ = lifecycle();
        let _ = push_store::subscribed();
        let _ = push_store::busy();
        spawn(async move {
            permission.set(Some(push_service::permission().await));
        });
    });
    let status = move || {
        SharedString::from(tr(notification_status_key(
            permission.get(),
            push_store::subscribed(),
            push_store::has_error(),
        )))
    };
    let action_label = move || {
        SharedString::from(tr(notification_action_key(
            permission.get(),
            push_store::subscribed(),
            push_store::busy(),
        )))
    };
    let disabled = move || {
        let can_subscribe = auth.user().is_some_and(|user| !user.is_minor);
        notification_action_disabled(
            permission.get(),
            push_store::subscribed(),
            push_store::busy(),
            can_subscribe,
        )
    };
    let toggle = button_with(
        action_label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        disabled,
        None,
        move || {
            let subscribed = push_store::subscribed();
            Owner::detached().run(|| {
                spawn(async move {
                    if subscribed {
                        push_store::disable(auth).await;
                    } else {
                        push_store::enable(auth).await;
                    }
                    let current = push_service::permission().await;
                    let _ = permission.try_set(Some(current));
                });
            });
        },
    );
    control_row(t(keys::READER_NOTIFICATIONS), Some(caption(status)), toggle)
}

fn sign_out_group() -> AnyElement {
    let auth = auth_store();
    let pending = signal(false);
    let failed = signal(false);
    let signed_in = move || auth.phase().user().is_some();
    let run = move || {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        failed.set(false);
        spawn(async move {
            let result = auth.sign_out(None).await;
            pending.set(false);
            failed.set(result.is_err());
        });
    };
    when(signed_in, move || {
        let command = if is_desktop() {
            view()
                .w_full()
                .flex_row()
                .justify_end()
                .child(button_with(
                    t(keys::SETTINGS_PRIVACY_SIGN_OUT),
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    move || pending.get(),
                    None,
                    run,
                ))
                .into_element()
        } else {
            group(
                None,
                vec![action_row(
                    t(keys::SETTINGS_PRIVACY_SIGN_OUT),
                    Tone::Danger,
                    move || pending.get(),
                    run,
                )],
                None,
            )
        };
        view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(command)
            .child(when(
                move || failed.get(),
                || {
                    group_note(t(keys::SETTINGS_PRIVACY_SIGN_OUT_ERROR))
                        .text_color(tokens::danger)
                        .into_element()
                },
            ))
            .into_element()
    })
    .into_element()
}

pub fn section() -> AnyElement {
    section_frame(
        SettingsSection::Privacy,
        keys::SETTINGS_PRIVACY_INTRO,
        groups(vec![
            group(
                None,
                vec![
                    analytics_row(),
                    notifications_row(),
                    super::goal_reminders(),
                ],
                Some(group_note(t(keys::SETTINGS_PRIVACY_SYNC_NOTE))),
            ),
            sign_out_group(),
        ]),
    )
}
