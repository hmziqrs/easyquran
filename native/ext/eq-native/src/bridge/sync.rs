use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use eq_core::{
    api::{ApiClient, AuthPhase, types::UserProfile},
    clock::SystemClock,
    device::{identity::device_id_for, register::ensure_device_registered},
    home::{
        AppCatalog,
        daily_ayah::{daily_verse, ms_until_utc_midnight, utc_date_key},
        snippets::{Snippet, SnippetKind, snippet_for_slug, snippets},
    },
    kv::KeyValue,
    store::{
        AppStore, SignInReport, StoreError,
        bookmarks::{self, Bookmark, BookmarkFolder, DeletedFolder, ToggleResult},
        goals, home, notes,
        preferences::{self, ReadingBookmark},
        sessions::{self, EntryIntent, HistoryClear, ReaderTarget, ReadingThread},
    },
    sync::{
        SyncDomain,
        engine::{
            self, FlushOptions, PollInput, StoreFuture, StoreJob, StoreRunner, SyncEngine,
            should_run, store_counts,
        },
        ids::OsRandom,
        round_status::ClientInfo,
    },
};
use futures_channel::oneshot;
use nsh_core::{JsonValue, element::timer, prelude::*};
use serde_json::{Map, json};

use super::{
    auth::EqAuth,
    common::{BridgeKv, err, now_ms, off_thread},
};
use crate::services::{auth::device_env, consent::ConsentStore};

type Db = Arc<Mutex<AppStore>>;

const EDIT_FLUSH_DELAY: Duration = Duration::from_secs(2);
const SESSION_FLUSH_DELAY: Duration = Duration::from_secs(4);
const POLL_TICK: Duration = Duration::from_secs(5);
const REVOKE_RETRY_MS: i64 = 60_000;
const LOCAL_OWNER: &str = "local";

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct EnterTarget {
    pub scope: String,
    pub surah: i64,
    pub ayah: i64,
    #[prop(default)]
    pub exact: bool,
    pub bound_end: Option<String>,
    pub source_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct EnterIntent {
    pub origin: String,
    pub reference: Option<String>,
    pub scope: Option<String>,
    pub bound_end: Option<String>,
    #[prop(default)]
    pub exact: bool,
    pub thread_id: Option<String>,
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
        Box::pin(async move {
            off_thread(move || lock_and_run(&db, job))
                .await
                .map_err(StoreError::Unavailable)?
        })
    }
}

type Owned<T> = Option<(Option<i64>, T)>;

#[derive(Default)]
struct Undo {
    folder: Owned<DeletedFolder>,
    bookmarks: Owned<Vec<Bookmark>>,
    history: Owned<HistoryClear>,
    reading_bookmark: Owned<Option<ReadingBookmark>>,
}

struct Shared {
    db: RefCell<Option<Db>>,
    engine: RefCell<Rc<RefCell<SyncEngine>>>,
    post: RefCell<Option<Rc<ApiClient>>>,
    online: Cell<bool>,
    scheduled: RefCell<HashSet<SyncDomain>>,
    account_tail: RefCell<Option<oneshot::Receiver<()>>>,
    undo: RefCell<Undo>,
    owner: RefCell<String>,
    wanted: RefCell<Option<Option<UserProfile>>>,
    bound: Cell<Option<Option<i64>>>,
    early_notes: RefCell<HashSet<String>>,
    early_settings: RefCell<Vec<(String, JsonValue)>>,
    registering: Cell<bool>,
    revoking: Cell<bool>,
    revoke_after: Cell<i64>,
    listener: RefCell<Option<Callback<JsonValue>>>,
}

fn fresh_engine() -> Rc<RefCell<SyncEngine>> {
    Rc::new(RefCell::new(SyncEngine::new(ClientInfo::default())))
}

fn engine_of(shared: &Shared) -> Rc<RefCell<SyncEngine>> {
    shared.engine.borrow().clone()
}

fn notify(shared: &Shared, change: JsonValue) {
    if let Some(listener) = shared.listener.borrow().as_ref() {
        listener.post(change);
    }
}

fn db_of(shared: &Shared) -> Result<Db, String> {
    shared
        .db
        .borrow()
        .clone()
        .ok_or_else(|| "store not open".to_owned())
}

async fn run<T: Send + 'static>(
    shared: &Shared,
    job: impl FnOnce(&mut AppStore) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, String> {
    let db = db_of(shared)?;
    off_thread(move || lock_and_run(&db, Box::new(job)).and_then(|r| r))
        .await?
        .map_err(err)
}

fn domain_of(name: &str) -> Option<SyncDomain> {
    match name {
        "bookmarks" => Some(SyncDomain::Bookmarks),
        "sessions" => Some(SyncDomain::Sessions),
        "preferences" => Some(SyncDomain::Preferences),
        _ => None,
    }
}

fn jitter() -> f64 {
    (nsh_core::time::unix_ms().fract() * 997.0).fract()
}

