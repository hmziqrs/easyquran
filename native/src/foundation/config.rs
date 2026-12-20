use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::state::event_bus;

pub const CONFIG_KEY: &str = "app.config";

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
#[non_exhaustive]
pub struct AppConfig {
    pub schema_version: u32,
    pub display_name: String,
    pub theme: String,
    pub telemetry_enabled: bool,
}

impl AppConfig {
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            display_name: String::new(),
            theme: "system".to_owned(),
            telemetry_enabled: true,
        }
    }
}

pub fn load() -> AppConfig {
    let Some(raw) = nsh_core::storage::Storage::get_item(CONFIG_KEY) else {
        return AppConfig::new();
    };
    let stored_version = serde_json::from_str::<Value>(&raw)
        .ok()
        .and_then(|value| value.get("schema_version").and_then(Value::as_u64));
    match migrate(&raw) {
        Ok(config) => {
            if stored_version != Some(u64::from(SCHEMA_VERSION)) {
                let _ = save(&config);
            }
            config
        }
        Err(error) => {
            crate::foundation::logging::log_error(&format!(
                "config unreadable, starting fresh: {error}"
            ));
            AppConfig::new()
        }
    }
}

pub fn save(config: &AppConfig) -> Result<(), crate::foundation::error::AppError> {
    let mut current = config.clone();
    current.schema_version = SCHEMA_VERSION;
    let json = serde_json::to_string(&current).map_err(|e| {
        crate::foundation::error::AppError::new("internal", "The config could not be encoded")
            .detail(e.to_string())
    })?;
    nsh_core::storage::Storage::set_item(CONFIG_KEY, json)?;
    event_bus::publish(event_bus::TOPIC_CONFIG_SAVED, CONFIG_KEY);
    Ok(())
}

pub fn migrate(raw: &str) -> Result<AppConfig, crate::foundation::error::AppError> {
    let value: Value = serde_json::from_str(raw).map_err(|e| {
        crate::foundation::error::AppError::new("invalid", "The config is not JSON")
            .detail(e.to_string())
    })?;
    match value.get("schema_version").and_then(Value::as_u64) {
        Some(1..) => serde_json::from_value(value).map_err(|e| {
            crate::foundation::error::AppError::new("invalid", "The config's fields do not fit")
                .detail(e.to_string())
        }),
        Some(0) | None => {
            let v0 = serde_json::from_value::<ConfigV0>(value).map_err(|e| {
                crate::foundation::error::AppError::new("invalid", "The config has no known shape")
                    .detail(e.to_string())
            })?;
            Ok(AppConfig {
                schema_version: SCHEMA_VERSION,
                display_name: v0.name,
                theme: if v0.dark { "dark" } else { "system" }.to_owned(),
                telemetry_enabled: true,
                ..AppConfig::default()
            })
        }
    }
}

#[derive(Deserialize)]
struct ConfigV0 {
    name: String,
    dark: bool,
}
