use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

use eq_core::{
    clock::{Clock, SystemClock},
    net::Transport,
    quran::{
        catalogue::{self, BUNDLED_IDS},
        meta::meta,
        online::{ApiAvailability, QuranApi, api_serves},
        read::{OpenSources, ReadError, ScopeRead, ServedBy, SourceRead, scope_range},
        store::{ArtifactBase, ArtifactStore, ChunkWrite, Progress, StoreError, Usage},
        types::{ArabicSource, RangeText, SourceRef},
        view::group_range,
    },
    routes::ReaderScope,
};
use futures_channel::oneshot;
use nsh_core::prelude::*;

use crate::services::files;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    Running(Progress),
    Failed { message: String, resumable: bool },
}

struct Shared {
    store: Arc<ArtifactStore>,
    sources: Arc<OpenSources>,
    transport: Rc<dyn Transport>,
    api: QuranApi,
    availability: RefCell<ApiAvailability>,
    seed_pending: RefCell<BTreeMap<String, Vec<oneshot::Sender<()>>>>,
}

impl Shared {
    async fn wait_for_seed(&self, id: &str) {
        let receiver = self.seed_pending.borrow_mut().get_mut(id).map(|waiters| {
            let (sender, receiver) = oneshot::channel();
            waiters.push(sender);
            receiver
        });
        if let Some(receiver) = receiver {
            let _ = receiver.await;
        }
    }

    fn seed_done(&self, id: &str) {
        let waiters = self.seed_pending.borrow_mut().remove(id);
        for waiter in waiters.into_iter().flatten() {
            let _ = waiter.send(());
        }
    }
}

#[derive(Clone, Copy)]
pub struct QuranStore {
    owner: Owner,
    installed: Signal<Vec<String>>,
    downloads: Signal<BTreeMap<String, DownloadStatus>>,
    usage: Signal<Usage>,
    shared: Stored<Rc<Shared>>,
}

fn join_error(e: impl std::fmt::Display) -> String {
    format!("worker: {e}")
}

async fn seed_one(shared: &Shared, id: &'static str) {
    let Some(file) = catalogue::bundled_file(id) else {
        return;
    };
    let store = shared.store.clone();
    let present = blocking(move || store.path_for(id).is_some()).await;
    if !matches!(present, Ok(false)) {
        return;
    }
    let bytes = match files::read_asset(&format!("quran/{file}")).await {
        Ok(bytes) => bytes,
        Err(e) => {
            log::info!("quran seed {id}: no bundled asset ({e})");
            return;
        }
    };
    let store = shared.store.clone();
    match blocking(move || store.seed(id, &bytes)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => log::warn!("quran seed {id}: {e}"),
        Err(e) => log::warn!("quran seed {id}: {}", join_error(e)),
    }
}

impl QuranStore {
    pub fn new(transport: Rc<dyn Transport>, api: QuranApi) -> Self {
        let root = files::quran_dir()
            .unwrap_or_else(|| std::env::temp_dir().join("easyquran").join("quran"));
        let base =
            files::dev_quran_dir().map_or_else(ArtifactBase::default, ArtifactBase::Directory);
        Self::with_root(transport, api, root, base)
    }

    pub fn with_root(
        transport: Rc<dyn Transport>,
        api: QuranApi,
        root: std::path::PathBuf,
        base: ArtifactBase,
    ) -> Self {
        let store = Self {
            owner: Owner::current(),
            installed: signal(Vec::new()),
            downloads: signal(BTreeMap::new()),
            usage: signal(Usage::default()),
            shared: stored(Rc::new(Shared {
                store: Arc::new(ArtifactStore::new(root, base)),
                sources: Arc::new(OpenSources::new()),
                transport,
                api,
                availability: RefCell::new(ApiAvailability::default()),
                seed_pending: RefCell::new(
                    BUNDLED_IDS
                        .iter()
                        .map(|id| ((*id).to_owned(), Vec::new()))
                        .collect(),
                ),
            })),
        };
        store.seed_bundled();
        store
    }

    fn spawn_owned(&self, future: impl std::future::Future<Output = ()> + 'static) {
        self.owner.run(|| {
            spawn(future);
        });
    }

    fn shared(&self) -> Rc<Shared> {
        self.shared.get()
    }

    pub fn installed(&self) -> Vec<String> {
        self.installed.get()
    }

    pub fn is_installed(&self, id: &str) -> bool {
        self.installed.with(|ids| ids.iter().any(|i| i == id))
    }

    pub fn downloads(&self) -> BTreeMap<String, DownloadStatus> {
        self.downloads.get()
    }

    pub fn usage(&self) -> Usage {
        self.usage.get()
    }

    pub fn refresh(&self) {
        let this = *self;
        let shared = self.shared();
        self.spawn_owned(async move {
            let store = shared.store.clone();
            let result = blocking(move || {
                let mut ids = store.installed();
                for a in catalogue::all_artifacts() {
                    if !ids.contains(&a.id) && store.path_for(&a.id).is_some() {
                        ids.push(a.id);
                    }
                }
                (ids, store.usage())
            })
            .await;
            if let Ok((ids, usage)) = result {
                this.installed.set(ids);
                this.usage.set(usage);
            }
        });
    }

    fn seed_bundled(&self) {
        let this = *self;
        let shared = self.shared();
        spawn(async move {
            for id in BUNDLED_IDS {
                seed_one(&shared, id).await;
                shared.seed_done(id);
                this.refresh();
            }
        });
    }

