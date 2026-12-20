pub const LIVE_DEVICE_CAP: usize = 20;

pub const DEVICE_RETENTION_DAYS: i64 = 90;

pub const DEVICE_RETENTION_CLASS: &str = "device_registry";

#[derive(Clone, Debug)]
pub struct NewDeviceKey {
    pub public_key: String,
    pub thumbprint: String,
}

#[derive(Clone, Debug)]
pub struct NewUserDevice {
    pub user_id: i32,
    pub id: String,
    pub platform: String,
    pub client: String,
    pub form_factor: String,
    pub browser: Option<String>,
    pub os_major: Option<i32>,
    pub app_version: Option<String>,
    pub key_store: String,
    pub key: Option<NewDeviceKey>,
    pub continuity_hint: Option<String>,
}