async fn flush_now(shared: Rc<Shared>, only: Option<SyncDomain>) -> JsonValue {
    let (Ok(db), Some(post)) = (db_of(&shared), shared.post.borrow().clone()) else {
        return json!({ "skipped": true });
    };
    let runner = BlockingRunner(db);
    let now = now_ms;
    let engine = engine_of(&shared);
    let report = engine::flush(
        &engine,
        &runner,
        &*post,
        FlushOptions {
            now: &now,
            online: shared.online.get(),
            jitter: jitter(),
            only,
        },
    )
    .await;
    let settings: Map<String, JsonValue> = report.settings.into_iter().collect();
    if !settings.is_empty() {
        notify(&shared, json!({ "kind": "settings", "settings": settings }));
    }
    if report.changed {
        notify(&shared, json!({ "kind": "synced" }));
    }
    json!({
        "coalesced": report.coalesced,
        "settings": settings,
        "captureSettings": report.capture_settings,
    })
}

fn schedule_flush(shared: &Rc<Shared>, domain: SyncDomain) {
    if !shared.scheduled.borrow_mut().insert(domain) {
        return;
    }
    let delay = match domain {
        SyncDomain::Sessions => SESSION_FLUSH_DELAY,
        _ => EDIT_FLUSH_DELAY,
    };
    let task_shared = shared.clone();
    // why: writes must flush even after the view that started them is gone, so the timer runs under no view owner.
    Owner::detached().run(|| {
        spawn(async move {
            timer(delay).await;
            task_shared.scheduled.borrow_mut().remove(&domain);
            let _ = flush_now(task_shared, Some(domain)).await;
        });
    });
}

fn revoke_signed_out(shared: &Rc<Shared>) {
    let Some(client) = shared.post.borrow().clone() else {
        return;
    };
    if !shared.online.get()
        || now_ms() < shared.revoke_after.get()
        || !client.has_pending_revocations()
        || shared.revoking.replace(true)
    {
        return;
    }
    let task_shared = shared.clone();
    Owner::detached().run(|| {
        spawn(async move {
            if !client.revoke_pending_sessions().await {
                task_shared.revoke_after.set(now_ms() + REVOKE_RETRY_MS);
            }
            task_shared.revoking.set(false);
        });
    });
}

async fn poll(shared: &Rc<Shared>) {
    let state = lifecycle().name();
    if state == "background" {
        return;
    }
    revoke_signed_out(shared);
    let due = should_run(
        &engine_of(shared).borrow(),
        PollInput {
            now: now_ms(),
            focused: state == "active",
            online: shared.online.get(),
            signed_in: shared.bound.get().flatten().is_some(),
        },
    );
    if due.is_some() {
        let _ = flush_now(shared.clone(), None).await;
    }
}

fn start_polling(shared: &Rc<Shared>) {
    let task_shared = shared.clone();
    Owner::detached().run(|| {
        spawn(async move {
            loop {
                timer(POLL_TICK).await;
                poll(&task_shared).await;
            }
        });
    });
}

fn kick(shared: &Rc<Shared>) {
    let task_shared = shared.clone();
    Owner::detached().run(|| {
        spawn(async move {
            let _ = flush_now(task_shared, None).await;
        });
    });
}

async fn write<T: Send + 'static>(
    shared: &Rc<Shared>,
    domain: SyncDomain,
    job: impl FnOnce(&mut AppStore) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, String> {
    let out = run(shared, job).await?;
    schedule_flush(shared, domain);
    Ok(out)
}

async fn account_turn(shared: &Shared) -> oneshot::Sender<()> {
    let (tx, rx) = oneshot::channel();
    let previous = shared.account_tail.borrow_mut().replace(rx);
    if let Some(previous) = previous {
        let _ = previous.await;
    }
    tx
}

fn move_early_notes(shared: &Shared, account: Option<i64>) {
    let keys = std::mem::take(&mut *shared.early_notes.borrow_mut());
    let Some(user_id) = account else {
        return;
    };
    if keys.is_empty() {
        return;
    }
    let owner = user_id.to_string();
    let mut guest = notes_envelope(LOCAL_OWNER);
    let mut mine = notes_envelope(&owner);
    notes::adopt(&mut mine, &mut guest, &keys);
    let saved = save_envelope(&owner, &mine).and_then(|()| save_envelope(LOCAL_OWNER, &guest));
    if let Err(e) = saved {
        log::warn!("notes written during sign-in not moved: {e}");
    }
}

fn adopt_binding(shared: &Shared, account: Option<i64>) {
    let before = shared.bound.replace(Some(account));
    if before.is_none() {
        move_early_notes(shared, account);
        shared.early_settings.borrow_mut().clear();
    }
    if before.flatten() == account {
        return;
    }
    *shared.engine.borrow_mut() = fresh_engine();
    *shared.undo.borrow_mut() = Undo::default();
    *shared.owner.borrow_mut() =
        account.map_or_else(|| LOCAL_OWNER.to_owned(), |id| id.to_string());
    notify(shared, json!({ "kind": "account", "userId": account }));
}

