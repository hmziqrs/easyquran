use nsh_core::prelude::*;

pub mod bridge;
pub mod services;
pub mod views;

#[native_module("eq-native")]
fn exports(registry: &mut Registry) {
    // why: nsh check runs exports() in a headless describe binary with no reactive runtime; keep it pure registration.
    registry.assets(assets!());
    bridge::register(registry);
    views::register(registry);
}

#[cfg(target_os = "macos")]
#[native_components(macos)]
fn macos_components(components: &nsh_platform_macos::Components) {
    views::register_macos(components);
}

#[cfg(target_os = "ios")]
#[native_components(ios)]
fn ios_components(components: &nsh_platform_ios::Components) {
    views::register_ios(components);
}

#[cfg(target_os = "android")]
#[native_components(android)]
fn android_components(components: &nsh::Components) {
    views::register_android(components);
}
