use nsh_core::Points;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowMode};
use nsh_core::element::desktop::{MenuItem, WindowRef, set_application_menu, title_bar};

pub fn use_custom_title_bar(window: &WindowRef) {
    set_title_bar(window, TitleBarStyle::Hidden, None);
}

pub fn set_title_bar(window: &WindowRef, style: TitleBarStyle, height: Option<Points>) {
    let mut bar = TitleBarOptions::default();
    bar.style = style;
    bar.height = height;
    let mut attributes = WindowAttributes::default();
    attributes.title_bar = Some(bar);
    window.set(attributes);
}

pub fn set_window_title(window: &WindowRef, title: impl Into<String>) {
    let mut attributes = WindowAttributes::default();
    attributes.title = Some(title.into());
    window.set(attributes);
}

pub fn toggle_maximize(window: &WindowRef) {
    let maximized = window
        .state()
        .is_some_and(|state| state.mode == WindowMode::Maximized);
    window.set_mode(if maximized {
        WindowMode::Normal
    } else {
        WindowMode::Maximized
    });
}

pub fn title_bar_inset() -> nsh_core::Edges<nsh_core::Points> {
    title_bar()
}

pub fn set_app_menu(items: Option<Vec<MenuItem>>) {
    set_application_menu(items);
}

pub fn menu_action(label: &'static str, on_select: impl Fn() + 'static) -> MenuItem {
    MenuItem::new(label).on_select(on_select)
}