async fn switch_to(shared: &Shared, target: Option<(i64, String)>) -> Result<SignInReport, String> {
    let account = target.as_ref().map(|(id, _)| *id);
    let early = match (shared.bound.get(), account) {
        (None, Some(_)) => shared.early_settings.borrow().clone(),
        _ => Vec::new(),
    };
    // why: a launch restoring the same session is not a sign-in, and this device's choices are already applied.
    let signing_in = account.is_some() && shared.bound.get().is_some_and(|was| was != account);
    let (report, held) = run(shared, move |store| {
        let report = match target {
            _ if store.account_id() == account => SignInReport::default(),
            Some((user_id, device_id)) => store.sign_in(user_id, &device_id)?,
            None => {
                store.sign_out();
                SignInReport::default()
            }
        };
        if report.future_schema {
            return Ok((report, Vec::new()));
        }
        for (key, value) in early {
            preferences::set(store, &key, value)?;
        }
        let held = match signing_in {
            true => preferences::held_settings(store)?,
            false => Vec::new(),
        };
        Ok((report, held))
    })
    .await?;
    adopt_binding(shared, account);
    if !held.is_empty() {
        let settings: Map<String, JsonValue> = held.into_iter().collect();
        notify(shared, json!({ "kind": "settings", "settings": settings }));
    }
    Ok(report)
}

fn reconcile(shared: &Rc<Shared>) {
    let task_shared = shared.clone();
    Owner::detached().run(|| {
        spawn(async move {
            let turn = account_turn(&task_shared).await;
            let wanted = task_shared.wanted.borrow().clone();
            if let Some(wanted) = wanted
                && task_shared.db.borrow().is_some()
            {
                let target = wanted.map(|user| {
                    let device_id = device_id_for(&BridgeKv, user.id, user.is_minor);
                    (i64::from(user.id), device_id)
                });
                match switch_to(&task_shared, target).await {
                    Ok(_) => kick(&task_shared),
                    Err(e) => log::warn!("account binding failed: {e}"),
                }
            }
            let _ = turn.send(());
        });
    });
}

fn register_device(shared: &Rc<Shared>) {
    if shared.registering.replace(true) {
        return;
    }
    let task_shared = shared.clone();
    Owner::detached().run(|| {
        spawn(async move {
            let mut tried = None;
            loop {
                let user = task_shared.wanted.borrow().clone().flatten();
                let client = task_shared.post.borrow().clone();
                let (Some(user), Some(client)) = (user, client) else {
                    break;
                };
                if tried.replace(user.id) == Some(user.id) {
                    break;
                }
                let Ok(env) = off_thread(device_env).await else {
                    break;
                };
                if let Err(e) =
                    ensure_device_registered(&client, &BridgeKv, &SystemClock, &env, &user, None)
                        .await
                {
                    log::warn!("device registration failed: {e}");
                }
            }
            task_shared.registering.set(false);
        });
    });
}

fn follow_auth(shared: &Rc<Shared>, phase: &AuthPhase) {
    if matches!(phase, AuthPhase::Unknown) {
        return;
    }
    let user = phase.user().cloned();
    let consent = ConsentStore::get();
    consent.set_minor_account(user.as_ref().is_some_and(|u| u.is_minor));
    consent.mark_auth_resolved();
    let signed_in = user.is_some();
    *shared.wanted.borrow_mut() = Some(user);
    reconcile(shared);
    if signed_in {
        register_device(shared);
    }
}

fn folder_json(f: &BookmarkFolder) -> JsonValue {
    json!({
        "id": f.id,
        "name": f.name,
        "isDefault": f.is_default,
        "position": f.position,
        "createdAt": f.created_at,
        "updatedAt": f.updated_at,
        "dirty": f.dirty,
        "rejected": f.rejected,
    })
}

fn bookmark_json(b: &Bookmark) -> JsonValue {
    json!({
        "id": b.id,
        "folderId": b.folder_id,
        "surah": b.surah,
        "ayah": b.ayah,
        "endSurah": b.end_surah,
        "endAyah": b.end_ayah,
        "sourceId": b.source_id,
        "createdAt": b.created_at,
        "updatedAt": b.updated_at,
        "dirty": b.dirty,
        "rejected": b.rejected,
    })
}

fn thread_json(t: &ReadingThread) -> JsonValue {
    json!({
        "id": t.id,
        "origin": t.origin,
        "originRef": t.origin_ref,
        "scope": t.scope,
        "boundEnd": t.bound_end,
        "surah": t.surah,
        "ayah": t.ayah,
        "localPage": t.local_page,
        "ratio": t.ratio,
        "sourceId": t.source_id,
        "device": t.device.as_str(),
        "startedAt": t.started_at,
        "updatedAt": t.updated_at,
        "endedAt": t.ended_at,
        "endReason": t.end_reason,
        "state": t.state,
        "deviceId": t.device_id,
        "deviceName": t.device_name,
        "dirty": t.dirty,
        "rejected": t.rejected,
    })
}

