//! Account (PARITY J8; web `AccountSection.svelte`): signed in, who, and
//! "Open account"; signed out, the sync note and "Sign in".

use eq_core::i18n::keys;
use nsh_core::{
    element::{AnyElement, View},
    prelude::*,
};

use super::{
    kit::{group, group_note, pressable_row},
    section_frame,
};
use crate::{
    app::auth_store,
    features::downloads::rows::{caption, row_frame, row_label},
    shell::routes::SettingsSection,
    shell::{nav, routes::Route},
    stores::locale::t,
    ui::button::{ButtonSize, ButtonVariant, button_with},
};

/// The signed-in account's name and email lines.
fn who() -> View {
    let auth = auth_store();
    let name = move || auth.user().map(|u| u.name).filter(|n| !n.is_empty());
    let email = move || auth.user().map(|u| u.email).filter(|e| !e.is_empty());
    view()
        .flex_1()
        .min_w_0()
        .flex_col()
        .gap_0p5()
        .child(row_label(move || match name() {
            Some(n) => SharedString::from(n),
            None => t(keys::SETTINGS_ACCOUNT_SIGNED_IN_HEADING)(),
        }))
        .child(when(
            move || email().is_some(),
            move || {
                caption(move || SharedString::from(email().unwrap_or_default()))
                    .number_of_lines(1)
                    .into_element()
            },
        ))
}

fn signed_in() -> AnyElement {
    if !is_desktop() {
        // Phones: the account row opens the account page, as iOS
        // Settings' Apple Account row does.
        return pressable_row(
            t(keys::SETTINGS_ACCOUNT_OPEN),
            || false,
            || nav::push(Route::Account),
            row_frame()
                .flex_row()
                .items_center()
                .gap_3()
                .child(who())
                .child(crate::ui::nav::chevron()),
        );
    }
    row_frame()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(who())
        .child(button_with(
            t(keys::SETTINGS_ACCOUNT_OPEN),
            ButtonVariant::Outline,
            ButtonSize::Small,
            false,
            None,
            || nav::push(Route::Account),
        ))
        .into_element()
}

fn signed_out() -> AnyElement {
    if !is_desktop() {
        // Phones: one row, "Sign in" in the accent with what it brings
        // under it; the whole row takes the tap.
        return pressable_row(
            t(keys::SETTINGS_ACCOUNT_SIGN_IN),
            || false,
            || nav::push(Route::Login),
            row_frame()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            row_label(t(keys::SETTINGS_ACCOUNT_SIGN_IN))
                                .text_color(move || nsh_base::theme().primary),
                        )
                        .child(caption(t(keys::SETTINGS_ACCOUNT_SIGNED_OUT_NOTE))),
                )
                .child(crate::ui::nav::chevron()),
        );
    }
    row_frame()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            caption(t(keys::SETTINGS_ACCOUNT_SIGNED_OUT_NOTE))
                .flex_1()
                .min_w_0(),
        )
        .child(button_with(
            t(keys::SETTINGS_ACCOUNT_SIGN_IN),
            ButtonVariant::Primary,
            ButtonSize::Small,
            false,
            None,
            || nav::push(Route::Login),
        ))
        .into_element()
}

pub fn section() -> AnyElement {
    let auth = auth_store();
    let is_signed_in = computed(move || auth.phase().user().is_some());
    section_frame(
        SettingsSection::Account,
        keys::SETTINGS_ACCOUNT_INTRO,
        dynamic(move || {
            let row = if is_signed_in.get() {
                signed_in()
            } else {
                signed_out()
            };
            group(
                None,
                vec![row],
                Some(group_note(t(keys::SETTINGS_ACCOUNT_DEVICE_NOTE))),
            )
        }),
    )
}
