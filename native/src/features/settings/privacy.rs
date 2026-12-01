//! Privacy (PARITY J6, N1; web `PrivacySection.svelte`): the analytics
//! consent toggle (held off for a minor account), the notifications line,
//! goal reminders (a later slice: [`goal_reminders`]), sign out.

use eq_core::i18n::keys;
use nsh_core::{element::AnyElement, prelude::*};

use super::{
    groups,
    kit::{Tone, action_row, control_row, group, group_note},
    section_frame,
};
use crate::{
    app::auth_store,
    features::downloads::rows::caption,
    shell::routes::SettingsSection,
    stores::{
        consent::ConsentStore,
        locale::{t, tr},
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        tokens,
    },
};

/// Goal reminders (web `GoalReminders.svelte`, between notifications and
/// sign out): a later slice builds it and adds it to [`section`]'s card.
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

/// Native push is not configured in this build: the web's "unavailable"
/// line, as the row's value.
fn notifications_row() -> AnyElement {
    control_row(
        t(keys::READER_NOTIFICATIONS),
        None,
        caption(t(keys::READER_NOTIFICATIONS_UNAVAILABLE)),
    )
}

/// Sign out, in its own group: a whole-row command in the danger ink on
/// phones (as a settings list ends), the push button on the desktops.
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
        // Desktops: the push button alone at the trailing edge (a card
        // around one button reads as an empty panel).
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