fn threads_json(list: &[ReadingThread]) -> JsonValue {
    JsonValue::Array(list.iter().map(thread_json).collect())
}

fn reading_bookmark_json(b: &ReadingBookmark) -> JsonValue {
    json!({ "surah": b.surah, "ayah": b.ayah, "sourceId": b.source_id, "setAt": b.set_at })
}

fn snippet_kind(kind: SnippetKind) -> &'static str {
    match kind {
        SnippetKind::Essential => "essential",
        SnippetKind::Azkar => "azkar",
        SnippetKind::Dua => "dua",
    }
}

fn snippet_json(s: &Snippet) -> JsonValue {
    json!({
        "slug": s.slug,
        "kind": snippet_kind(s.kind),
        "title": { "en": s.title.en, "ar": s.title.ar },
        "description": { "en": s.description.en, "ar": s.description.ar },
        "refs": s.refs.iter().map(|r| json!({ "surah": r.surah, "ayahStart": r.ayah_start, "ayahEnd": r.ayah_end })).collect::<Vec<_>>(),
    })
}

fn notes_key(owner: &str) -> String {
    format!("easyquran.notes.{owner}")
}

fn parse_envelope(raw: &str) -> Option<JsonValue> {
    serde_json::from_str::<JsonValue>(raw)
        .ok()
        .filter(JsonValue::is_object)
}

fn notes_envelope(owner: &str) -> JsonValue {
    BridgeKv
        .get(&notes_key(owner))
        .and_then(|raw| parse_envelope(&raw))
        .unwrap_or_else(|| json!({ "v": 1, "notes": {}, "meta": {} }))
}

fn kept_notes_prefix(owner: &str) -> String {
    format!("{}.corrupt-", notes_key(owner))
}

fn save_envelope(owner: &str, envelope: &JsonValue) -> Result<(), String> {
    let key = notes_key(owner);
    if let Some(raw) = BridgeKv.get(&key)
        && parse_envelope(&raw).is_none()
    {
        let kept = format!("{}{}", kept_notes_prefix(owner), now_ms());
        BridgeKv.set(&kept, &raw).map_err(err)?;
    }
    BridgeKv.set(&key, &envelope.to_string()).map_err(err)
}

fn erase_notes(owner: &str) {
    let prefix = kept_notes_prefix(owner);
    for key in BridgeKv.keys() {
        if key == notes_key(owner) || key.starts_with(&prefix) {
            BridgeKv.remove(&key);
        }
    }
    crate::services::storage::kv_erase_set_aside();
}

fn section<'a>(envelope: &'a mut JsonValue, name: &str) -> Option<&'a mut Map<String, JsonValue>> {
    let root = envelope.as_object_mut()?;
    let entry = root.entry(name).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    entry.as_object_mut()
}

#[class]
pub struct EqSync {
    shared: Rc<Shared>,
}

#[class]
impl EqSync {
    pub fn new() -> Self {
        Self {
            shared: Rc::new(Shared {
                db: RefCell::new(None),
                engine: RefCell::new(fresh_engine()),
                post: RefCell::new(None),
                online: Cell::new(true),
                scheduled: RefCell::new(HashSet::new()),
                account_tail: RefCell::new(None),
                undo: RefCell::new(Undo::default()),
                owner: RefCell::new(LOCAL_OWNER.to_owned()),
                wanted: RefCell::new(None),
                bound: Cell::new(None),
                early_notes: RefCell::new(HashSet::new()),
                early_settings: RefCell::new(Vec::new()),
                registering: Cell::new(false),
                revoking: Cell::new(false),
                revoke_after: Cell::new(0),
                listener: RefCell::new(None),
            }),
        }
    }

    pub fn attach(&self, auth: &EqAuth) {
        *self.shared.post.borrow_mut() = Some(auth.client.clone());
        let shared = self.shared.clone();
        auth.machine
            .subscribe(move |phase| follow_auth(&shared, phase));
    }

    pub fn on_change(&self, #[args(change)] listener: Callback<JsonValue>) {
        *self.shared.listener.borrow_mut() = Some(listener);
    }

    pub async fn set_online(this: Instance<Self>, online: bool) {
        let shared = this.with(|s| s.shared.clone());
        let was = shared.online.replace(online);
        if online && !was {
            shared.revoke_after.set(0);
            revoke_signed_out(&shared);
            engine_of(&shared).borrow_mut().note_online();
            register_device(&shared);
            kick(&shared);
        }
    }

    pub fn clear_session_lost(&self) {
        engine_of(&self.shared).borrow_mut().clear_session_lost();
    }

    #[getter]
    pub fn ready(&self) -> bool {
        self.shared.db.borrow().is_some()
    }

