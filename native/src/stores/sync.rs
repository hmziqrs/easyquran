use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use eq_core::{
    clock::SystemClock,
    store::{AppStore, SignInReport, StoreError},
    sync::{
        SyncDomain,
        engine::{
            self, FlushOptions, PollInput, RoundStatus, StoreFuture, StoreJob, StoreRunner,
            SyncEngine, store_counts,
        },
        ids::OsRandom,
        round_status::ClientInfo,
        transport::SyncPost,
    },
};
use nsh_core::{platform::Lifecycle, prelude::*};
use serde_json::Value;

const POLL_TICK: Duration = Duration::from_secs(5);
const EDIT_FLUSH_DELAY: Duration = Duration::from_secs(2);
const SESSION_FLUSH_DELAY: Duration = Duration::from_secs(4);
const DB_FOLDER: &str = "sync";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Bookmarks,
    Sessions,
    Preferences,
    Goals,
    Home,
}

impl Area {
    const ALL: [Area; 5] = [
        Area::Bookmarks,
        Area::Sessions,
        Area::Preferences,
        Area::Goals,
        Area::Home,
    ];

    fn index(self) -> usize {
        match self {
            Area::Bookmarks => 0,
            Area::Sessions => 1,
            Area::Preferences => 2,
            Area::Goals => 3,
            Area::Home => 4,
        }
    }

    fn domain(self) -> SyncDomain {
        match self {
            Area::Bookmarks => SyncDomain::Bookmarks,
            Area::Sessions => SyncDomain::Sessions,
            Area::Preferences | Area::Goals | Area::Home => SyncDomain::Preferences,
        }
    }
}

type Db = Arc<Mutex<AppStore>>;

struct Shared {
    db: Option<Db>,
    engine: Rc<RefCell<SyncEngine>>,
    post: Option<Rc<dyn SyncPost>>,
    online: bool,
    scheduled: Vec<(SyncDomain, Spawned<()>)>,
    last_phase: Option<Lifecycle>,
    account_queue: VecDeque<AccountJob>,
    account_busy: bool,
}

type AccountJob = Box<dyn FnOnce(Box<dyn FnOnce()>)>;

fn caller_live(caller: Owner) -> bool {
    caller == Owner::detached() || caller.is_live()
}

fn superseded() -> std::rc::Rc<std::cell::Cell<bool>> {
    let gone = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = gone.clone();
    cleanup(move || flag.set(true));
    gone
}

fn deliver<T>(caller: Owner, gone: &std::cell::Cell<bool>, then: impl FnOnce(T), out: T) {
    if !gone.get() && caller_live(caller) {
        caller.run(|| then(out));
    }
}

struct BlockingRunner(Db);

fn lock_and_run<T>(db: &Db, job: StoreJob<T>) -> Result<T, StoreError> {
    let mut guard = db
        .lock()
        .map_err(|_| StoreError::Unavailable("store lock poisoned".into()))?;
    Ok(job(&mut guard))
}

impl StoreRunner for BlockingRunner {
    fn run<T: Send + 'static>(&self, job: StoreJob<T>) -> StoreFuture<'_, Result<T, StoreError>> {
        let db = self.0.clone();
        Box::pin(run_job(db, job))
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn run_job<T: Send + 'static>(db: Db, job: StoreJob<T>) -> Result<T, StoreError> {
    blocking(move || lock_and_run(&db, job))
        .await
        .map_err(|e| StoreError::Unavailable(e.to_string()))?
}

#[cfg(target_arch = "wasm32")]
async fn run_job<T: Send + 'static>(db: Db, job: StoreJob<T>) -> Result<T, StoreError> {
    lock_and_run(&db, job)
}

fn now_ms() -> i64 {
    nsh_core::time::unix_ms() as i64
}

fn jitter() -> f64 {
    (nsh_core::time::unix_ms().fract() * 997.0).fract()
}

