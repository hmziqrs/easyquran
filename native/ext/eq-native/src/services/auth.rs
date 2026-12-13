use std::{path::PathBuf, rc::Rc, sync::Arc};

use eq_core::{
    api::{ApiClient, ApiConfig, AuthMachine},
    device::{DeviceEnv, FormFactor, Platform},
    kv::{KeyValue, SecretStore},
};

use super::{
    storage::{NshKv, PlatformSecrets, SharedSecrets},
    transport::NshTransport,
};

pub fn api_config() -> ApiConfig {
    if let Some(base) = option_env!("EQ_API_BASE") {
        return ApiConfig::new(base);
    }
    if cfg!(debug_assertions) {
        return ApiConfig::local();
    }
    ApiConfig::production()
}

pub fn device_env() -> DeviceEnv {
    let platform = Platform::current().unwrap_or(Platform::Linux);
    let form_factor = match platform {
        Platform::Ios | Platform::Android => FormFactor::Phone,
        Platform::Macos | Platform::Windows | Platform::Linux => FormFactor::Desktop,
    };
    DeviceEnv {
        platform,
        form_factor,
        os_major: os_major(),
        app_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        os_id: os_id(),
    }
}

fn os_major() -> Option<i32> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        i32::try_from(version.majorVersion).ok().filter(|&v| v > 0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    {
        None
    }
}

fn os_id() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/etc/machine-id")
            .ok()
            .filter(|id| !id.trim().is_empty())
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

pub fn open_secrets(data_dir: Option<PathBuf>) -> Arc<PlatformSecrets> {
    PlatformSecrets::open(data_dir)
}

pub fn build(secrets: Arc<PlatformSecrets>) -> (Rc<ApiClient>, Rc<AuthMachine>) {
    let secrets: Rc<dyn SecretStore> = Rc::new(SharedSecrets(secrets));
    let client = Rc::new(ApiClient::new(api_config(), Rc::new(NshTransport), secrets));
    let kv: Rc<dyn KeyValue> = Rc::new(NshKv);
    let machine = AuthMachine::new(client.clone(), kv);
    (client, machine)
}
