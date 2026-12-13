pub mod analytics;
#[cfg(target_os = "android")]
mod android_jni;

pub mod audio;
pub mod auth;
pub mod consent;
pub mod env;
pub mod error;
pub mod files;
pub mod media_session;
pub mod monitoring;
pub mod notifications;
pub mod passkeys;
pub mod platform;
pub mod push;
pub mod storage;
pub mod time;
pub mod transport;
pub mod wake_lock;

pub const APP_NAME: &str = "EasyQuran";

pub fn install_prelaunch() {
    push::install();
    monitoring::install();
}