    pub async fn open(this: Instance<Self>, in_memory: Option<bool>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        // why: spawning panics in a synchronous class method such as attach, which has no reactive runtime.
        if shared.db.borrow().is_none() {
            start_polling(&shared);
        }
        let dir = match in_memory.unwrap_or(false) {
            true => None,
            false => nsh_core::data_dir().map(|d| d.join("sync")),
        };
        let store = off_thread(move || match dir {
            Some(dir) => AppStore::open(dir, Box::new(SystemClock), Box::new(OsRandom::default())),
            None => AppStore::open_in_memory(Box::new(SystemClock), Box::new(OsRandom::default())),
        })
        .await?
        .map_err(err)?;
        *shared.db.borrow_mut() = Some(Arc::new(Mutex::new(store)));
        reconcile(&shared);
        Ok(())
    }

    pub async fn status(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let counts = run(&shared, |store| store_counts(store))
            .await
            .unwrap_or_default();
        let s = engine_of(&shared).borrow().status(counts, now_ms());
        Ok(json!({
            "phase": format!("{:?}", s.phase).to_lowercase(),
            "pending": s.pending,
            "rejected": s.rejected,
            "capped": s.capped,
            "lastSyncAt": s.last_sync_at,
            "lastError": s.last_error,
            "degraded": s.degraded,
            "updateRequired": s.update_required,
            "sessionLost": s.session_lost,
            "heldUntil": s.held_until,
            "signedIn": s.signed_in,
        }))
    }

    pub async fn flush(this: Instance<Self>, domain: Option<String>) -> JsonValue {
        let shared = this.with(|s| s.shared.clone());
        flush_now(shared, domain.as_deref().and_then(domain_of)).await
    }