    fn set_status(&self, id: &str, status: Option<DownloadStatus>) {
        self.downloads.update(|map| {
            match status {
                Some(s) => map.insert(id.to_owned(), s),
                None => map.remove(id),
            };
        });
    }

    pub fn download(&self, id: &str) {
        let running = self
            .downloads
            .with_untracked(|m| matches!(m.get(id), Some(DownloadStatus::Running(_))));
        if running {
            return;
        }
        let this = *self;
        let id = id.to_owned();
        self.set_status(
            &id,
            Some(DownloadStatus::Running(Progress {
                loaded: 0,
                total: 0,
            })),
        );
        self.spawn_owned(async move {
            let result = this.run_download(&id).await;
            match result {
                Ok(()) => this.set_status(&id, None),
                Err(e) => this.set_status(
                    &id,
                    Some(DownloadStatus::Failed {
                        resumable: e.is_resumable(),
                        message: e.to_string(),
                    }),
                ),
            }
            this.refresh();
        });
    }

    async fn run_download(&self, id: &str) -> Result<(), StoreError> {
        let shared = self.shared();
        shared.wait_for_seed(id).await;
        let store = shared.store.clone();
        let owned = id.to_owned();
        let job = blocking(move || store.begin(&owned))
            .await
            .map_err(|e| StoreError::Io(join_error(e)))??;
        let Some(mut job) = job else {
            return Ok(());
        };
        self.set_status(id, Some(DownloadStatus::Running(job.progress())));
        let discard = |shared: &Shared| shared.store.discard(id);
        while let Some(request) = job.next_request() {
            let response = match shared.transport.send(request).await {
                Ok(r) => r,
                Err(e) => {
                    let err = StoreError::Net(e);
                    if !err.is_resumable() {
                        discard(&shared);
                    }
                    return Err(err);
                }
            };
            let chunk: ChunkWrite = match job.accept(response) {
                Ok(c) => c,
                Err(e) => {
                    discard(&shared);
                    return Err(e);
                }
            };
            let (store, j) = (shared.store.clone(), job.clone());
            let written = blocking(move || store.write_chunk(&j, &chunk))
                .await
                .map_err(|e| StoreError::Io(join_error(e)))?;
            if let Err(e) = written {
                discard(&shared);
                return Err(e);
            }
            self.set_status(id, Some(DownloadStatus::Running(job.progress())));
        }
        let (store, j) = (shared.store.clone(), job.clone());
        blocking(move || store.finish(&j))
            .await
            .map_err(|e| StoreError::Io(join_error(e)))?
            .map(|_| ())
    }

    pub fn delete(&self, id: &str) {
        if catalogue::is_bundled(id) {
            log::info!("quran delete {id}: ships with the app, kept");
            return;
        }
        let this = *self;
        let shared = self.shared();
        let id = id.to_owned();
        shared.sources.forget(&id);
        self.spawn_owned(async move {
            shared.wait_for_seed(&id).await;
            let store = shared.store.clone();
            let target = id.clone();
            if let Ok(Err(e)) = blocking(move || store.delete(&target)).await {
                log::warn!("quran delete {id}: {e}");
            }
            this.set_status(&id, None);
            this.refresh();
        });
    }

    pub async fn read_source(
        &self,
        source_id: &str,
        from: u32,
        to: u32,
    ) -> Result<(RangeText, ServedBy), ReadError> {
        let shared = self.shared();
        shared.wait_for_seed(source_id).await;
        let (store, sources, id) = (
            shared.store.clone(),
            shared.sources.clone(),
            source_id.to_owned(),
        );
        let local = blocking(move || sources.read_local(&store, meta(), &id, from, to))
            .await
            .map_err(|e| ReadError::NotAvailable(join_error(e)))??;
        if let Some(text) = local {
            return Ok((text, ServedBy::Local));
        }
        let online = match SourceRef::from_id(source_id) {
            SourceRef::Arabic(s) => api_serves(s),
            SourceRef::Translation(_) => catalogue::translation(source_id).is_some(),
        };
        if !online {
            return Err(ReadError::NotAvailable(source_id.to_owned()));
        }
        let now = SystemClock.unix_ms();
        let text = shared
            .api
            .read_range_guarded(
                shared.transport.as_ref(),
                &shared.availability,
                now,
                source_id,
                from,
                to,
                meta(),
            )
            .await?;
        Ok((text, ServedBy::Api))
    }

    pub async fn read_scope(
        &self,
        scope: ReaderScope,
        arabic: ArabicSource,
        translations: Vec<String>,
    ) -> Result<ScopeRead, ReadError> {
        let (from, to) = scope_range(meta(), &scope).ok_or(ReadError::OutOfRange)?;
        let arabic = match self.read_source(arabic.id(), from, to).await {
            Ok((text, by)) => group_range(&text.ayahs, &text.normalizations, meta())
                .map(|groups| (groups, by))
                .map_err(ReadError::NotAvailable),
            Err(e) => Err(e),
        };
        let mut lanes = Vec::with_capacity(translations.len());
        for id in translations {
            let result = self.read_source(&id, from, to).await;
            lanes.push(SourceRead {
                source_id: id,
                result,
            });
        }
        Ok(ScopeRead {
            from,
            to,
            arabic,
            translations: lanes,
        })
    }
}
