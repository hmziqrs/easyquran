use std::sync::LazyLock;

use nsh_core::element::SharedString;

pub const KNOWN_CAPABILITIES: &[&str] = &[
    "windows",
    "network",
    "webview",
    "statusBar",
    "clipboard",
    "picker",
    "speech",
    "share",
    "notifications",
    "audio",
    "application",
    "homeDir",
    "openUrl",
    "process",
    "fs",
    "host",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capability {
    pub name: SharedString,
    pub declared: bool,
}

static MANIFEST: LazyLock<Option<serde_json::Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../nsh.json")).ok());

pub fn registry() -> Vec<Capability> {
    let mut registry: Vec<Capability> = KNOWN_CAPABILITIES
        .iter()
        .map(|name| Capability {
            name: (*name).into(),
            declared: declared(name),
        })
        .collect();
    if let Some(extras) = MANIFEST
        .as_ref()
        .and_then(|json| json.get("capabilities"))
        .and_then(serde_json::Value::as_object)
    {
        for name in extras.keys() {
            if !KNOWN_CAPABILITIES.contains(&name.as_str()) {
                registry.push(Capability {
                    name: name.clone().into(),
                    declared: true,
                });
            }
        }
    }
    registry
}

pub fn declared(name: &str) -> bool {
    MANIFEST
        .as_ref()
        .and_then(|json| json.get("capabilities"))
        .and_then(serde_json::Value::as_object)
        .is_some_and(|caps| caps.contains_key(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_key_is_listed_once() {
        let names = registry();
        for known in KNOWN_CAPABILITIES {
            assert_eq!(
                names.iter().filter(|c| c.name.as_ref() == *known).count(),
                1,
                "{known} appears once"
            );
        }
    }

    #[test]
    fn the_manifest_is_read_as_declared() {
        assert!(declared("network"));
        assert!(declared("audio"));
        assert!(declared("windows"));
        assert!(!declared("webview"));
    }

    #[test]
    fn every_declared_key_is_known() {
        for capability in registry() {
            assert!(
                !capability.declared || KNOWN_CAPABILITIES.contains(&capability.name.as_ref()),
                "unknown capability key {}",
                capability.name
            );
        }
    }
}