    pub async fn account_id(this: Instance<Self>) -> Result<Option<i64>, String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, |store| Ok(store.account_id())).await
    }

    pub async fn sign_in(
        this: Instance<Self>,
        user_id: i64,
        device_id: String,
    ) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let turn = account_turn(&shared).await;
        let report = switch_to(&shared, Some((user_id, device_id))).await;
        let _ = turn.send(());
        let report = report?;
        kick(&shared);
        Ok(json!({
            "absorbedBookmarks": report.absorbed_bookmarks,
            "absorbedThreads": report.absorbed_threads,
            "futureSchema": report.future_schema,
        }))
    }

    pub async fn sign_out(this: Instance<Self>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let turn = account_turn(&shared).await;
        let out = switch_to(&shared, None).await;
        let _ = turn.send(());
        out.map(|_| ())
    }

    pub async fn purge(this: Instance<Self>, user_id: i64) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let turn = account_turn(&shared).await;
        let out = run(&shared, move |store| {
            store.purge_account(user_id)?;
            Ok(store.account_id())
        })
        .await;
        if let Ok(account) = &out
            && shared.bound.get().is_some()
        {
            adopt_binding(&shared, *account);
        }
        let _ = turn.send(());
        erase_notes(&user_id.to_string());
        out.map(|_| ())
    }

    pub async fn wipe_device(this: Instance<Self>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let turn = account_turn(&shared).await;
        let out = run(&shared, |store| store.wipe_device()).await;
        if out.is_ok() && shared.bound.get().is_some() {
            adopt_binding(&shared, None);
        }
        let _ = turn.send(());
        out
    }

    pub async fn bookmarks(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let (folders, rows, default_id) = run(&shared, |store| {
            Ok((
                bookmarks::folders(store)?,
                bookmarks::bookmarks(store)?,
                bookmarks::default_folder_id(store),
            ))
        })
        .await?;
        Ok(json!({
            "defaultFolderId": default_id,
            "folders": folders.iter().map(folder_json).collect::<Vec<_>>(),
            "bookmarks": rows.iter().map(bookmark_json).collect::<Vec<_>>(),
        }))
    }

    pub async fn is_bookmarked(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
    ) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, move |store| {
            bookmarks::is_bookmarked(store, surah, ayah)
        })
        .await
    }

    pub async fn folders_of(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
    ) -> Result<Vec<String>, String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, move |store| {
            bookmarks::folders_of(store, surah, ayah).map(|set| set.into_iter().collect())
        })
        .await
    }

    pub async fn toggle_bookmark(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
        source_id: Option<String>,
    ) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let result = write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::toggle(store, surah, ayah, source_id)
        })
        .await?;
        Ok(match result {
            ToggleResult::Added { folder, bookmark } => json!({
                "added": true,
                "folder": folder_json(&folder),
                "bookmark": bookmark_json(&bookmark),
            }),
            ToggleResult::Removed { bookmarks: removed } => {
                let out = json!({
                    "added": false,
                    "removed": removed.iter().map(bookmark_json).collect::<Vec<_>>(),
                });
                shared.undo.borrow_mut().bookmarks = Some((shared.bound.get().flatten(), removed));
                out
            }
        })
    }

    pub async fn set_in_folder(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
        folder_id: String,
        on: bool,
        source_id: Option<String>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::set_in_folder(store, surah, ayah, &folder_id, on, source_id)
        })
        .await
    }

    pub async fn toggle_range(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
        end_surah: i64,
        end_ayah: i64,
    ) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::toggle_range(store, surah, ayah, end_surah, end_ayah)?;
            bookmarks::is_range_marked(store, surah, ayah, end_surah, end_ayah)
        })
        .await
    }

    pub async fn remove_bookmarks(this: Instance<Self>, ids: Vec<String>) -> Result<u32, String> {
        let shared = this.with(|s| s.shared.clone());
        let (owner, removed) = write(&shared, SyncDomain::Bookmarks, move |store| {
            Ok((store.account_id(), bookmarks::remove_many(store, &ids)?))
        })
        .await?;
        let count = u32::try_from(removed.len()).unwrap_or(u32::MAX);
        shared.undo.borrow_mut().bookmarks = Some((owner, removed));
        Ok(count)
    }

    pub async fn undo_remove_bookmarks(this: Instance<Self>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let Some((owner, rows)) = shared.undo.borrow_mut().bookmarks.take() else {
            return Ok(());
        };
        write(&shared, SyncDomain::Bookmarks, move |store| {
            if store.account_id() != owner {
                return Ok(());
            }
            bookmarks::restore(store, &rows)
        })
        .await
    }

    pub async fn move_bookmarks(
        this: Instance<Self>,
        ids: Vec<String>,
        folder_id: String,
    ) -> Result<u32, String> {
        let shared = this.with(|s| s.shared.clone());
        let moved = write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::move_many(store, &ids, &folder_id)
        })
        .await?;
        Ok(u32::try_from(moved.len()).unwrap_or(u32::MAX))
    }

    pub async fn create_folder(this: Instance<Self>, name: String) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let folder = write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::create_folder(store, &name)
        })
        .await?;
        Ok(folder.as_ref().map_or(JsonValue::Null, folder_json))
    }

    pub async fn rename_folder(
        this: Instance<Self>,
        id: String,
        name: String,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::rename_folder(store, &id, &name)
        })
        .await
    }

    pub async fn set_folder_position(
        this: Instance<Self>,
        id: String,
        position: Option<i64>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Bookmarks, move |store| {
            bookmarks::set_folder_position(store, &id, position)
        })
        .await
    }

    pub async fn delete_folder(this: Instance<Self>, id: String) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        let (owner, deleted) = write(&shared, SyncDomain::Bookmarks, move |store| {
            Ok((store.account_id(), bookmarks::delete_folder(store, &id)?))
        })
        .await?;
        let found = deleted.is_some();
        shared.undo.borrow_mut().folder = deleted.map(|folder| (owner, folder));
        Ok(found)
    }

    pub async fn undo_delete_folder(this: Instance<Self>) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        let Some((owner, deleted)) = shared.undo.borrow_mut().folder.take() else {
            return Ok(false);
        };
        write(&shared, SyncDomain::Bookmarks, move |store| {
            if store.account_id() != owner {
                return Ok(false);
            }
            bookmarks::restore_folder(store, &deleted)?;
            Ok(true)
        })
        .await
    }

    pub fn notes(&self) -> JsonValue {
        notes_envelope(&self.shared.owner.borrow())
    }

    pub fn note(&self, surah: i64, ayah: i64) -> Option<String> {
        let envelope = notes_envelope(&self.shared.owner.borrow());
        envelope
            .get("notes")
            .and_then(|n| n.get(format!("{surah}:{ayah}")))
            .and_then(JsonValue::as_str)
            .map(str::to_owned)
    }

    pub fn set_note(
        &self,
        surah: i64,
        ayah: i64,
        text: String,
        source_id: Option<String>,
    ) -> Result<(), String> {
        let owner = self.shared.owner.borrow().clone();
        let key = format!("{surah}:{ayah}");
        let mut envelope = notes_envelope(&owner);
        if let Some(notes) = section(&mut envelope, "notes") {
            notes.insert(key.clone(), JsonValue::from(text));
        }
        if let Some(meta) = section(&mut envelope, "meta") {
            meta.insert(
                key.clone(),
                json!({ "updatedAt": now_ms(), "sourceId": source_id }),
            );
        }
        if self.shared.bound.get().is_none() {
            self.shared.early_notes.borrow_mut().insert(key);
        }
        save_envelope(&owner, &envelope)
    }

    pub fn delete_note(&self, surah: i64, ayah: i64) -> Result<(), String> {
        let owner = self.shared.owner.borrow().clone();
        let key = format!("{surah}:{ayah}");
        let mut envelope = notes_envelope(&owner);
        if let Some(notes) = section(&mut envelope, "notes") {
            notes.remove(&key);
        }
        if let Some(meta) = section(&mut envelope, "meta") {
            meta.remove(&key);
        }
        self.shared.early_notes.borrow_mut().remove(&key);
        save_envelope(&owner, &envelope)
    }

    pub async fn history(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let list = run(&shared, |store| sessions::local_history(store)).await?;
        Ok(threads_json(&list))
    }

    pub async fn threads(
        this: Instance<Self>,
        open_only: Option<bool>,
    ) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let open_only = open_only.unwrap_or(false);
        let list = run(&shared, move |store| match open_only {
            true => sessions::open(store),
            false => sessions::all(store),
        })
        .await?;
        Ok(threads_json(&list))
    }

    pub async fn current_thread(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let thread = run(&shared, |store| sessions::current(store)).await?;
        Ok(thread.as_ref().map_or(JsonValue::Null, thread_json))
    }

    pub async fn latest_thread(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let thread = run(&shared, |store| sessions::latest(store)).await?;
        Ok(thread.as_ref().map_or(JsonValue::Null, thread_json))
    }

    pub async fn resume_offer(this: Instance<Self>) -> Result<Option<String>, String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, |store| Ok(sessions::offer(store))).await
    }

    pub async fn progress(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let list = run(&shared, |store| sessions::progress(store)).await?;
        Ok(JsonValue::Array(
            list.iter()
                .map(|p| json!({ "surah": p.surah, "furthestAyah": p.furthest_ayah, "updatedAt": p.updated_at }))
                .collect(),
        ))
    }

    pub async fn enter(
        this: Instance<Self>,
        target: EnterTarget,
        intent: Option<EnterIntent>,
        came_from_reader: Option<bool>,
    ) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let target = ReaderTarget {
            scope: target.scope,
            surah: target.surah,
            ayah: target.ayah,
            exact: target.exact,
            bound_end: target.bound_end,
            source_id: target.source_id,
        };
        let intent = intent.map(|i| EntryIntent {
            origin: i.origin,
            reference: i.reference,
            scope: i.scope,
            bound_end: i.bound_end,
            exact: i.exact,
            thread_id: i.thread_id,
        });
        let from_reader = came_from_reader.unwrap_or(false);
        let result = write(&shared, SyncDomain::Sessions, move |store| {
            sessions::enter(store, &target, intent, from_reader)
        })
        .await?;
        Ok(json!({ "thread": thread_json(&result.thread), "resumed": result.resumed }))
    }

    pub async fn cursor(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
        source_id: Option<String>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Sessions, move |store| {
            sessions::cursor(store, surah, ayah, source_id)
        })
        .await
    }

    pub async fn note_read(this: Instance<Self>, surah: i64, ayah: i64) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Sessions, move |store| {
            sessions::note_read(store, surah, ayah)
        })
        .await
    }

    pub async fn anchor(this: Instance<Self>, local_page: i64, ratio: f64) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Sessions, move |store| {
            sessions::anchor(store, local_page, ratio)
        })
        .await
    }

    pub async fn start_over(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let thread = write(&shared, SyncDomain::Sessions, |store| {
            sessions::start_over(store)
        })
        .await?;
        Ok(thread.as_ref().map_or(JsonValue::Null, thread_json))
    }

    pub async fn dismiss_offer(this: Instance<Self>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, |store| {
            sessions::dismiss_offer(store);
            Ok(())
        })
        .await
    }

    pub async fn dismiss_thread(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Sessions, move |store| {
            sessions::dismiss(store, &id)
        })
        .await
    }

    pub async fn remove_thread(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Sessions, move |store| {
            sessions::remove(store, &id, None)
        })
        .await
    }

    pub async fn clear_history(this: Instance<Self>) -> Result<u32, String> {
        let shared = this.with(|s| s.shared.clone());
        let (owner, cleared) = write(&shared, SyncDomain::Sessions, |store| {
            Ok((
                store.account_id(),
                sessions::clear_history(store, Some(&[]))?,
            ))
        })
        .await?;
        let count = cleared.as_ref().map_or(0, |c| c.threads.len());
        shared.undo.borrow_mut().history = cleared.map(|clear| (owner, clear));
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    pub async fn undo_clear_history(this: Instance<Self>) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        let Some((owner, cleared)) = shared.undo.borrow_mut().history.take() else {
            return Ok(false);
        };
        write(&shared, SyncDomain::Sessions, move |store| {
            if store.account_id() != owner {
                return Ok(false);
            }
            sessions::restore_history(store, &cleared)?;
            Ok(true)
        })
        .await
    }

    pub async fn preference(this: Instance<Self>, key: String) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        run(&shared, move |store| preferences::get(store, &key)).await
    }

    pub async fn set_preference(
        this: Instance<Self>,
        key: String,
        value: JsonValue,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        // why: a turn keeps rapid changes to one setting in the order they were made.
        let turn = account_turn(&shared).await;
        if shared.bound.get().is_none() && key.starts_with(preferences::SETTINGS_PREFIX) {
            shared
                .early_settings
                .borrow_mut()
                .push((key.clone(), value.clone()));
        }
        let out = write(&shared, SyncDomain::Preferences, move |store| {
            preferences::set(store, &key, value)
        })
        .await;
        let _ = turn.send(());
        out
    }

    pub async fn offer_preference(
        this: Instance<Self>,
        key: String,
        value: JsonValue,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let turn = account_turn(&shared).await;
        let out = write(&shared, SyncDomain::Preferences, move |store| {
            preferences::offer(store, &key, value)
        })
        .await;
        let _ = turn.send(());
        out
    }

    pub async fn reading_bookmark(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let mark = run(&shared, |store| preferences::reading_bookmark(store)).await?;
        Ok(mark.as_ref().map_or(JsonValue::Null, reading_bookmark_json))
    }

    pub async fn set_reading_bookmark(
        this: Instance<Self>,
        surah: i64,
        ayah: i64,
        source_id: Option<String>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let previous = write(&shared, SyncDomain::Preferences, move |store| {
            let previous = preferences::set_reading_bookmark(store, surah, ayah, source_id)?;
            Ok((store.account_id(), previous))
        })
        .await?;
        shared.undo.borrow_mut().reading_bookmark = Some(previous);
        Ok(())
    }

    pub async fn clear_reading_bookmark(this: Instance<Self>) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        let previous = write(&shared, SyncDomain::Preferences, |store| {
            let previous = preferences::clear_reading_bookmark(store)?;
            Ok((store.account_id(), previous))
        })
        .await?;
        shared.undo.borrow_mut().reading_bookmark = Some(previous);
        Ok(())
    }

    pub async fn undo_reading_bookmark(this: Instance<Self>) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        let Some((owner, previous)) = shared.undo.borrow_mut().reading_bookmark.take() else {
            return Ok(false);
        };
        write(&shared, SyncDomain::Preferences, move |store| {
            if store.account_id() != owner {
                return Ok(false);
            }
            preferences::restore_reading_bookmark(store, previous.as_ref())?;
            Ok(true)
        })
        .await
    }

    pub async fn cards(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let list = run(&shared, |store| home::cards(store, &AppCatalog)).await?;
        Ok(JsonValue::Array(list))
    }

    pub async fn add_card(this: Instance<Self>, card: JsonValue) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::add_card(store, &AppCatalog, &card)
        })
        .await
    }

    pub async fn replace_card(this: Instance<Self>, card: JsonValue) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::replace_card(store, &AppCatalog, &card)
        })
        .await
    }

    pub async fn remove_card(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::remove_card(store, &id)
        })
        .await
    }

    pub async fn increment_card(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::increment_card(store, &id)
        })
        .await
    }

    pub async fn reset_card(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::reset_card(store, &id)
        })
        .await
    }

    pub async fn duplicate_card(this: Instance<Self>, id: String) -> Result<bool, String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::duplicate_card(store, &AppCatalog, &id)
        })
        .await
    }

    pub async fn set_card_target(
        this: Instance<Self>,
        id: String,
        target: Option<i64>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::set_card_target(store, &id, target)
        })
        .await
    }

    pub async fn set_card_source(
        this: Instance<Self>,
        id: String,
        source_id: Option<String>,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::set_card_source(store, &AppCatalog, &id, source_id.as_deref())
        })
        .await
    }

    pub async fn layout(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let widgets = run(&shared, |store| home::layout(store)).await?;
        Ok(JsonValue::Array(
            widgets
                .iter()
                .map(|w| json!({ "id": w.id, "visible": w.visible, "span": w.span, "count": w.count }))
                .collect(),
        ))
    }

    pub async fn toggle_widget(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::toggle_widget(store, &id)
        })
        .await
    }

    pub async fn move_widget(
        this: Instance<Self>,
        id: String,
        direction: i64,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::move_widget(store, &id, direction)
        })
        .await
    }

    pub async fn set_widget_count(
        this: Instance<Self>,
        id: String,
        count: i64,
    ) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            home::set_widget_count(store, &id, count)
        })
        .await
    }

    pub async fn goals(this: Instance<Self>) -> Result<JsonValue, String> {
        let shared = this.with(|s| s.shared.clone());
        let list = run(&shared, |store| goals::entries(store)).await?;
        Ok(JsonValue::Array(list.iter().map(|g| g.to_json()).collect()))
    }

    pub async fn remove_goal(this: Instance<Self>, id: String) -> Result<(), String> {
        let shared = this.with(|s| s.shared.clone());
        write(&shared, SyncDomain::Preferences, move |store| {
            goals::remove(store, &id)
        })
        .await
    }

    pub fn daily_ayah(now: Option<f64>) -> JsonValue {
        let now = now.map_or_else(now_ms, |n| n as i64);
        let date = utc_date_key(now);
        let Some((global, surah, ayah)) = daily_verse(&date) else {
            return JsonValue::Null;
        };
        json!({
            "date": date,
            "global": global,
            "surah": surah,
            "ayah": ayah,
            "msUntilNext": ms_until_utc_midnight(now),
        })
    }

    pub fn azkar() -> JsonValue {
        JsonValue::Array(snippets().iter().map(snippet_json).collect())
    }

    pub fn azkar_item(slug: String) -> JsonValue {
        snippet_for_slug(&slug).map_or(JsonValue::Null, snippet_json)
    }
}
