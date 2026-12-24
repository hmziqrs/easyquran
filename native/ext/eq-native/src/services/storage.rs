use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use eq_core::kv::{Flushed, KeyStoreKind, KeyValue, KvError, SecretStore};

const SET_ASIDE_PREFIX: &str = "kv.json.corrupt-";

struct DiskKv {
    path: Option<PathBuf>,
    map: BTreeMap<String, String>,
    held: bool,
}

impl DiskKv {
    fn load(path: Option<PathBuf>) -> Self {
        let mut state = DiskKv {
            path,
            map: BTreeMap::new(),
            held: false,
        };
        let Some(path) = &state.path else {
            return state;
        };
        match std::fs::read(path) {
            Ok(raw) => match serde_json::from_slice(&raw) {
                Ok(map) => state.map = map,
                Err(_) => {
                    log::warn!("kv.json does not parse; keeping it aside");
                    state.held = !set_aside(path);
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                log::warn!("kv.json unreadable, not overwriting it: {}", e.kind());
                state.held = true;
            }
        }
        state
    }
}

fn set_aside(path: &Path) -> bool {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    std::fs::rename(path, path.with_file_name(format!("{SET_ASIDE_PREFIX}{at}"))).is_ok()
}

fn remove_set_aside(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(SET_ASIDE_PREFIX) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

static KV: OnceLock<Mutex<DiskKv>> = OnceLock::new();

fn kv_lock() -> std::sync::MutexGuard<'static, DiskKv> {
    KV.get_or_init(|| {
        // why: nsh_core::storage::Storage reads reactive ambient storage and panics in sync QuickJS #[module]/#[class] calls.
        Mutex::new(DiskKv::load(
            nsh_core::data_dir().map(|d| d.join("kv.json")),
        ))
    })
    .lock()
    .unwrap_or_else(|e| e.into_inner())
}

fn persist_kv(state: &DiskKv) -> Result<(), KvError> {
    let Some(path) = &state.path else {
        return Ok(());
    };
    if state.held {
        return Err(KvError::Write("kv.json is unreadable".into()));
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = serde_json::to_string(&state.map).map_err(|e| KvError::Write(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    write_private(&tmp, body.as_bytes()).map_err(|e| KvError::Write(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| KvError::Write(e.to_string()))
}

pub fn kv_get(key: &str) -> Option<String> {
    kv_lock().map.get(key).cloned()
}

pub fn kv_set(key: &str, value: &str) -> Result<(), KvError> {
    let mut state = kv_lock();
    state.map.insert(key.to_owned(), value.to_owned());
    persist_kv(&state)
}

pub fn kv_remove(key: &str) {
    let mut state = kv_lock();
    if state.map.remove(key).is_some() {
        let _ = persist_kv(&state);
    }
}

pub fn kv_keys() -> Vec<String> {
    kv_lock().map.keys().cloned().collect()
}

pub fn kv_erase_set_aside() {
    let state = kv_lock();
    if let Some(dir) = state.path.as_deref().and_then(Path::parent) {
        remove_set_aside(dir);
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NshKv;

impl KeyValue for NshKv {
    fn get(&self, key: &str) -> Option<String> {
        kv_get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        kv_set(key, value)
    }

    fn remove(&self, key: &str) {
        kv_remove(key);
    }

    fn keys(&self) -> Vec<String> {
        kv_keys()
    }
}

struct FileBackend {
    path: PathBuf,
}

impl FileBackend {
    #[cfg(unix)]
    fn exposed(&self) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(&self.path).is_ok_and(|m| m.permissions().mode() & 0o077 != 0)
    }

    #[cfg(not(unix))]
    fn exposed(&self) -> bool {
        false
    }

    fn load(&self) -> Result<Option<String>, String> {
        if !self.path.exists() {
            return Ok(None);
        }
        if self.exposed() {
            let _ = std::fs::remove_file(&self.path);
            return Ok(None);
        }
        std::fs::read_to_string(&self.path)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    fn save(&self, blob: Option<&str>) -> Result<(), String> {
        let Some(blob) = blob else {
            return match std::fs::remove_file(&self.path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        write_private(&tmp, blob.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    fn entries(&self) -> BTreeMap<String, String> {
        match self.load() {
            Ok(Some(blob)) => parse_blob(&blob),
            Ok(None) => BTreeMap::new(),
            Err(e) => {
                log::warn!("secret file unreadable: {}", redact(&e));
                BTreeMap::new()
            }
        }
    }

    fn persist(&self, cache: &BTreeMap<String, String>) -> bool {
        let saved = if cache.is_empty() {
            self.save(None)
        } else {
            serde_json::to_string(cache)
                .map_err(|e| e.to_string())
                .and_then(|blob| self.save(Some(&blob)))
        };
        if let Err(e) = &saved {
            log::warn!("secret file write failed: {}", redact(e));
        }
        saved.is_ok()
    }
}

#[cfg(unix)]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let _ = std::fs::remove_file(path);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(not(unix))]
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn parse_blob(blob: &str) -> BTreeMap<String, String> {
    serde_json::from_str(blob).unwrap_or_default()
}

fn redact(error: &str) -> String {
    error.chars().take(120).collect()
}

#[cfg(not(target_arch = "wasm32"))]
const FLUSH_TIMEOUT: Duration = Duration::from_secs(10);

enum Command {
    Set(String, String),
    Remove(String),
    #[cfg(not(target_arch = "wasm32"))]
    Flush(mpsc::SyncSender<bool>),
}

pub struct PlatformSecrets {
    cache: Mutex<BTreeMap<String, String>>,
    writer: Option<mpsc::Sender<Command>>,
    kind: KeyStoreKind,
}

impl std::fmt::Debug for PlatformSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.cache.lock().map(|c| c.len()).unwrap_or(0);
        f.debug_struct("PlatformSecrets")
            .field("kind", &self.kind)
            .field("entries", &count)
            .finish_non_exhaustive()
    }
}

impl PlatformSecrets {
    pub fn open(data_dir: Option<PathBuf>) -> Arc<Self> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (loaded_tx, loaded_rx) = mpsc::sync_channel(1);
            let (tx, rx) = mpsc::channel::<Command>();
            let spawned = std::thread::Builder::new()
                .name("eq-secrets".into())
                .spawn(move || worker::run(data_dir, &loaded_tx, &rx));
            if spawned.is_err() {
                return Arc::new(Self::memory());
            }
            let Ok((cache, kind, persists)) = loaded_rx.recv() else {
                return Arc::new(Self::memory());
            };
            Arc::new(Self {
                cache: Mutex::new(cache),
                writer: persists.then_some(tx),
                kind,
            })
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = data_dir;
            Arc::new(Self::memory())
        }
    }

    pub fn memory() -> Self {
        Self {
            cache: Mutex::new(BTreeMap::new()),
            writer: None,
            kind: KeyStoreKind::None,
        }
    }

    fn send(&self, command: Command) -> Result<(), KvError> {
        let Some(writer) = &self.writer else {
            return Ok(());
        };
        writer
            .send(command)
            .map_err(|_| KvError::Write("secret writer stopped".into()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod worker {
    use std::{collections::BTreeMap, path::PathBuf, sync::mpsc};

    use eq_core::kv::KeyStoreKind;
    use nsh_secure_storage::{SecureStorage, SecureStorageOptions};

    use super::{Command, FileBackend, redact};

    const STORE: &str = "fyi.easyquran.app.secrets";

    pub(super) type Loaded = (BTreeMap<String, String>, KeyStoreKind, bool);

    enum Sink {
        Library(SecureStorage),
        File(FileBackend, BTreeMap<String, String>),
    }

    fn options() -> SecureStorageOptions {
        let mut options = SecureStorageOptions::default();
        let platform = &mut options.platform;
        platform.ios.apple.account_name = STORE.to_owned();
        platform.ios.apple.accessibility =
            nsh_secure_storage::KeychainAccessibility::FirstUnlockThisDevice;
        platform.macos.apple.account_name = STORE.to_owned();
        platform.macos.uses_data_protection_keychain = false;
        platform.windows.account_name = STORE.to_owned();
        platform.linux.account_name = STORE.to_owned();
        options
    }

    pub(super) fn run(
        data_dir: Option<PathBuf>,
        loaded: &mpsc::SyncSender<Loaded>,
        commands: &mpsc::Receiver<Command>,
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let Ok(runtime) = runtime else {
            let _ = loaded.send((BTreeMap::new(), KeyStoreKind::None, false));
            return;
        };
        runtime.block_on(async move {
            let file = data_dir.map(|dir| FileBackend {
                path: dir.join("secrets.json"),
            });
            let Some((mut sink, cache, kind)) = start(file).await else {
                let _ = loaded.send((BTreeMap::new(), KeyStoreKind::None, false));
                return;
            };
            if loaded.send((cache, kind, true)).is_err() {
                return;
            }
            let mut lost = false;
            while let Ok(command) = commands.recv() {
                match command {
                    Command::Flush(reply) => {
                        let _ = reply.send(!std::mem::take(&mut lost));
                    }
                    write => lost |= !apply(&mut sink, write).await,
                }
            }
        });
    }

    async fn start(
        file: Option<FileBackend>,
    ) -> Option<(Sink, BTreeMap<String, String>, KeyStoreKind)> {
        if cfg!(all(debug_assertions, target_os = "macos")) {
            let file = file?;
            let cache = file.entries();
            return Some((Sink::File(file, cache.clone()), cache, KeyStoreKind::File));
        }
        let store = SecureStorage::new(options());
        match store.read_all(&Default::default()).await {
            Ok(entries) => {
                let mut cache: BTreeMap<String, String> = entries
                    .into_iter()
                    .map(|(k, v)| (k, v.as_str().to_owned()))
                    .collect();
                migrate_legacy(store, file.as_ref(), &mut cache).await;
                Some((Sink::Library(store), cache, KeyStoreKind::OsKeystore))
            }
            Err(e) => {
                log::warn!("secure storage unavailable ({}), using the file", e.code());
                let file = file?;
                let cache = file.entries();
                Some((Sink::File(file, cache.clone()), cache, KeyStoreKind::File))
            }
        }
    }

    async fn apply(sink: &mut Sink, command: Command) -> bool {
        match sink {
            Sink::Library(store) => {
                let done = match &command {
                    Command::Set(key, value) => {
                        store.write(key, Some(value), &Default::default()).await
                    }
                    Command::Remove(key) => store.delete(key, &Default::default()).await,
                    Command::Flush(_) => return true,
                };
                if let Err(e) = &done {
                    log::warn!("secret write failed: {}", e.code());
                }
                done.is_ok()
            }
            Sink::File(file, cache) => {
                match command {
                    Command::Set(key, value) => {
                        cache.insert(key, value);
                    }
                    Command::Remove(key) => {
                        cache.remove(&key);
                    }
                    Command::Flush(_) => return true,
                }
                file.persist(cache)
            }
        }
    }

    pub(super) async fn migrate(
        store: SecureStorage,
        old: BTreeMap<String, String>,
        cache: &mut BTreeMap<String, String>,
    ) -> bool {
        let mut all = true;
        for (key, value) in old {
            if cache.contains_key(&key) {
                continue;
            }
            match store.write(&key, Some(&value), &Default::default()).await {
                Ok(()) => {
                    cache.insert(key, value);
                }
                Err(e) => {
                    log::warn!("secret migration write failed: {}", e.code());
                    all = false;
                }
            }
        }
        all
    }

    async fn migrate_legacy(
        store: SecureStorage,
        file: Option<&FileBackend>,
        cache: &mut BTreeMap<String, String>,
    ) {
        legacy::migrate_keyring(store, cache).await;
        let Some(file) = file else {
            return;
        };
        let old = file.entries();
        if old.is_empty() {
            return;
        }
        if migrate(store, old, cache).await
            && let Err(e) = file.save(None)
        {
            log::warn!("old secret file not removed: {}", redact(&e));
        }
    }

    mod legacy {
        use std::collections::BTreeMap;

        use nsh_secure_storage::SecureStorage;

        #[cfg(target_vendor = "apple")]
        pub(super) async fn migrate_keyring(
            store: SecureStorage,
            cache: &mut BTreeMap<String, String>,
        ) {
            let mut options = nsh_secure_storage::SecureStorageOptions::default();
            options.platform.ios.apple.account_name = "fyi.easyquran.app".to_owned();
            options.platform.macos.apple.account_name = "fyi.easyquran.app".to_owned();
            options.platform.macos.uses_data_protection_keychain = false;
            let old = SecureStorage::new(options);
            let blob = match old.read("secrets", &Default::default()).await {
                Ok(Some(blob)) => blob,
                Ok(None) => return,
                Err(e) => {
                    log::warn!("old keychain item unreadable: {}", e.code());
                    return;
                }
            };
            let entries = crate::services::storage::parse_blob(&blob);
            if super::migrate(store, entries, cache).await
                && let Err(e) = old.delete("secrets", &Default::default()).await
            {
                log::warn!("old keychain item not removed: {}", e.code());
            }
        }

        #[cfg(target_os = "windows")]
        pub(super) async fn migrate_keyring(
            store: SecureStorage,
            cache: &mut BTreeMap<String, String>,
        ) {
            let Ok(entry) = keyring::Entry::new("fyi.easyquran.app", "secrets") else {
                return;
            };
            let read = nsh_core::prelude::blocking(move || {
                let blob = entry.get_password();
                (entry, blob)
            })
            .await;
            let Ok((entry, Ok(blob))) = read else {
                return;
            };
            let entries = crate::services::storage::parse_blob(&blob);
            if super::migrate(store, entries, cache).await {
                let _ = nsh_core::prelude::blocking(move || entry.delete_credential()).await;
            }
        }

        #[cfg(not(any(target_vendor = "apple", target_os = "windows")))]
        pub(super) async fn migrate_keyring(
            _store: SecureStorage,
            _cache: &mut BTreeMap<String, String>,
        ) {
        }
    }
}

impl SecretStore for PlatformSecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.cache.lock().ok()?.get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| KvError::Write("secret cache poisoned".into()))?;
        cache.insert(key.to_owned(), value.to_owned());
        self.send(Command::Set(key.to_owned(), value.to_owned()))
    }

    fn remove(&self, key: &str) {
        let Ok(mut cache) = self.cache.lock() else {
            return;
        };
        if cache.remove(key).is_some() {
            let _ = self.send(Command::Remove(key.to_owned()));
        }
    }

    fn kind(&self) -> KeyStoreKind {
        self.kind
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn flushed(&self) -> Flushed<'_> {
        let (reply, done) = mpsc::sync_channel(1);
        let queued = self.writer.as_ref().map(|w| w.send(Command::Flush(reply)));
        Box::pin(async move {
            match queued {
                None => Err(KvError::Write("no persistent secret store".into())),
                Some(Err(_)) => Err(KvError::Write("secret writer stopped".into())),
                Some(Ok(())) => {
                    let stored =
                        nsh_core::prelude::blocking(move || done.recv_timeout(FLUSH_TIMEOUT)).await;
                    match stored {
                        Ok(Ok(true)) => Ok(()),
                        _ => Err(KvError::Write("secret was not stored".into())),
                    }
                }
            }
        })
    }
}

#[derive(Debug, Clone)]
pub struct SharedSecrets(pub Arc<PlatformSecrets>);

impl SecretStore for SharedSecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key)
    }
    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        self.0.set(key, value)
    }
    fn remove(&self, key: &str) {
        self.0.remove(key);
    }
    fn kind(&self) -> KeyStoreKind {
        self.0.kind()
    }
    fn flushed(&self) -> Flushed<'_> {
        self.0.flushed()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn file_store_is_private_and_drops_an_exposed_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("eq-secrets-{}", std::process::id()));
        let backend = FileBackend {
            path: dir.join("secrets.json"),
        };
        backend.save(Some(r#"{"eq.session":"s"}"#)).unwrap();
        let mode = std::fs::metadata(&backend.path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(backend.load().unwrap().is_some());
        std::fs::set_permissions(&backend.path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(backend.load().unwrap(), None, "exposed file is dropped");
        assert!(!backend.path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_kv_file_is_kept_and_an_unreadable_one_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("eq-kv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kv.json");
        std::fs::write(&path, "{\"easyquran.notes.local\":").unwrap();
        let mut state = DiskKv::load(Some(path.clone()));
        assert!(state.map.is_empty());
        state.map.insert("k".into(), "v".into());
        persist_kv(&state).unwrap();
        let kept: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().contains(SET_ASIDE_PREFIX))
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            std::fs::read_to_string(&kept[0]).unwrap(),
            "{\"easyquran.notes.local\":"
        );
        assert_eq!(DiskKv::load(Some(path.clone())).map["k"], "v");

        remove_set_aside(&dir);
        assert!(!kept[0].exists() && path.exists());

        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let blocked = DiskKv::load(Some(path.clone()));
        assert!(persist_kv(&blocked).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(all(debug_assertions, target_os = "macos"))]
    #[test]
    fn flushed_means_the_session_is_already_on_disk() {
        let dir = std::env::temp_dir().join(format!("eq-flush-{}", std::process::id()));
        let store = PlatformSecrets::open(Some(dir.clone()));
        store.set("eq.session", "SESSION-VALUE").unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(store.flushed()).unwrap();
        let saved = std::fs::read_to_string(dir.join("secrets.json")).unwrap();
        assert!(saved.contains("SESSION-VALUE"));
        assert!(
            runtime
                .block_on(PlatformSecrets::memory().flushed())
                .is_err()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn debug_shows_no_values() {
        let store = PlatformSecrets::memory();
        store.set("eq.session", "SESSION-VALUE").unwrap();
        assert!(!format!("{store:?}").contains("SESSION-VALUE"));
    }

    #[test]
    fn migration_moves_missing_entries_and_keeps_newer_ones() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let store = nsh_secure_storage::SecureStorage::memory();
            store
                .write("eq.session", Some("new"), &Default::default())
                .await
                .unwrap();
            let mut cache = BTreeMap::from([("eq.session".to_owned(), "new".to_owned())]);
            let old = parse_blob(r#"{"eq.session":"old","eq.device.key.7":"k"}"#);
            assert!(worker::migrate(store, old, &mut cache).await);
            assert_eq!(cache["eq.session"], "new");
            assert_eq!(cache["eq.device.key.7"], "k");
            let stored = store
                .read("eq.device.key.7", &Default::default())
                .await
                .unwrap();
            assert_eq!(stored.as_deref().map(String::as_str), Some("k"));
        });
    }
}
