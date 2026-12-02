//! Settings shell and sections (PARITY J1-J9, N1). Contract:
//! `pub fn page(section: SettingsSection) -> impl IntoElement`.
//!
//! Mirrors `web/src/routes/(application)/settings/+page.svelte` and
//! `SettingsShell.svelte`: the sections in the web's order (Storage,
//! Appearance, Reading, App, Privacy, Your data, Account), one shown at a
//! time. Desktop: the sections nested under Settings in the sidebar.
//! Phones: a root list of the sections ([`home`]), each pushing its page,
//! set as an inset grouped list.
//!
//! Also public: [`update_toast`] (the update-available toast, PARITY K4,
//! for the shell to mount once), [`installed_version`] / [`latest_version`]
//! (the downloads screen's App rows) and [`goal_reminders`] (stub).

mod account;
mod app;
mod appearance;
mod data;
pub(crate) mod kit;
mod privacy;
mod reading;
mod storage;

use eq_core::i18n::{Key, keys};
use nsh_core::{element::AnyElement, prelude::*};

pub use app::{installed_version, latest_known, latest_version, update_toast};
pub(crate) use data::export as export_data;
pub use privacy::goal_reminders;

use crate::{
    features::downloads::rows::heading,
    shell::{
        nav,
        routes::{Route, SettingsSection},
    },
    stores::locale::{t, tr},
    ui::{
        button::choice_button,
        layout::{page_body, page_insets},
        text::{TextRole, role},
        tokens,
    },
};

fn section_key(section: SettingsSection) -> Key {
    match section {
        SettingsSection::Storage => keys::SETTINGS_SECTION_STORAGE,
        SettingsSection::Appearance => keys::SETTINGS_SECTION_APPEARANCE,
        SettingsSection::Reading => keys::SETTINGS_SECTION_READING,
        SettingsSection::App => keys::SETTINGS_SECTION_APP,
        SettingsSection::Privacy => keys::SETTINGS_SECTION_PRIVACY,
        SettingsSection::Data => keys::SETTINGS_SECTION_DATA,
        SettingsSection::Account => keys::SETTINGS_SECTION_ACCOUNT,
    }
}

/// A section's label (the desktop sidebar lists the sections under
/// Settings).
pub fn section_label(section: SettingsSection) -> &'static str {
    tr(section_key(section))
}

fn nav_test_id(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Storage => "settings-nav-storage",
        SettingsSection::Appearance => "settings-nav-appearance",
        SettingsSection::Reading => "settings-nav-reading",
        SettingsSection::App => "settings-nav-app",
        SettingsSection::Privacy => "settings-nav-privacy",
        SettingsSection::Data => "settings-nav-data",
        SettingsSection::Account => "settings-nav-account",
    }
}

fn section_body(section: SettingsSection) -> AnyElement {
    match section {
        SettingsSection::Storage => storage::section(),
        SettingsSection::Appearance => appearance::section(),
        SettingsSection::Reading => reading::section(),
        SettingsSection::App => app::section(),
        SettingsSection::Privacy => privacy::section(),
        SettingsSection::Data => data::section(),
        SettingsSection::Account => account::section(),
    }
}

/// A section's frame: its heading, its intro line, then its content.
/// Phones: the navigation bar already titles the page with the section's
/// name, so the frame opens on the intro as a quiet paragraph, inset to
/// line up with the row labels, then the section's groups.
pub(crate) fn section_frame(
    section: SettingsSection,
    intro: Key,
    content: impl IntoElement,
) -> AnyElement {
    if !is_desktop() {
        return view()
            .w_full()
            .flex_col()
            .gap_4()
            .child(kit::group_note(t(intro)))
            .child(content)
            .into_element();
    }
    view()
        .w_full()
        .flex_col()
        .gap_5()
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(heading(t(section_key(section))))
                .child(role(t(intro), TextRole::Body).text_color(tokens::foreground_secondary)),
        )
        .child(content)
        .into_element()
}

/// A section's groups, one under another at the page's group rhythm.
pub(crate) fn groups(items: Vec<AnyElement>) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .gap_6()
        .children(items)
        .into_element()
}

/// One pill of a choice row (the web's toggle pill).
pub(crate) fn pill(
    label: impl IntoReactive<SharedString>,
    name: &'static str,
    selected: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    choice_button(label, name, selected, false, on_press).into_element()
}

/// Phones: the settings' root, one grouped list of the sections; each row
/// pushes its section's page, as iOS Settings does.
pub fn home() -> impl IntoElement {
    let row = |section: SettingsSection| {
        view()
            .w_full()
            .test_id(nav_test_id(section))
            .child(kit::disclosure_row(
                t(section_key(section)),
                None,
                move || nav::push(Route::Settings(section)),
            ))
            .into_element()
    };
    scroll()
        .flex_1()
        .bg(kit::grouped_ground)
        .content_inset(page_insets(0.0))
        .child(
            page_body().child(crate::features::downloads::rows::list_card(
                SettingsSection::ALL.into_iter().map(row).collect(),
            )),
        )
}

pub fn page(section: SettingsSection) -> impl IntoElement {
    crate::features::downloads::dev_capture();
    // Desktops: the sections are nested under Settings in the window's
    // sidebar (one navigation column, as System Settings has), so the page
    // is the section alone.
    if is_desktop() {
        return scroll()
            .flex_1()
            .content_inset(page_insets(0.0))
            .child(page_body().max_w(px(720.0)).child(section_body(section)))
            .into_element();
    }
    // Phones: the section's page, pushed from the settings' list (titled
    // by the section in the navigation bar); a grouped list on the grouped
    // ground.
    crate::shell::page::set_page_title(move || t(section_key(section))().into());
    // Goal reminders take typed times: a drag or a tap on the ground puts
    // the keyboard away (rows take their own presses first).
    scroll()
        .flex_1()
        .bg(kit::grouped_ground)
        .content_inset(page_insets(0.0))
        .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
        .on_press(|| dismiss_keyboard())
        .child(page_body().child(section_body(section)))
        .into_element()
}
