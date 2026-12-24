use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    catalogue::{self, Artifact, ArtifactKind, TranslationEntry},
    db,
};
use crate::{
    clock::{Clock, SystemClock},
    net::{NetError, Request, Response, Transport},
};

pub const PRODUCTION_ARTIFACT_BASE: &str = "https://easyquran.fyi/_quran";
pub const CHUNK_BYTES: u64 = 512 * 1024;
pub const RETENTION_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
pub const RETENTION_CAP_COUNT: usize = 128;
pub const RETENTION_CAP_BYTES: u64 = 256 * 1024 * 1024;

const ACTIVE_SUFFIX: &str = ".sqlite";
const TEMP_SUFFIX: &str = ".sqlite.tmp";
const LAST_USED_FILE: &str = "last-used.json";
const SELECTION_FILE: &str = "selection.json";

static RECORDS: Mutex<()> = Mutex::new(());

fn records() -> MutexGuard<'static, ()> {
    RECORDS.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Selection {
    translations: Vec<String>,
    tafsir: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactBase {
    Remote(String),
    Directory(PathBuf),
}

impl Default for ArtifactBase {
    fn default() -> Self {
        ArtifactBase::Remote(PRODUCTION_ARTIFACT_BASE.to_owned())
    }
}

impl ArtifactBase {
    pub fn url(&self, artifact: &Artifact) -> Option<String> {
        match self {
            ArtifactBase::Remote(base) => {
                Some(format!("{}/{}", base.trim_end_matches('/'), artifact.path))
            }
            ArtifactBase::Directory(_) => None,
        }
    }

    pub fn local_file(&self, artifact: &Artifact) -> Option<PathBuf> {
        match self {
            ArtifactBase::Directory(dir) => {
                let rel = artifact
                    .path
                    .strip_prefix("tanzil/")
                    .unwrap_or(&artifact.path);
                Some(dir.join(rel))
            }
            ArtifactBase::Remote(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("unknown artifact {0}")]
    Unknown(String),
    #[error("network: {0}")]
    Net(NetError),
    #[error("http {0}")]
    Http(u16),
    #[error("{id}: size {got} != expected {expected}")]
    SizeMismatch { id: String, expected: u64, got: u64 },
    #[error("{0}: truncated or malformed chunk")]
    Truncated(String),
    #[error("{0}")]
    Invalid(String),
    #[error("io: {0}")]
    Io(String),
    #[error("{0} is a development file and is never deleted")]
    DevReadOnly(String),
}

impl StoreError {
    pub fn is_resumable(&self) -> bool {
        matches!(self, StoreError::Net(NetError::Offline(_)))
    }
}

fn io(e: std::io::Error) -> StoreError {
    StoreError::Io(e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactState {
    Absent,
    Partial { bytes: u64 },
    Present { bytes: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Usage {
    pub artifacts: Vec<(String, u64)>,
    pub partial_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub loaded: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadJob {
    pub artifact: Artifact,
    pub url: String,
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkWrite {
    Append(Vec<u8>),
    Replace(Vec<u8>),
}

impl DownloadJob {
    pub fn progress(&self) -> Progress {
        Progress {
            loaded: self.offset,
            total: self.artifact.size_bytes,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.offset >= self.artifact.size_bytes
    }

    pub fn next_request(&self) -> Option<Request> {
        if self.is_complete() {
            return None;
        }
        let end = (self.offset + CHUNK_BYTES).min(self.artifact.size_bytes) - 1;
        Some(
            Request::get(self.url.clone())
                .header("accept-encoding", "identity")
                .header("range", format!("bytes={}-{end}", self.offset)),
        )
    }

    pub fn accept(&mut self, response: Response) -> Result<ChunkWrite, StoreError> {
        let size = self.artifact.size_bytes;
        let id = self.artifact.id.clone();
        match response.status {
            206 => {
                let end = (self.offset + CHUNK_BYTES).min(size);
                let want = end - self.offset;
                if let Some(range) = response.header("content-range") {
                    let starts_right = range
                        .strip_prefix("bytes ")
                        .and_then(|r| r.split('-').next())
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        == Some(self.offset);
                    if !starts_right {
                        return Err(StoreError::Truncated(id));
                    }
                }
                if response.body.len() as u64 != want {
                    return Err(StoreError::Truncated(id));
                }
                self.offset = end;
                Ok(ChunkWrite::Append(response.body))
            }
            200 => {
                let got = response.body.len() as u64;
                if got != size {
                    return Err(StoreError::SizeMismatch {
                        id,
                        expected: size,
                        got,
                    });
                }
                self.offset = size;
                Ok(ChunkWrite::Replace(response.body))
            }
            status => Err(StoreError::Http(status)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactStore {
    root: PathBuf,
    base: ArtifactBase,
}

fn file_len(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
}

impl ArtifactStore {
    pub fn new(root: impl Into<PathBuf>, base: ArtifactBase) -> Self {
        Self {
            root: root.into(),
            base,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn base(&self) -> &ArtifactBase {
        &self.base
    }

    fn artifact(id: &str) -> Result<Artifact, StoreError> {
        catalogue::artifact(id).ok_or_else(|| StoreError::Unknown(id.to_owned()))
    }

    fn active_path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}{ACTIVE_SUFFIX}"))
    }

    fn temp_path(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}{TEMP_SUFFIX}"))
    }

    fn dev_file(&self, artifact: &Artifact) -> Option<PathBuf> {
        let path = self.base.local_file(artifact)?;
        (file_len(&path) == Some(artifact.size_bytes)).then_some(path)
    }

    pub fn path_for(&self, id: &str) -> Option<PathBuf> {
        let artifact = catalogue::artifact(id)?;
        if let Some(dev) = self.dev_file(&artifact) {
            return Some(dev);
        }
        let path = self.active_path(id);
        (file_len(&path) == Some(artifact.size_bytes)).then_some(path)
    }

    pub fn state(&self, id: &str) -> ArtifactState {
        if let Some(path) = self.path_for(id) {
            return ArtifactState::Present {
                bytes: file_len(&path).unwrap_or(0),
            };
        }
        match file_len(&self.temp_path(id)) {
            Some(bytes) => ArtifactState::Partial { bytes },
            None => ArtifactState::Absent,
        }
    }

    pub fn begin(&self, id: &str) -> Result<Option<DownloadJob>, StoreError> {
        let artifact = Self::artifact(id)?;
        if self.path_for(id).is_some() {
            return Ok(None);
        }
        let Some(url) = self.base.url(&artifact) else {
            return Err(StoreError::Invalid(format!(
                "{id}: not in the development directory"
            )));
        };
        fs::create_dir_all(&self.root).map_err(io)?;
        let temp = self.temp_path(id);
        let mut offset = file_len(&temp).unwrap_or(0);
        if offset > artifact.size_bytes {
            fs::remove_file(&temp).map_err(io)?;
            offset = 0;
        }
        Ok(Some(DownloadJob {
            artifact,
            url,
            offset,
        }))
    }

    pub fn write_chunk(&self, job: &DownloadJob, chunk: &ChunkWrite) -> Result<(), StoreError> {
        let temp = self.temp_path(&job.artifact.id);
        match chunk {
            ChunkWrite::Append(bytes) => {
                let mut f = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&temp)
                    .map_err(io)?;
                f.write_all(bytes).map_err(io)?;
                f.sync_data().map_err(io)
            }
            ChunkWrite::Replace(bytes) => {
                let mut f = fs::File::create(&temp).map_err(io)?;
                f.write_all(bytes).map_err(io)?;
                f.sync_all().map_err(io)
            }
        }
    }

    pub fn finish(&self, job: &DownloadJob) -> Result<PathBuf, StoreError> {
        let id = &job.artifact.id;
        let result = self.promote(id, job.artifact.size_bytes);
        if result.is_err() {
            self.discard(id);
        } else {
            let _ = self.stamp_used(id, SystemClock.unix_ms());
        }
        result
    }

    fn promote(&self, id: &str, size: u64) -> Result<PathBuf, StoreError> {
        let temp = self.temp_path(id);
        let got = file_len(&temp).unwrap_or(0);
        if got != size {
            return Err(StoreError::SizeMismatch {
                id: id.to_owned(),
                expected: size,
                got,
            });
        }
        db::validate_artifact(&temp, id).map_err(|e| StoreError::Invalid(e.to_string()))?;
        let active = self.active_path(id);
        fs::rename(&temp, &active).map_err(io)?;
        if file_len(&active) != Some(size) {
            let _ = fs::remove_file(&active);
            return Err(StoreError::Invalid(format!(
                "{id}: active file missing after switch"
            )));
        }
        Ok(active)
    }

    pub fn discard(&self, id: &str) {
        let _ = fs::remove_file(self.temp_path(id));
    }

    pub fn seed(&self, id: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let artifact = Self::artifact(id)?;
        if let Some(path) = self.path_for(id) {
            return Ok(path);
        }
        if bytes.len() as u64 != artifact.size_bytes {
            return Err(StoreError::SizeMismatch {
                id: id.to_owned(),
                expected: artifact.size_bytes,
                got: bytes.len() as u64,
            });
        }
        fs::create_dir_all(&self.root).map_err(io)?;
        let job = DownloadJob {
            url: String::new(),
            offset: 0,
            artifact,
        };
        self.write_chunk(&job, &ChunkWrite::Replace(bytes.to_vec()))?;
        self.finish(&job)
    }

    pub fn delete(&self, id: &str) -> Result<(), StoreError> {
        let artifact = Self::artifact(id)?;
        if self.dev_file(&artifact).is_some() {
            return Err(StoreError::DevReadOnly(id.to_owned()));
        }
        self.discard(id);
        match fs::remove_file(self.active_path(id)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io(e)),
        }
        let _guard = records();
        let mut used = self.read_last_used();
        if used.remove(id).is_some() {
            self.write_record(LAST_USED_FILE, &used)?;
        }
        Ok(())
    }

    pub fn sweep_temps(&self) {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(TEMP_SUFFIX) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    pub fn installed(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let id = name.strip_suffix(ACTIVE_SUFFIX)?.to_owned();
                let artifact = catalogue::artifact(&id)?;
                (file_len(&e.path()) == Some(artifact.size_bytes)).then_some(id)
            })
            .collect();
        ids.sort();
        ids
    }

    pub fn usage(&self) -> Usage {
        let artifacts: Vec<(String, u64)> = self
            .installed()
            .into_iter()
            .filter_map(|id| Some((id.clone(), file_len(&self.active_path(&id))?)))
            .collect();
        let partial_bytes = fs::read_dir(&self.root)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().ends_with(TEMP_SUFFIX))
                    .filter_map(|e| file_len(&e.path()))
                    .sum()
            })
            .unwrap_or(0);
        let total_bytes = artifacts.iter().map(|(_, b)| b).sum::<u64>() + partial_bytes;
        Usage {
            artifacts,
            partial_bytes,
            total_bytes,
        }
    }

    fn read_record<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        fs::read(self.root.join(name))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write_record<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StoreError> {
        fs::create_dir_all(&self.root).map_err(io)?;
        let tmp = self.root.join(format!("{name}.tmp"));
        fs::write(&tmp, serde_json::to_vec(value).unwrap_or_default()).map_err(io)?;
        fs::rename(tmp, self.root.join(name)).map_err(io)
    }

    fn read_last_used(&self) -> BTreeMap<String, i64> {
        self.read_record(LAST_USED_FILE)
    }

    pub fn stamp_used(&self, id: &str, now_ms: i64) -> Result<(), StoreError> {
        let _guard = records();
        let mut map = self.read_last_used();
        map.insert(id.to_owned(), now_ms);
        self.write_record(LAST_USED_FILE, &map)
    }

    fn seed_missing_stamps(
        &self,
        candidates: &[(String, u64)],
        now_ms: i64,
    ) -> BTreeMap<String, i64> {
        let _guard = records();
        let mut used = self.read_last_used();
        let stamped = used.len();
        for (id, _) in candidates {
            used.entry(id.clone()).or_insert(now_ms);
        }
        if used.len() != stamped {
            let _ = self.write_record(LAST_USED_FILE, &used);
        }
        used
    }

    pub fn remember_selection(&self, ids: &[String]) -> Result<(), StoreError> {
        let (tafsirs, translations): (Vec<&TranslationEntry>, Vec<&TranslationEntry>) = ids
            .iter()
            .filter_map(|id| catalogue::translation(id))
            .partition(|t| t.is_tafsir());
        let _guard = records();
        let saved: Selection = self.read_record(SELECTION_FILE);
        let mut next = saved.clone();
        if !translations.is_empty() {
            next.translations = translations.iter().map(|t| t.id.clone()).collect();
        }
        if let Some(tafsir) = tafsirs.first() {
            next.tafsir = Some(tafsir.id.clone());
        }
        if next == saved {
            return Ok(());
        }
        self.write_record(SELECTION_FILE, &next)
    }

    pub fn selected(&self) -> Vec<String> {
        let selection: Selection = self.read_record(SELECTION_FILE);
        selection
            .translations
            .into_iter()
            .chain(selection.tafsir)
            .collect()
    }

    pub fn prune(&self, now_ms: i64, pinned: &[String]) -> Vec<String> {
        let candidates: Vec<(String, u64)> = self
            .usage()
            .artifacts
            .into_iter()
            .filter(|(id, _)| {
                !catalogue::is_bundled(id)
                    && catalogue::artifact(id).is_some_and(|a| a.kind == ArtifactKind::Translation)
            })
            .collect();
        let used = self.seed_missing_stamps(&candidates, now_ms);
        let mut pinned = pinned.to_vec();
        pinned.extend(self.selected());
        let evict = compute_evictions(&candidates, &used, now_ms, &pinned);
        evict
            .into_iter()
            .filter(|id| self.delete(id).is_ok())
            .collect()
    }
}

pub fn compute_evictions(
    candidates: &[(String, u64)],
    last_used: &BTreeMap<String, i64>,
    now_ms: i64,
    pinned: &[String],
) -> Vec<String> {
    let cutoff = now_ms - RETENTION_TTL_MS;
    let mut ranked: Vec<(&str, u64, i64)> = candidates
        .iter()
        .filter(|(id, _)| !pinned.contains(id))
        .map(|(id, size)| (id.as_str(), *size, last_used.get(id).copied().unwrap_or(0)))
        .collect();
    ranked.sort_by_key(|r| r.2);
    let mut total: u64 = ranked.iter().map(|r| r.1).sum();
    let mut evicted = Vec::new();
    for (id, size, used) in &ranked {
        let remaining = ranked.len() - evicted.len();
        if remaining <= RETENTION_CAP_COUNT && total <= RETENTION_CAP_BYTES && *used >= cutoff {
            break;
        }
        evicted.push((*id).to_owned());
        total -= size;
    }
    evicted
}

pub async fn download(
    store: &ArtifactStore,
    transport: &dyn Transport,
    id: &str,
    mut on_progress: impl FnMut(Progress),
) -> Result<PathBuf, StoreError> {
    let Some(mut job) = store.begin(id)? else {
        return store
            .path_for(id)
            .ok_or_else(|| StoreError::Unknown(id.to_owned()));
    };
    on_progress(job.progress());
    while let Some(request) = job.next_request() {
        let response = match transport.send(request).await {
            Ok(r) => r,
            Err(e) => {
                let err = StoreError::Net(e);
                if !err.is_resumable() {
                    store.discard(id);
                }
                return Err(err);
            }
        };
        let chunk = match job.accept(response) {
            Ok(c) => c,
            Err(e) => {
                store.discard(id);
                return Err(e);
            }
        };
        if let Err(e) = store.write_chunk(&job, &chunk) {
            store.discard(id);
            return Err(e);
        }
        on_progress(job.progress());
    }
    store.finish(&job)
}
