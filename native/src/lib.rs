use nsh_base::theme;
use nsh_core::{element::desktop::window as app_window, prelude::*};

pub const APP_NAME: &str = "EasyQuran";

pub mod app;
pub mod features;
pub mod foundation;
pub mod platform;
pub mod services;
pub mod shell;
pub mod state;
pub mod stores;
pub mod ui;

#[native_module("easyquran/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
    registry.assets(nsh_core::element::assets!());
    services::push::install();
}

#[native_components(ios)]
fn ios_components(components: &nsh_platform_ios::Components) {
    shell::soft_edges::register(components);
    ui::native::register_ios(components);
    ui::native_kit::register_ios(components);
}

#[native_components(macos)]
fn macos_components(components: &nsh_platform_macos::Components) {
    ui::native::register_macos(components);
    ui::native_kit::register_macos(components);
    shell::command_bar::register_macos(components);
}

#[component]
pub fn App() -> impl IntoElement {
    stores::locale::install();
    app_window().id("main").title(APP_NAME).content(|| {
        view()
            .flex_1()
            .direction(stores::locale::layout_direction)
            .bg(move || {
                if shell::glass_window() {
                    nsh_core::element::AdaptiveColor::TRANSPARENT
                } else {
                    theme().background
                }
            })
            .text_color(move || theme().foreground)
            .child(app::root())
    })
}
