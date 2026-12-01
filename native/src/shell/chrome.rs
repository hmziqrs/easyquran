//! Desktop chrome: the hidden system title bar, the sidebar's open state
//! and the application menu (`nsh/desktop`'s `Window` and `Menu`). Everything here no-ops off the
//! desktops, so it is installed unconditionally. One owner per keystroke:
//! the shortcuts are keymap bindings (`shell::install`); the menu items
//! show them and carry no `shortcut` of their own.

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

/// The unified toolbar's height, as macOS draws one: the window controls
/// center in it, and the sidebar's top and each page's toolbar match it.
pub const TITLE_BAR: f32 = 52.0;

/// Whether the desktop sidebar shows; the toolbar toggle and
/// [`sidebar_key`] flip it.
#[derive(Clone, Copy, PartialEq)]
pub struct SidebarOpen(pub bool);

impl Default for SidebarOpen {
    fn default() -> Self {
        Self(true)
    }
}

/// The sidebar's shortcut: AppKit's ⌃⌘S on macOS, spelled with `cmd`
/// (never Ctrl with `mod`: off the Apple platforms `mod` is Ctrl, which the
/// keymap rejects twice over, and with it the whole root). Ctrl+Alt+S
/// elsewhere.
pub fn sidebar_key() -> &'static str {
    if os() == nsh_core::platform::Os::MacOs {
        return "ctrl+cmd+s";
    }
    "mod+alt+s"
}

/// Whether the sidebar shows. Tracked.
pub fn sidebar_open() -> bool {
    global::<SidebarOpen>().get().0
}

/// Shows or hides the sidebar.
pub fn toggle_sidebar() {
    global::<SidebarOpen>().update(|open| open.0 = !open.0);
}

/// The window controls' lane on the toolbar's leading edge, for a toolbar
/// with no sidebar beside it. Tracked: full screen gives the lane back.
pub fn controls_inset() -> nsh_core::Points {
    title_bar_insets().left
}

/// The desktop shell's wiring: the hidden system title bar under the one
/// the shell draws, and the application menu. Undone when the desktop
/// shell goes (a window narrowed to the phone shell).
pub fn install() {
    let window = current_window();
    effect(move || {
        set_title_bar(&window, TitleBarStyle::Hidden, Some(px(TITLE_BAR)));
        let window = window.clone();
        cleanup(move || set_title_bar(&window, TitleBarStyle::Default, None));
    });
    // macOS: the window itself is see-through glass (the system's sidebar
    // material behind all of it); the sidebar paints nothing over it and
    // only the content column paints the page's background.
    if crate::ui::native_kit::on_macos() {
        let window = current_window();
        effect(move || {
            set_glass(&window, true);
            let window = window.clone();
            cleanup(move || set_glass(&window, false));
        });
    }
    effect(move || {
        // Read so the menu (its appearance item's check mark) follows; the
        // labels' `tr` reads the locale, so a switch rebuilds it too.
        let dark = dark();
        set_application_menu(Some(menus(dark)));
    });
}

/// Opens Settings (`mod+,` and the app menu, as every Mac app has it).
pub fn open_settings() {
    nav::open(Route::Settings(
        crate::shell::routes::SettingsSection::Storage,
    ));
}

/// Ends the app (the exit ask's command). Desktops only.
pub fn exit() {
    quit();
}

/// Brings the window back when the Dock or a second launch asks for the
/// app: NSH shows nothing on its own, and on macOS the close button only
/// hides the window (`shell::command_bar`). Call it while rendering in the
/// window.
pub fn show_on_reopen() {
    let window = current_window();
    on_reopen(move || {
        window.show();
        window.focus();
    });
}

/// The application menu: the shell's commands, every route, the window.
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

/// The pages the Help menu holds, as a Mac app's Help menu does (on the web
/// they sit in the site footer).
const HELP: [Route; 5] = [
    Route::About,
    Route::Faq,
    Route::Contact,
    Route::Privacy,
    Route::Terms,
];

/// Makes `window` see-through (no background of its own), or opaque again.
fn set_glass(window: &nsh_core::element::desktop::WindowRef, on: bool) {
    use nsh_core::desktop::{Backdrop, WindowAttributes};
    let mut attributes = WindowAttributes::default();
    attributes.transparent = Some(on);
    // No system backdrop: the window is clear, the sidebar's own Liquid
    // Glass refracts the desktop and the content column paints its page.
    attributes.backdrop = Some(Backdrop::None);
    window.set(attributes);
}
