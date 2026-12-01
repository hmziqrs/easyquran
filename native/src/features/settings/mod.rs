//! Settings shell and sections (PARITY J1-J9, N1). Contract:
//! `pub fn page(section: SettingsSection) -> impl IntoElement`.
//!
//! Mirrors `web/src/routes/(application)/settings/+page.svelte` and
//! `SettingsShell.svelte`: the sections in the web's order (Storage,
//! Appearance, Reading, App, Privacy, Your data, Account), one shown at a
//! time. Desktop: the section list beside the pane. Phones: the web's pill
//! row above the section, each pill swapping the settings page for its
//! section's route in the same stack slot (`nav::replace_top`), the
//! sections set as an inset grouped list.
//!
//! Also public: [`update_toast`] (the update-available toast, PARITY K4,
//! for the shell to mount once), [`installed_version`] / [`latest_version`]
//! (the downloads screen's App rows) and [`goal_reminders`] (stub).

mod account;
mod app;
mod appearance;
mod data;
mod privacy;
mod reading;
mod storage;

use eq_core::i18n::{Key, keys};
use nsh_core::{element::AnyElement, prelude::*};

pub use app::{installed_version, latest_version, update_toast};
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
        text::{TextRole, page_heading, role},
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

/// A section's frame: its heading, its intro line, then its content. Phones
/// set it as a settings list's group: a small muted header over the rows,
/// the intro as the group's footer note.
pub(crate) fn section_frame(
    section: SettingsSection,
    intro: Key,
    content: impl IntoElement,
) -> AnyElement {
    if !is_desktop() {
        return view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(
                role(t(section_key(section)), TextRole::Caption)
                    .px_4()
                    .text_color(tokens::muted_text)
                    .role(nsh_core::element::AccessibilityRole::Header),
            )
            .child(content)
            .child(
                role(t(intro), TextRole::Caption)
                    .px_4()
                    .text_color(tokens::muted_text),
            )
            .into_element();
    }
    view()
        .w_full()
        .flex_col()
        .gap_4()
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(heading(t(section_key(section))))
                .child(
                    role(t(intro), TextRole::Body)
                        .text_size(px(14.5))
                        .text_color(tokens::foreground_secondary),
                ),
        )
        .child(content)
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

/// The phones' section pills. Each section is its own route, so a pill
/// swaps the open settings page for its section's (the pages under it
/// stay): back, undo and a restored stack all keep the section.
fn phone_pills(active: SettingsSection) -> AnyElement {
    scroll()
        .horizontal()
        .w_full()
        .child(
            view()
                .flex_row()
                .gap_1p5()
                .label(tr(keys::SETTINGS_SECTIONS_LABEL))
                .children(SettingsSection::ALL.into_iter().map(move |s| {
                    pill(t(section_key(s)), nav_test_id(s), s == active, move || {
                        if s != active {
                            nav::replace_top(Route::Settings(s));
                        }
                    })
                })),
        )
        .into_element()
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
            .child(page_body().max_w(px(780.0)).child(section_body(section)))
            .into_element();
    }
    // Phones: a grouped settings list on the grouped ground.
    scroll()
        .flex_1()
        .bg(tokens::background_subtle)
        .content_inset(page_insets(0.0))
        .child(
            page_body()
                .child(page_heading(t(keys::SETTINGS_TITLE)))
                .child(phone_pills(section))
                .child(section_body(section)),
        )
        .into_element()
}
