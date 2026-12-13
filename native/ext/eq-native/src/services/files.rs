use std::path::PathBuf;

use nsh_core::prelude::*;

pub const DEV_QURAN_DIR_ENV: &str = "EQ_QURAN_DIR";

pub fn app_data_dir() -> Option<PathBuf> {
    // why: prelude::data_dir() panics outside a Rust reactive owner (e.g. sync #[class] calls from QuickJS).
    nsh_core::data_dir()
}

pub fn quran_dir() -> Option<PathBuf> {
    app_data_dir().map(|dir| dir.join("quran"))
}

pub fn dev_quran_dir() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os(DEV_QURAN_DIR_ENV)?);
    dir.join("arabic").is_dir().then_some(dir)
}

pub fn asset_url(path: &str) -> String {
    format!("asset:/@{}/{path}", env!("CARGO_PKG_NAME"))
}

pub async fn read_asset(path: &str) -> Result<Vec<u8>, String> {
    let response = fetch(asset_url(path)).await?;
    if !response.ok() {
        return Err(format!("asset {path}: status {}", response.status()));
    }
    Ok(response.body)
}
