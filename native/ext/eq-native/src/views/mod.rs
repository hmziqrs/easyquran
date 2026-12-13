use nsh_base::theme;
use nsh_core::{JsonValue, color::Rgba, prelude::*};

pub mod arabic;
pub mod command_bar;
pub mod controls;
pub mod kit;
pub mod soft_edges;

pub use arabic::ArabicAyah;
pub use command_bar::CommandBar;
pub use controls::{NativeButton, NativeSegmented, NativeSwitch};
pub use kit::{
    KitCheckbox, KitColorWell, KitDate, KitGlassBar, KitGlassButton, KitMaterial, KitMenu,
    KitPopup, KitProgress, KitRadio, KitSearchField, KitSlider, KitSpinner, KitStepper, KitTabs,
    KitTextField,
};
pub use soft_edges::SoftEdges;

use crate::services::platform::EqPlatform;

pub fn on_macos() -> bool {
    cfg!(target_os = "macos") && os() == nsh_core::platform::Os::MacOs
}

pub fn on_ios() -> bool {
    cfg!(target_os = "ios") && os() == nsh_core::platform::Os::Ios
}

pub fn on_apple() -> bool {
    on_macos() || on_ios()
}

fn rgb_of(color: Hsla) -> JsonValue {
    let c = Rgba::from(color);
    JsonValue::from(vec![f64::from(c.r), f64::from(c.g), f64::from(c.b)])
}

pub fn tint_of(c: AdaptiveColor) -> JsonValue {
    rgb_of(if dark() { c.dark } else { c.light })
}

fn accent() -> JsonValue {
    tint_of(theme().primary)
}

fn number(value: f64) -> JsonValue {
    serde_json::Number::from_f64(value).map_or(JsonValue::Null, JsonValue::Number)
}

pub fn register(registry: &mut Registry) {
    registry
        .module::<EqPlatform>()
        .register::<NativeButton>()
        .register::<NativeSwitch>()
        .register::<NativeSegmented>()
        .register::<KitSlider>()
        .register::<KitCheckbox>()
        .register::<KitRadio>()
        .register::<KitPopup>()
        .register::<KitStepper>()
        .register::<KitProgress>()
        .register::<KitSpinner>()
        .register::<KitDate>()
        .register::<KitColorWell>()
        .register::<KitTextField>()
        .register::<KitSearchField>()
        .register::<KitTabs>()
        .register::<KitGlassButton>()
        .register::<KitGlassBar>()
        .register::<KitMaterial>()
        .register::<KitMenu>()
        .register::<SoftEdges>()
        .register::<CommandBar>()
        .register::<ArabicAyah>();
}

#[cfg(target_os = "macos")]
pub fn register_macos(components: &nsh_platform_macos::Components) {
    controls::register_macos(components);
    kit::register_macos(components);
    command_bar::register_macos(components);
}

#[cfg(target_os = "ios")]
pub fn register_ios(components: &nsh_platform_ios::Components) {
    controls::register_ios(components);
    kit::register_ios(components);
    soft_edges::register(components);
}

#[cfg(target_os = "android")]
pub fn register_android(_components: &nsh::Components) {}