#[derive(Clone, Copy)]
pub struct SyncStore {
    status: Signal<RoundStatus>,
    versions: [Signal<u64>; 5],
    settings_inbox: Signal<Vec<(String, Value)>>,
    capture_due: Signal<u64>,
    open_error: Signal<Option<String>>,
    ready: Signal<bool>,
    shared: Stored<Shared>,
    owner: Owner,
}

impl SyncStore {
    pub fn new(client: ClientInfo) -> Self {
        Self {
            owner: Owner::current(),
            status: signal(RoundStatus::default()),
            versions: [signal(0), signal(0), signal(0), signal(0), signal(0)],
            settings_inbox: signal(Vec::new()),
            capture_due: signal(0),
            open_error: signal(None),
            ready: signal(false),
            shared: stored(Shared {
                db: None,
                engine: Rc::new(RefCell::new(SyncEngine::new(client))),
                post: None,
                online: true,
                scheduled: Vec::new(),
                last_phase: None,
                account_queue: VecDeque::new(),
                account_busy: false,
            }),
        }
    }

    pub fn open(self) {
        self.open_at(data_dir().map(|d| d.join(DB_FOLDER)));
    }

    pub fn open_at(self, dir: Option<PathBuf>) {
        let this = self;
        self.spawn_owned(async move {
            match open_db(dir).await {
                Ok(store) => {
                    this.shared
                        .with(|s| s.db = Some(Arc::new(Mutex::new(store))));
                    this.ready.set(true);
                    this.bump_all();
                    this.refresh_status();
                }
                Err(err) => this.open_error.set(Some(err.to_string())),
            }
        });
    }

    pub fn set_transport(self, post: Rc<dyn SyncPost>) {
        self.shared.with(|s| s.post = Some(post));
    }

    pub fn start(self) {
        self.owner.run(|| self.start_owned());
    }

    fn start_owned(self) {
        set_interval(POLL_TICK, move || self.poll());
        effect(move || {
            let phase = lifecycle();
            let previous = self.shared.with(|s| s.last_phase.replace(phase));
            let resumed =
                phase == Lifecycle::Active && previous.is_some_and(|p| p != Lifecycle::Active);
            if resumed {
                untracked(|| self.kick());
            }
        });
    }

    pub fn status(self) -> RoundStatus {
        self.status.get()
    }

    pub fn version(self, area: Area) -> u64 {
        self.versions[area.index()].get()
    }

    pub fn ready(self) -> bool {
        self.ready.get()
    }

    pub fn open_error(self) -> Option<String> {
        self.open_error.get()
    }

    pub fn settings_inbox(self) -> Vec<(String, Value)> {
        self.settings_inbox.get()
    }

    pub fn take_settings(self) -> Vec<(String, Value)> {
        let taken = self.settings_inbox.get_untracked();
        if !taken.is_empty() {
            self.settings_inbox.set(Vec::new());
        }
        taken
    }

    pub fn capture_due(self) -> u64 {
        self.capture_due.get()
    }

    fn db(self) -> Option<Db> {
        self.shared.with(|s| s.db.clone())
    }

    fn spawn_owned(self, future: impl std::future::Future<Output = ()> + 'static) {
        self.owner.run(|| {
            spawn(future);
        });
    }

