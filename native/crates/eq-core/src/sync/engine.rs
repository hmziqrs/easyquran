use std::{cell::RefCell, collections::HashMap, future::Future, pin::Pin};

use serde_json::{Value, json};

use super::{
    RoundApplied, SyncDomain,
    round_status::{ClientInfo, RoundFailure, classify},
    transport::SyncPost,
};
use crate::store::{AppStore, StoreError, bookmarks, position::Position, preferences, sessions};

const RETRY_BASE_MS: i64 = 2_000;
const RETRY_CAP_MS: i64 = 60_000;
const RETRY_JITTER_FRACTION: f64 = 0.25;
pub const PERIODIC_FLUSH_MS: i64 = 30_000;
const MAX_ROUNDS_PER_FLUSH: usize = 50;
const PUSH_ONLY_SINCE: i64 = i64::MAX;

pub fn retry_delay_ms(failures: u32) -> i64 {
    let bounded = failures.clamp(1, 6);
    (RETRY_BASE_MS << (bounded - 1)).min(RETRY_CAP_MS)
}

pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

pub type StoreJob<T> = Box<dyn FnOnce(&mut AppStore) -> T + Send + 'static>;

pub trait StoreRunner {
    fn run<T: Send + 'static>(&self, job: StoreJob<T>) -> StoreFuture<'_, Result<T, StoreError>>;
}

