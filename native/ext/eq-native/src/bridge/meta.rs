use eq_core::{
    api::config::PRODUCTION_BASE,
    device::identity::{Platform, client_label},
    quran::{online::PRODUCTION_API_BASE, store::PRODUCTION_ARTIFACT_BASE},
};
use nsh_core::{JsonValue, prelude::*};
use serde_json::json;

const THEME: &str = include_str!("../../../../themes/theme.json");
const MACOS_THEME: &str = include_str!("../../../../themes/macos.json");
const PALETTES: [(&str, &str); 4] = [
    ("ink", include_str!("../../../../themes/palettes/ink.json")),
    (
        "sacred",
        include_str!("../../../../themes/palettes/sacred.json"),
    ),
    (
        "sapphire",
        include_str!("../../../../themes/palettes/sapphire.json"),
    ),
    (
        "sepia",
        include_str!("../../../../themes/palettes/sepia.json"),
    ),
];

fn parse(text: &str) -> JsonValue {
    serde_json::from_str(text).unwrap_or(JsonValue::Null)
}

#[module]
pub struct EqMeta;

#[module]
impl EqMeta {
    pub const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    pub fn build_config() -> JsonValue {
        let platform = Platform::current();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "debug": cfg!(debug_assertions),
            "apiBase": PRODUCTION_BASE,
            "quranApiBase": PRODUCTION_API_BASE,
            "artifactBase": PRODUCTION_ARTIFACT_BASE,
            "platform": platform.map(Platform::as_str),
            "client": platform.map(client_label),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
        })
    }

    pub fn theme() -> JsonValue {
        parse(THEME)
    }

    pub fn macos_theme() -> JsonValue {
        parse(MACOS_THEME)
    }

    pub fn palette_ids() -> Vec<String> {
        PALETTES.iter().map(|(id, _)| (*id).to_owned()).collect()
    }

    pub fn palette(id: String) -> JsonValue {
        PALETTES
            .iter()
            .find(|(p, _)| *p == id)
            .map_or(JsonValue::Null, |(_, text)| parse(text))
    }

    pub fn palettes() -> JsonValue {
        let map: serde_json::Map<String, JsonValue> = PALETTES
            .iter()
            .map(|(id, text)| ((*id).to_owned(), parse(text)))
            .collect();
        JsonValue::Object(map)
    }
}
