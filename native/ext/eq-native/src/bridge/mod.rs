use nsh_core::prelude::*;

mod audio;
mod auth;
mod common;
mod i18n;
mod meta;
mod quran;
mod routes;
mod share;
mod sync;

pub use common::install_secrets;

pub fn register(registry: &mut Registry) {
    registry.module::<routes::EqRoutes>();
    registry.module::<i18n::EqI18n>();
    registry.module::<meta::EqMeta>();
    registry.module::<share::EqShare>();
    registry.module::<audio::EqAudio>();
    registry.module::<quran::EqQuran>();
    registry.class::<auth::EqAuth>();
    registry.class::<sync::EqSync>();
    registry.class::<audio::EqRepeatRun>();
}
