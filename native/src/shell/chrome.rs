use nsh_core::{
    desktop::{MenuRole, TitleBarStyle},
    element::desktop::{
        MenuItem, current_window, on_reopen, quit, set_application_menu,
        title_bar as title_bar_insets,
    },
    prelude::*,
};

use eq_core::i18n::keys;

use crate::shell::{nav, palette, routes::Route, undo};
use crate::stores::locale::tr;
use crate::ui::desktop::set_title_bar;

pub const TITLE_BAR: f32 = 52.0;

#[derive(Clone, Copy, PartialEq)]
pub struct SidebarOpen(pub bool);

impl Default for SidebarOpen {
    fn default() -> Self {
        Self(true)
    }
}

pub fn sidebar_key() -> &'static str {
    if os() == nsh_core::platform::Os::MacOs {
        return "ctrl+cmd+s";
    }
    "mod+alt+s"
}

pub fn sidebar_open() -> bool {
    global::<SidebarOpen>().get().0
}

pub fn toggle_sidebar() {
    global::<SidebarOpen>().update(|open| open.0 = !open.0);
}

pub fn controls_inset() -> nsh_core::Points {
    title_bar_insets().left
}

pub fn install() {
    let window = current_window();
    effect(move || {
        set_title_bar(&window, TitleBarStyle::Hidden, Some(px(TITLE_BAR)));
        let window = window.clone();
        cleanup(move || set_title_bar(&window, TitleBarStyle::Default, None));
    });
    if crate::ui::native_kit::on_macos() {
        let window = current_window();
        effect(move || {
            set_glass(&window, true);
            let window = window.clone();
            cleanup(move || set_glass(&window, false));
        });
    }
    effect(move || {
        let dark = dark();
        set_application_menu(Some(menus(dark)));
    });
}

pub fn open_settings() {
    nav::open(Route::Settings(
        crate::shell::routes::SettingsSection::Storage,
    ));
}

pub fn exit() {
    quit();
}

pub fn show_on_reopen() {
    let window = current_window();
    on_reopen(move || {
        window.show();
        window.focus();
    });
}

fn menus(is_dark: bool) -> Vec<MenuItem> {
    let go =
        |route: Route| MenuItem::new(route.label()).on_select(move || nav::open(route.clone()));
    vec![
        MenuItem::submenu(
            crate::APP_NAME,
            [
                MenuItem::role(MenuRole::About),
                MenuItem::separator(),
                MenuItem::new(format!(
                    "{}  {}",
                    tr(keys::NATIVE_MENU_SETTINGS),
                    key_label("mod+,")
                ))
                .on_select(open_settings),
                MenuItem::separator(),
                MenuItem::new(format!(
                    "{}  {}",
                    tr(keys::NATIVE_MENU_COMMAND_PALETTE),
                    key_label("mod+k")
                ))
                .on_select(palette::toggle),
                MenuItem::new(format!("{}  {}", tr(keys::NATIVE_UNDO), key_label("mod+z")))
                    .on_select(undo::undo),
                MenuItem::new(format!(
                    "{}  {}",
                    tr(keys::NATIVE_REDO),
                    key_label("mod+shift+z")
                ))
                .on_select(undo::redo),
                MenuItem::separator(),
                MenuItem::new(tr(keys::NATIVE_MENU_TOGGLE_APPEARANCE))
                    .checked(is_dark)
                    .on_select(crate::shell::toggle_appearance),
                MenuItem::separator(),
                MenuItem::role(MenuRole::Quit),
            ],
        ),
        MenuItem::submenu(
            tr(keys::NATIVE_MENU_VIEW),
            [MenuItem::new(format!(
                "{}  {}",
                tr(keys::READER_TOGGLE_SIDEBAR),
                key_label(sidebar_key())
            ))
            .on_select(toggle_sidebar)],
        ),
        MenuItem::submenu(
            tr(keys::NATIVE_MENU_GO),
            Route::DESTINATIONS
                .iter()
                .filter(|route| !HELP.contains(route))
                .cloned()
                .map(go)
                .collect::<Vec<_>>(),
        ),
        MenuItem::submenu(
            tr(keys::NATIVE_MENU_WINDOW),
            [
                MenuItem::role(MenuRole::Minimize),
                MenuItem::role(MenuRole::Zoom),
                MenuItem::role(MenuRole::ToggleFullScreen),
            ],
        ),
        MenuItem::submenu(
            tr(keys::NATIVE_MENU_HELP),
            [
                go(Route::About),
                go(Route::Faq),
                go(Route::Contact),
                MenuItem::separator(),
                go(Route::Privacy),
                go(Route::Terms),
            ],
        ),
    ]
}

const HELP: [Route; 5] = [
    Route::About,
    Route::Faq,
    Route::Contact,
    Route::Privacy,
    Route::Terms,
];

fn set_glass(window: &nsh_core::element::desktop::WindowRef, on: bool) {
    use nsh_core::desktop::{Backdrop, WindowAttributes};
    let mut attributes = WindowAttributes::default();
    attributes.transparent = Some(on);
    attributes.backdrop = Some(Backdrop::None);
    window.set(attributes);
}
