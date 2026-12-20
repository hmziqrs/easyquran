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

pub(crate) fn groups(items: Vec<AnyElement>) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .gap_6()
        .children(items)
        .into_element()
}

pub(crate) fn pill(
    label: impl IntoReactive<SharedString>,
    name: &'static str,
    selected: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    choice_button(label, name, selected, false, on_press).into_element()
}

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
    if is_desktop() {
        return scroll()
            .flex_1()
            .content_inset(page_insets(0.0))
            .child(page_body().max_w(px(720.0)).child(section_body(section)))
            .into_element();
    }
    crate::shell::page::set_page_title(move || t(section_key(section))());
    scroll()
        .flex_1()
        .bg(kit::grouped_ground)
        .content_inset(page_insets(0.0))
        .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
        .on_press(dismiss_keyboard)
        .child(page_body().child(section_body(section)))
        .into_element()
}