    fn spawn_job<T: Send + 'static>(
        self,
        job: impl FnOnce(&mut AppStore) -> Result<T, StoreError> + Send + 'static,
        done: impl FnOnce(Result<T, StoreError>) + 'static,
    ) {
        let Some(db) = self.db() else {
            done(Err(StoreError::Unavailable("store not open".into())));
            return;
        };
        self.spawn_owned(async move {
            let out = run_job(db, Box::new(job)).await.and_then(|r| r);
            done(out);
        });
    }

    pub fn run<T: Send + 'static>(
        self,
        job: impl FnOnce(&mut AppStore) -> Result<T, StoreError> + Send + 'static,
        then: impl FnOnce(Result<T, StoreError>) + 'static,
    ) {
        let caller = Owner::current();
        let gone = superseded();
        self.spawn_job(job, move |out| deliver(caller, &gone, then, out));
    }

    pub fn write<T: Send + 'static>(
        self,
        area: Area,
        job: impl FnOnce(&mut AppStore) -> Result<T, StoreError> + Send + 'static,
        then: impl FnOnce(Result<T, StoreError>) + 'static,
    ) {
        let caller = Owner::current();
        let gone = superseded();
        self.spawn_job(job, move |out| {
            self.bump(area);
            self.refresh_status();
            if out.is_ok() {
                self.schedule_flush(area.domain());
            }
            deliver(caller, &gone, then, out);
        });
    }

    fn account_job(self, start: impl FnOnce(Box<dyn FnOnce()>) + 'static) {
        let idle = self.shared.with(|s| {
            s.account_queue.push_back(Box::new(start));
            !std::mem::replace(&mut s.account_busy, true)
        });
        if idle {
            self.next_account_job();
        }
    }

    fn next_account_job(self) {
        let next = self.shared.with(|s| {
            let next = s.account_queue.pop_front();
            s.account_busy = next.is_some();
            next
        });
        if let Some(start) = next {
            start(Box::new(move || self.next_account_job()));
        }
    }

    pub fn sign_in(
        self,
        user_id: i64,
        device_id: String,
        then: impl FnOnce(Result<SignInReport, StoreError>) + 'static,
    ) {
        let caller = Owner::current();
        self.account_job(move |done| {
            self.shared
                .with(|s| s.engine.borrow_mut().reset_for_account());
            self.spawn_job(
                move |store| store.sign_in(user_id, &device_id),
                move |out| {
                    self.bump_all();
                    self.kick();
                    done();
                    deliver(caller, &std::cell::Cell::new(false), then, out);
                },
            );
        });
    }

    pub fn sign_out(self) {
        self.cancel_scheduled();
        self.account_job(move |done| {
            self.cancel_scheduled();
            self.shared
                .with(|s| s.engine.borrow_mut().reset_for_account());
            self.spawn_job(
                |store| {
                    store.sign_out();
                    Ok(())
                },
                move |_| {
                    self.bump_all();
                    self.refresh_status();
                    done();
                },
            );
        });
    }

    pub fn purge(self, user_id: i64) {
        self.cancel_scheduled();
        self.account_job(move |done| {
            self.cancel_scheduled();
            self.spawn_job(
                move |store| store.purge_account(user_id),
                move |_| {
                    self.bump_all();
                    self.refresh_status();
                    done();
                },
            );
        });
    }

    pub fn kick(self) {
        self.flush(None);
    }

    pub fn kick_domain(self, domain: SyncDomain) {
        self.flush(Some(domain));
    }

    pub fn set_online(self, online: bool) {
        let was = self
            .shared
            .with(|s| std::mem::replace(&mut s.online, online));
        if online && !was {
            self.shared.with(|s| s.engine.borrow_mut().note_online());
            self.kick();
        }
    }

    pub fn clear_session_lost(self) {
        self.shared
            .with(|s| s.engine.borrow_mut().clear_session_lost());
        self.refresh_status();
    }

    fn poll(self) {
        let (engine, online) = self.shared.with(|s| (s.engine.clone(), s.online));
        let input = PollInput {
            now: now_ms(),
            focused: lifecycle() == Lifecycle::Active,
            online,
            signed_in: self.status.get_untracked().signed_in,
        };
        if engine::should_run(&engine.borrow(), input).is_some() {
            self.kick();
        }
    }

    fn schedule_flush(self, domain: SyncDomain) {
        let delay = match domain {
            SyncDomain::Sessions => SESSION_FLUSH_DELAY,
            _ => EDIT_FLUSH_DELAY,
        };
        let task = self
            .owner
            .run(|| set_timeout(delay, move || self.kick_domain(domain)));
        let previous = self.shared.with(|s| {
            let at = s.scheduled.iter().position(|(d, _)| *d == domain);
            let old = at.map(|i| s.scheduled.remove(i).1);
            s.scheduled.push((domain, task));
            old
        });
        if let Some(old) = previous {
            old.cancel();
        }
    }

    fn cancel_scheduled(self) {
        let tasks = self.shared.with(|s| std::mem::take(&mut s.scheduled));
        for (_, task) in tasks {
            task.cancel();
        }
    }

    fn flush(self, only: Option<SyncDomain>) {
        let (db, engine, post, online) = self
            .shared
            .with(|s| (s.db.clone(), s.engine.clone(), s.post.clone(), s.online));
        let (Some(db), Some(post)) = (db, post) else {
            return;
        };
        self.spawn_owned(async move {
            let runner = BlockingRunner(db);
            let now = now_ms;
            let report = engine::flush(
                &engine,
                &runner,
                &*post,
                FlushOptions {
                    now: &now,
                    online,
                    jitter: jitter(),
                    only,
                },
            )
            .await;
            if report.coalesced {
                return;
            }
            if !report.settings.is_empty() {
                self.settings_inbox
                    .update(|inbox| inbox.extend(report.settings.iter().cloned()));
            }
            if report.capture_settings {
                self.capture_due.update(|n| *n += 1);
            }
            self.bump_all();
            self.refresh_status();
        });
    }

    fn bump(self, area: Area) {
        self.versions[area.index()].update(|v| *v += 1);
    }

    fn bump_all(self) {
        for area in Area::ALL {
            self.bump(area);
        }
    }

    fn refresh_status(self) {
        let engine = self.shared.with(|s| s.engine.clone());
        self.spawn_job(
            |store| store_counts(store),
            move |counts| {
                let counts = counts.unwrap_or_default();
                self.status.set(engine.borrow().status(counts, now_ms()));
            },
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn open_db(dir: Option<PathBuf>) -> Result<AppStore, StoreError> {
    blocking(move || open_now(dir))
        .await
        .map_err(|e| StoreError::Unavailable(e.to_string()))?
}

#[cfg(target_arch = "wasm32")]
async fn open_db(dir: Option<PathBuf>) -> Result<AppStore, StoreError> {
    open_now(dir)
}

fn open_now(dir: Option<PathBuf>) -> Result<AppStore, StoreError> {
    match dir {
        Some(dir) => AppStore::open(dir, Box::new(SystemClock), Box::new(OsRandom::default())),
        None => AppStore::open_in_memory(Box::new(SystemClock), Box::new(OsRandom::default())),
    }
}

pub fn provide(store: SyncStore) {
    provide_context(store);
}

pub fn sync_store() -> Option<SyncStore> {
    use_context::<SyncStore>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn ClosingWriter() -> impl IntoElement {
        let sync = SyncStore::new(ClientInfo::default());
        sync.open_at(None);
        let shown = signal(true);
        let then_ran = signal(false);
        view()
            .child(when(
                move || shown.get(),
                move || {
                    crate::ui::button::button("Save", move || {
                        shown.set(false);
                        sync.write(
                            Area::Bookmarks,
                            |store| Ok(store.new_id()),
                            move |_| {
                                then_ran.set(true);
                            },
                        );
                    })
                },
            ))
            .child(text(move || {
                format!(
                    "ready:{} v:{} then:{}",
                    sync.ready(),
                    sync.version(Area::Bookmarks),
                    then_ran.get()
                )
            }))
    }

    #[test]
    fn a_write_outlives_the_view_that_made_it() -> Result<(), String> {
        let mut app = Headless::start(EngineConfig::new(Root::of::<ClosingWriter>()))
            .map_err(|e| e.to_string())?;
        app.wait_for("text:ready:true v:1 then:false")?;
        app.press("role:button[Save]")?;
        app.wait_for("text:ready:true v:2 then:false")?;
        Ok(())
    }
}
