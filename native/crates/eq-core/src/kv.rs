use std::{cell::RefCell, collections::BTreeMap, future::Future, pin::Pin};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KvError {
    #[error("storage write failed: {0}")]
    Write(String),
    #[error("storage unavailable")]
    Unavailable,
}

pub trait KeyValue {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<(), KvError>;
    fn remove(&self, key: &str);
    fn keys(&self) -> Vec<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStoreKind {
    SecureHardware,
    OsKeystore,
    File,
    None,
}

impl KeyStoreKind {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyStoreKind::SecureHardware => "secure_hardware",
            KeyStoreKind::OsKeystore => "os_keystore",
            KeyStoreKind::File => "file",
            KeyStoreKind::None => "none",
        }
    }
}

pub type Flushed<'a> = Pin<Box<dyn Future<Output = Result<(), KvError>> + 'a>>;

pub trait SecretStore {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<(), KvError>;
    fn remove(&self, key: &str);
    fn kind(&self) -> KeyStoreKind;

    fn flushed(&self) -> Flushed<'_> {
        Box::pin(std::future::ready(Ok(())))
    }
}

#[derive(Debug, Default)]
pub struct MemoryKv {
    map: RefCell<BTreeMap<String, String>>,
}

impl MemoryKv {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyValue for MemoryKv {
    fn get(&self, key: &str) -> Option<String> {
        self.map.borrow().get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        self.map
            .borrow_mut()
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn remove(&self, key: &str) {
        self.map.borrow_mut().remove(key);
    }

    fn keys(&self) -> Vec<String> {
        self.map.borrow().keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_kv_roundtrips() {
        let kv = MemoryKv::new();
        kv.set("b", "2").unwrap();
        kv.set("a", "1").unwrap();
        assert_eq!(kv.get("a").as_deref(), Some("1"));
        assert_eq!(kv.keys(), vec!["a", "b"]);
        kv.remove("a");
        assert_eq!(kv.get("a"), None);
    }

    #[test]
    fn key_store_wire_names() {
        assert_eq!(KeyStoreKind::SecureHardware.as_str(), "secure_hardware");
        assert_eq!(KeyStoreKind::OsKeystore.as_str(), "os_keystore");
        assert_eq!(KeyStoreKind::File.as_str(), "file");
        assert_eq!(KeyStoreKind::None.as_str(), "none");
    }
}