impl StoreRunner for RefCell<AppStore> {
    fn run<T: Send + 'static>(&self, job: StoreJob<T>) -> StoreFuture<'_, Result<T, StoreError>> {
        let out = job(&mut self.borrow_mut());
        Box::pin(async move { Ok(out) })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreparedRound {
    pub user_id: i64,
    pub body: Value,
    pub sent: Vec<Value>,
}

pub fn prepare_round(
    store: &AppStore,
    domain: SyncDomain,
    pull_only: bool,
    client: &ClientInfo,
) -> Result<Option<PreparedRound>, StoreError> {
    let Some(user_id) = store.account_id() else {
        return Ok(None);
    };
    if store.future_schema() {
        return Ok(None);
    }
    let sent = match (pull_only, domain) {
        (true, _) => Vec::new(),
        (false, SyncDomain::Bookmarks) => bookmarks::dirty_rows(store)?,
        (false, SyncDomain::Sessions) => sessions::dirty_rows(store)?,
        (false, SyncDomain::Preferences) => preferences::dirty_rows(store)?,
    };
    let position = Position::load(store.owner_conn(), domain)?;
    let mut body = json!({
        "expectedUserId": user_id,
        "client": client.to_json(),
        "since": position.since,
        "mutations": sent,
    });
    if domain != SyncDomain::Preferences {
        body["after"] = json!(position.after);
    }
    if domain == SyncDomain::Sessions {
        body["history"] = json!(true);
    }
    Ok(Some(PreparedRound {
        user_id,
        body,
        sent,
    }))
}

pub fn apply_round(
    store: &mut AppStore,
    domain: SyncDomain,
    user_id: i64,
    response: &Value,
    sent: &[Value],
) -> Result<RoundApplied, StoreError> {
    if store.account_id() != Some(user_id) {
        return Err(StoreError::AccountChanged);
    }
    match domain {
        SyncDomain::Bookmarks => bookmarks::apply_round(store, response, sent),
        SyncDomain::Sessions => sessions::apply_round(store, response, sent),
        SyncDomain::Preferences => preferences::apply_round(store, response, sent),
    }
}

fn apply_pushed(
    store: &mut AppStore,
    user_id: i64,
    response: &Value,
    sent: &[Value],
) -> Result<RoundApplied, StoreError> {
    if store.account_id() != Some(user_id) {
        return Err(StoreError::AccountChanged);
    }
    bookmarks::apply_pushed(store, response, sent)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Syncing,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoundStatus {
    pub phase: Phase,
    pub pending: usize,
    pub rejected: usize,
    pub capped: usize,
    pub last_sync_at: Option<i64>,
    pub last_error: Option<String>,
    pub degraded: bool,
    pub update_required: bool,
    pub session_lost: bool,
    pub held_until: Option<i64>,
    pub signed_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreCounts {
    pub pending: usize,
    pub rejected: usize,
    pub capped: usize,
    pub degraded: bool,
    pub signed_in: bool,
}

pub fn store_counts(store: &AppStore) -> Result<StoreCounts, StoreError> {
    Ok(StoreCounts {
        pending: bookmarks::pending(store)?
            + sessions::pending(store)?
            + preferences::pending(store)?,
        rejected: bookmarks::rejected_count(store)?
            + sessions::rejected_count(store)?
            + preferences::rejected_count(store)?,
        capped: bookmarks::capped_count(store) + sessions::capped_count(store),
        degraded: store.degraded(),
        signed_in: store.account_id().is_some(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Drained,
    Failed,
    Paused,
}

#[derive(Debug, Clone, Default)]
pub struct SyncEngine {
    client: ClientInfo,
    failures: HashMap<SyncDomain, u32>,
    hold_until: HashMap<SyncDomain, i64>,
    phase: Phase,
    last_sync_at: Option<i64>,
    last_error: Option<String>,
    retry_at: Option<i64>,
    last_flush_at: Option<i64>,
    running: bool,
    again: bool,
    update_required: bool,
    session_lost: bool,
}

impl SyncEngine {
    pub fn new(client: ClientInfo) -> Self {
        Self {
            client,
            ..Self::default()
        }
    }

    pub fn status(&self, counts: StoreCounts, now: i64) -> RoundStatus {
        RoundStatus {
            phase: self.phase,
            pending: counts.pending,
            rejected: counts.rejected,
            capped: counts.capped,
            last_sync_at: self.last_sync_at,
            last_error: self.last_error.clone(),
            degraded: counts.degraded,
            update_required: self.update_required,
            session_lost: self.session_lost,
            held_until: self.hold_until.values().copied().filter(|t| *t > now).max(),
            signed_in: counts.signed_in,
        }
    }

    pub fn retry_at(&self) -> Option<i64> {
        self.retry_at
    }

    pub fn last_flush_at(&self) -> Option<i64> {
        self.last_flush_at
    }

    pub fn clear_session_lost(&mut self) {
        self.session_lost = false;
    }

    pub fn reset_for_account(&mut self) {
        let client = self.client.clone();
        *self = Self::new(client);
    }

    pub fn note_online(&mut self) {
        self.failures.clear();
        self.retry_at = None;
    }

    fn schedule_retry(&mut self, now: i64, jitter: f64) {
        let worst = self.failures.values().copied().max().unwrap_or(1).max(1);
        let base = retry_delay_ms(worst);
        let extra = (base as f64 * RETRY_JITTER_FRACTION * jitter.clamp(0.0, 1.0)).round() as i64;
        self.retry_at = Some(now + base + extra);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollInput {
    pub now: i64,
    pub focused: bool,
    pub online: bool,
    pub signed_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Retry,
    Periodic,
}

pub fn should_run(engine: &SyncEngine, input: PollInput) -> Option<Trigger> {
    if !input.signed_in || !input.online || engine.running {
        return None;
    }
    if engine.retry_at.is_some_and(|at| at <= input.now) {
        return Some(Trigger::Retry);
    }
    let stale = engine
        .last_flush_at
        .is_none_or(|at| input.now - at >= PERIODIC_FLUSH_MS);
    (input.focused && stale).then_some(Trigger::Periodic)
}

pub fn pulled_revision(store: &AppStore) -> Result<i64, StoreError> {
    SyncDomain::ALL.into_iter().try_fold(0, |sum, domain| {
        Ok(sum + Position::load(store.owner_conn(), domain)?.since)
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlushReport {
    pub coalesced: bool,
    pub changed: bool,
    pub settings: Vec<(String, Value)>,
    pub capture_settings: bool,
}

pub struct FlushOptions<'a> {
    pub now: &'a dyn Fn() -> i64,
    pub online: bool,
    pub jitter: f64,
    pub only: Option<SyncDomain>,
}

pub async fn flush<R, P>(
    engine: &RefCell<SyncEngine>,
    runner: &R,
    post: &P,
    options: FlushOptions<'_>,
) -> FlushReport
where
    R: StoreRunner + ?Sized,
    P: SyncPost + ?Sized,
{
    {
        let mut e = engine.borrow_mut();
        if e.running {
            e.again = true;
            return FlushReport {
                coalesced: true,
                ..FlushReport::default()
            };
        }
        e.running = true;
    }
    let _running = RunningGuard(engine);
    let mut report = FlushReport::default();
    let before = runner
        .run(Box::new(|s: &mut AppStore| pulled_revision(s)))
        .await;
    let mut only = options.only;
    loop {
        engine.borrow_mut().again = false;
        pass(engine, runner, post, &options, only, &mut report).await;
        if !engine.borrow().again {
            break;
        }
        only = None;
    }
    let after = runner
        .run(Box::new(|s: &mut AppStore| pulled_revision(s)))
        .await;
    report.changed = before != after;
    report
}

struct RunningGuard<'a>(&'a RefCell<SyncEngine>);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut e) = self.0.try_borrow_mut() {
            e.running = false;
            e.again = false;
        }
    }
}

async fn pass<R, P>(
    engine: &RefCell<SyncEngine>,
    runner: &R,
    post: &P,
    options: &FlushOptions<'_>,
    only: Option<SyncDomain>,
    report: &mut FlushReport,
) where
    R: StoreRunner + ?Sized,
    P: SyncPost + ?Sized,
{
    let now = (options.now)();
    let signed_in = runner
        .run(Box::new(|s: &mut AppStore| {
            s.account_id().is_some() && !s.future_schema()
        }))
        .await
        .unwrap_or(false);
    if !signed_in {
        return;
    }
    let targets: Vec<SyncDomain> = only.map_or_else(|| SyncDomain::ALL.to_vec(), |d| vec![d]);
    {
        let mut e = engine.borrow_mut();
        e.retry_at = None;
        e.last_flush_at = Some(now);
        if !options.online {
            e.phase = Phase::Error;
            e.last_error = Some("offline".into());
            for domain in &targets {
                *e.failures.entry(*domain).or_insert(0) += 1;
            }
            e.schedule_retry(now, options.jitter);
            return;
        }
        e.phase = Phase::Syncing;
    }
    let mut failed = false;
    let mut drained_any = false;
    for domain in targets {
        let outcome = drain_domain(engine, runner, post, options, domain, report).await;
        let mut e = engine.borrow_mut();
        match outcome {
            Outcome::Failed => {
                *e.failures.entry(domain).or_insert(0) += 1;
                failed = true;
            }
            Outcome::Drained => {
                e.failures.remove(&domain);
                drained_any = true;
            }
            Outcome::Paused => {}
        }
    }
    let mut e = engine.borrow_mut();
    if failed {
        e.phase = Phase::Error;
        e.schedule_retry((options.now)(), options.jitter);
    } else if drained_any {
        e.phase = Phase::Idle;
        e.last_error = None;
    } else {
        e.phase = match e.last_error {
            Some(_) => Phase::Error,
            None => Phase::Idle,
        };
    }
}

async fn drain_domain<R, P>(
    engine: &RefCell<SyncEngine>,
    runner: &R,
    post: &P,
    options: &FlushOptions<'_>,
    domain: SyncDomain,
    report: &mut FlushReport,
) -> Outcome
where
    R: StoreRunner + ?Sized,
    P: SyncPost + ?Sized,
{
    let now = (options.now)();
    let client = engine.borrow().client.clone();
    let mut pull_only = {
        let mut e = engine.borrow_mut();
        let held = e.hold_until.get(&domain).is_some_and(|until| now < *until);
        if !held {
            e.hold_until.remove(&domain);
        }
        held
    };
    let mut push_only = false;
    let mut pushed_after_too_large = false;
    for _ in 0..MAX_ROUNDS_PER_FLUSH {
        let job_client = client.clone();
        let prepared = runner
            .run(Box::new(move |s: &mut AppStore| {
                prepare_round(s, domain, pull_only, &job_client)
            }))
            .await
            .and_then(|r| r);
        let prepared = match prepared {
            Ok(Some(prepared)) => prepared,
            Ok(None) => return Outcome::Paused,
            Err(err) => {
                engine.borrow_mut().last_error = Some(err.to_string());
                return Outcome::Failed;
            }
        };
        let PreparedRound {
            user_id,
            mut body,
            sent,
        } = prepared;
        if push_only {
            // why: the server commits pushed rows before a 507 and returns results only to a delta request.
            body["since"] = json!(PUSH_ONLY_SINCE);
        }
        let full_push = body["since"] == 0 && !sent.is_empty();
        let response = match post.post_json(domain.path(), body).await {
            Ok(response) => response,
            Err(err) => {
                let failure = classify(domain.label(), domain.mismatch_message(), &err);
                if matches!(failure, RoundFailure::SnapshotTooLarge { .. })
                    && domain == SyncDomain::Bookmarks
                    && full_push
                    && !pushed_after_too_large
                {
                    pushed_after_too_large = true;
                    push_only = true;
                    continue;
                }
                match on_failure(engine, runner, domain, failure, pull_only, (options.now)()).await
                {
                    Some(outcome) => return outcome,
                    None => {
                        pull_only = true;
                        push_only = false;
                        continue;
                    }
                }
            }
        };
        let applied = runner
            .run(Box::new(move |s: &mut AppStore| {
                let applied = if push_only {
                    apply_pushed(s, user_id, &response, &sent)
                } else {
                    apply_round(s, domain, user_id, &response, &sent)
                };
                let capture = applied.is_ok() && s.take_settings_capture_due();
                applied.map(|a| (a, capture))
            }))
            .await
            .and_then(|r| r);
        let (applied, capture) = match applied {
            Ok(applied) => applied,
            Err(StoreError::AccountChanged | StoreError::SignedOut | StoreError::FutureSchema) => {
                return Outcome::Paused;
            }
            Err(err) => {
                engine.borrow_mut().last_error = Some(err.to_string());
                return Outcome::Failed;
            }
        };
        report.settings.extend(applied.settings);
        report.capture_settings |= capture;
        {
            let mut e = engine.borrow_mut();
            e.last_sync_at = Some((options.now)());
            e.last_error = None;
        }
        if push_only {
            push_only = applied.more;
            continue;
        }
        if pull_only {
            if !applied.more {
                return Outcome::Paused;
            }
            continue;
        }
        if !applied.more {
            return Outcome::Drained;
        }
    }
    if pull_only {
        Outcome::Paused
    } else {
        Outcome::Drained
    }
}

async fn on_failure<R: StoreRunner + ?Sized>(
    engine: &RefCell<SyncEngine>,
    runner: &R,
    domain: SyncDomain,
    failure: RoundFailure,
    pull_only: bool,
    now: i64,
) -> Option<Outcome> {
    match failure {
        RoundFailure::Paused {
            account_mismatch, ..
        } => {
            if account_mismatch {
                engine.borrow_mut().session_lost = true;
            }
            Some(Outcome::Paused)
        }
        RoundFailure::UpgradeRequired => {
            engine.borrow_mut().update_required = true;
            let _ = runner
                .run(Box::new(|s: &mut AppStore| s.set_update_required()))
                .await;
            Some(Outcome::Paused)
        }
        RoundFailure::RetryAfter { seconds } => {
            let until = now
                + i64::try_from(seconds)
                    .unwrap_or(i64::MAX / 2_000)
                    .saturating_mul(1000);
            engine.borrow_mut().hold_until.insert(domain, until);
            if pull_only {
                return Some(Outcome::Paused);
            }
            None
        }
        RoundFailure::SnapshotTooLarge { message } | RoundFailure::Failed { message, .. } => {
            engine.borrow_mut().last_error = Some(message);
            Some(Outcome::Failed)
        }
    }
}

#[cfg(test)]
mod tests;
