//! The recitation player (PARITY D2, D4): web `lib/audio/engine.svelte.ts`.
//! One app-wide instance, so playback and the queue survive navigation.
//! Source-agnostic: every file comes from `eq_core::audio::url`, every
//! limit from `eq_core::audio::policy`. Dark while the catalogue lists no
//! recording ([`enabled`]), as on the web.
//!
//! State is three globals (main state, progress, offline busy) read through
//! tracked getters on [`AudioStore`]; the running play (task, player) lives
//! in a thread-local, cancelled as a whole by a generation bump.

use std::{
    cell::{Cell, RefCell},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use eq_core::audio::{
    catalogue::{self, AudioCatalogue, AudioRecording},
    offline::{self, CacheResult},
    policy::{DEFAULT_PLAYBACK_RATE, nearest_rate, retry_delay_ms},
    queue::{PlayQueue, QueueItem, QueueSegment, build_queue},
    repeat::{RepeatAction, RepeatPlanInput, RepeatRun, RepeatStep, normalize_plan, plan_steps},
    session::{SavedSession, load_session, save_session},
    url::{AyahRef, is_allowed_audio_url, resolve_ayah_audio},
};
use eq_core::i18n::keys;
use futures_channel::{mpsc, oneshot};
use nsh_core::{platform::Lifecycle, prelude::*};

use crate::{
    services::{
        audio::{self as player, Outcome, PlayObserver, SharedPlayer},
        media_session::{self, Command, Labels, Metadata, NowPlaying},
        storage::NshKv,
        wake_lock::WakeLock,
    },
    stores::locale::tr,
};

/// Debug builds only: a recording template to test the player with while
/// no source is licensed (`{surah}`/`{ayah}`, 3-digit). An absolute path
/// under `${dataDir}` plays a local file; an `https://` URL also needs its
/// host in `nsh.json`. Never read in release builds.
pub const DEV_TEMPLATE_ENV: &str = "EQ_AUDIO_DEV_TEMPLATE";
/// Debug builds with [`DEV_TEMPLATE_ENV`]: `S:A` to play at launch.
pub const DEV_AUTOPLAY_ENV: &str = "EQ_AUDIO_DEV_AUTOPLAY";

fn dev_template() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    #[cfg(test)]
    if let Some(template) = media_tests::DEV_TEMPLATE.get() {
        return Some((*template).into());
    }
    std::env::var(DEV_TEMPLATE_ENV)
        .ok()
        .filter(|t| !t.trim().is_empty())
}

fn dev_recording(template: String) -> AudioRecording {
    use catalogue::{AudioAttribution, AudioLicence, VerseTiming};
    AudioRecording {
        id: "dev".into(),
        reciter_id: "dev".into(),
        label: "Development".into(),
        url_template: template,
        timing: VerseTiming::FilePerAyah,
        offline_allowed: true,
        licence: AudioLicence {
            name: "Development".into(),
            url: "https://easyquran.fyi".into(),
        },
        attribution: AudioAttribution {
            en: String::new(),
            ar: String::new(),
            url: "https://easyquran.fyi".into(),
        },
    }
}

/// The catalogue: the baked one, plus the debug-only dev recording.
pub fn catalogue() -> &'static AudioCatalogue {
    static CATALOGUE: OnceLock<AudioCatalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        let mut c = catalogue::baked();
        if let Some(template) = dev_template() {
            c.reciters.push(catalogue::AudioReciter {
                id: "dev".into(),
                name: "Development".into(),
            });
            c.recordings.push(dev_recording(template));
        }
        c
    })
}

/// `AUDIO_ENABLED`: gate for every audio surface.
pub fn enabled() -> bool {
    catalogue().enabled()
}

/// `isAllowedAudioUrl`, plus a dev recording's local file in debug builds.
fn playable(url: &str) -> bool {
    if is_allowed_audio_url(url) {
        return true;
    }
    dev_template().is_some() && std::path::Path::new(url).is_absolute()
}

/// `AudioStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioStatus {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}

/// A range the reader asked the repeat panel to load; `seq` changes on
/// every request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatRequest {
    pub surah: u16,
    pub from: u16,
    pub to: u16,
    pub seq: u64,
}

#[derive(Clone)]
struct State {
    status: AudioStatus,
    recording_id: Option<String>,
    queue: Option<PlayQueue>,
    repeat_step: Option<RepeatStep>,
    rate: f32,
    attempt: u32,
    panel_open: bool,
    repeat_request: Option<RepeatRequest>,
    metadata: Option<Metadata>,
    /// A repeat holds the screen on.
    awake: bool,
    interruption: Interruption,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: AudioStatus::Idle,
            recording_id: None,
            queue: None,
            repeat_step: None,
            rate: DEFAULT_PLAYBACK_RATE,
            attempt: 0,
            panel_open: false,
            repeat_request: None,
            metadata: None,
            awake: false,
            interruption: Interruption::default(),
        }
    }
}

/// Seconds into the current ayah and its length.
#[derive(Clone, Copy, Default, PartialEq)]
struct Progress {
    position: f64,
    duration: f64,
}

#[derive(Clone, Copy, Default)]
struct Caching(bool);

fn state() -> Signal<State> {
    global::<State>()
}

fn progress() -> Signal<Progress> {
    global::<Progress>()
}

#[derive(Default)]
struct Runtime {
    owner: Option<Owner>,
    generation: u64,
    task: Option<Spawned<()>>,
    player: Option<SharedPlayer>,
    resume_loading: Option<oneshot::Sender<()>>,
    start_sec: f64,
    hydrated: bool,
    /// The media controls are wired: they follow the player.
    wired: bool,
    /// What they show, and since when.
    shown: Option<(NowPlaying, Instant)>,
    wake: Option<WakeLock>,
}

#[derive(Clone, Copy, Default)]
struct Interruption(bool);

impl Interruption {
    fn begin(&mut self, status: AudioStatus) -> bool {
        if status.wants_playback() {
            self.0 = true;
            return true;
        }
        false
    }

    fn clear(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

impl AudioStatus {
    fn wants_playback(self) -> bool {
        matches!(self, Self::Playing | Self::Loading)
    }
}

/// Where the system's commands go, from any thread: the dock's latest mount.
static COMMANDS: Mutex<Option<mpsc::UnboundedSender<Command>>> = Mutex::new(None);

fn send_command(command: Command) {
    let commands = COMMANDS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(commands) = commands.as_ref() {
        let _ = commands.unbounded_send(command);
    }
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::new(Runtime::default());
}

fn live(generation: u64) -> bool {
    RT.with(|rt| rt.borrow().generation == generation)
}

fn set_status(status: AudioStatus) {
    state().update(|s| s.status = status);
}

fn status_now() -> AudioStatus {
    state().with_untracked(|s| s.status)
}

/// The web's `#wireMediaSession`, at the first play.
fn wire_media_session() {
    if RT.with(|rt| std::mem::replace(&mut rt.borrow_mut().wired, true)) {
        return;
    }
    let labels = Labels {
        channel: tr(keys::AUDIO_DOCK_LABEL).to_owned(),
        play: tr(keys::AUDIO_PLAY).to_owned(),
        pause: tr(keys::AUDIO_PAUSE).to_owned(),
        previous: tr(keys::AUDIO_PREVIOUS).to_owned(),
        next: tr(keys::AUDIO_NEXT).to_owned(),
    };
    media_session::install(Box::new(send_command), &labels);
}

/// The web's `#updateMediaSession`: what the queue's ayah is called.
fn set_metadata(recording: &AudioRecording, item: AyahRef) {
    let artist = catalogue().reciter_by_id(&recording.reciter_id);
    let metadata = Metadata {
        #[cfg(target_os = "linux")]
        track_id: {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(1);
            NEXT.fetch_add(1, Ordering::Relaxed)
        },
        title: format!("{}:{}", item.surah, item.ayah),
        artist: artist.map(|r| r.name.clone()).unwrap_or_default(),
        album: recording.label.clone(),
    };
    state().update(|s| s.metadata = Some(metadata));
}

/// What the system shows now, if anything (tracked).
fn now_playing() -> Option<NowPlaying> {
    let p = progress().get();
    state().with(|s| {
        if matches!(s.status, AudioStatus::Idle | AudioStatus::Error) {
            return None;
        }
        Some(NowPlaying {
            metadata: s.metadata.clone()?,
            playing: s.status == AudioStatus::Playing,
            #[cfg(target_os = "android")]
            loading: s.status == AudioStatus::Loading,
            #[cfg(target_os = "android")]
            interrupted: s.interruption.0,
            position: p.position,
            duration: p.duration,
            rate: s.rate,
            can_previous: s.repeat_step.is_none() && s.queue.as_ref().is_some_and(|q| q.index > 0),
            can_next: s.repeat_step.is_none()
                && s.queue
                    .as_ref()
                    .is_some_and(|q| q.index + 1 < q.items.len()),
        })
    })
}

/// How far the position may be from where the system has it by itself.
const POSITION_DRIFT_SEC: f64 = 1.0;

/// Whether the system, shown `last`, would by now show `now` by itself.
fn still_shown(last: &NowPlaying, since: Instant, now: &NowPlaying) -> bool {
    let ran = if last.playing {
        since.elapsed().as_secs_f64() * f64::from(last.rate)
    } else {
        0.0
    };
    let expected = NowPlaying {
        position: now.position,
        ..last.clone()
    };
    expected == *now && (last.position + ran - now.position).abs() < POSITION_DRIFT_SEC
}

/// Brings the system's media controls in line with the player.
fn sync_media_session(now: Option<NowPlaying>) {
    let changed = RT.with(|rt| {
        let mut rt = rt.borrow_mut();
        if !rt.wired {
            return false;
        }
        let same = match (&rt.shown, &now) {
            (Some((last, since)), Some(now)) => still_shown(last, *since, now),
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }
        rt.shown = now.clone().map(|now| (now, Instant::now()));
        true
    });
    if changed {
        media_session::update(now.as_ref());
    }
}

/// Holds the screen on, or lets it go (the web's `holdScreenAwake`).
fn sync_wake_lock(held: bool) {
    let released = RT.with(|rt| {
        let mut rt = rt.borrow_mut();
        if held == rt.wake.is_some() {
            return None;
        }
        std::mem::replace(&mut rt.wake, held.then(WakeLock::acquire))
    });
    drop(released);
}

/// Stops the active run (queue or repeat) and frees its player.
fn cancel() {
    let (task, player) = RT.with(|rt| {
        let mut rt = rt.borrow_mut();
        rt.generation += 1;
        rt.resume_loading.take();
        (rt.task.take(), rt.player.take())
    });
    if let Some(player) = player {
        player.borrow().close();
    }
    if let Some(task) = task {
        task.cancel();
    }
    clear_interruption();
    release_wake_lock();
}

fn clear_interruption() -> bool {
    let interrupted = state().with_untracked(|s| s.interruption.0);
    if interrupted {
        state().update(|s| {
            s.interruption.clear();
        });
    }
    interrupted
}

/// The web's `#releaseWakeLock`.
fn release_wake_lock() {
    sync_wake_lock(false);
    if state().with_untracked(|s| s.awake) {
        state().update(|s| s.awake = false);
    }
}

/// Starts `run` as the active task, under the dock's owner so it outlives
/// the row or button that started it.
fn start(run: impl FnOnce(u64) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>) {
    cancel();
    wire_media_session();
    progress().set(Progress::default());
    set_status(AudioStatus::Loading);
    let (generation, owner) = RT.with(|rt| {
        let rt = rt.borrow();
        (rt.generation, rt.owner)
    });
    let future = run(generation);
    let task = match owner {
        Some(owner) => owner.run(|| spawn(future)),
        None => spawn(future),
    };
    RT.with(|rt| {
        let mut rt = rt.borrow_mut();
        if rt.generation == generation {
            rt.task = Some(task);
        }
    });
}

fn close_player() {
    if let Some(player) = RT.with(|rt| rt.borrow_mut().player.take()) {
        player.borrow().close();
    }
}

fn finish(generation: u64) {
    if !live(generation) {
        return;
    }
    RT.with(|rt| rt.borrow_mut().task = None);
    close_player();
    release_wake_lock();
    if status_now().wants_playback() {
        set_status(AudioStatus::Error);
    }
}

fn persist() {
    let saved = state().with_untracked(|s| {
        Some(SavedSession {
            recording_id: s.recording_id.clone()?,
            segments: s.queue.as_ref()?.segments.clone(),
            index: s.queue.as_ref()?.index,
            rate: s.rate,
        })
    });
    if let Some(saved) = saved {
        save_session(&NshKv, &saved);
    }
}

struct Observer(Cell<bool>);

impl PlayObserver for Observer {
    fn playing(&self) {
        if status_now() == AudioStatus::Paused {
            return;
        }
        state().update(|s| {
            s.status = AudioStatus::Playing;
            s.attempt = 0;
        });
    }

    fn paused(&self) {
        if status_now() == AudioStatus::Playing {
            set_status(AudioStatus::Paused);
        }
    }

    fn buffering(&self, waiting: bool) {
        match (waiting, status_now()) {
            (true, AudioStatus::Playing) => {
                self.0.set(true);
                set_status(AudioStatus::Loading);
            }
            (false, AudioStatus::Loading) if self.0.replace(false) => {
                set_status(AudioStatus::Playing)
            }
            (false, _) => self.0.set(false),
            _ => {}
        }
    }

    fn progress(&self, position: f64, duration: Option<f64>) {
        progress().update(|p| {
            p.position = position;
            if let Some(d) = duration {
                p.duration = d;
            }
        });
    }
}

/// Thrown by the web when an ayah still fails after every retry.
struct LoadError;

async fn wait_for_play(generation: u64) -> bool {
    while live(generation) && status_now() == AudioStatus::Paused {
        let (resume, resumed) = oneshot::channel();
        RT.with(|rt| rt.borrow_mut().resume_loading = Some(resume));
        if resumed.await.is_err() {
            return false;
        }
    }
    live(generation)
}

/// `#playItem`: one ayah with retries.
async fn play_item(
    generation: u64,
    recording: &AudioRecording,
    item: AyahRef,
) -> Result<Outcome, LoadError> {
    let mut attempt = 0;
    loop {
        if !live(generation) {
            return Ok(Outcome::Aborted);
        }
        let resolved = resolve_ayah_audio(recording, item, None).ok_or(LoadError)?;
        if !playable(&resolved.url) {
            return Err(LoadError);
        }
        if status_now().wants_playback() {
            set_status(AudioStatus::Loading);
        }
        progress().set(Progress::default());
        set_metadata(recording, item);
        let local = if offline::offline_allowed(recording) {
            player::local_file(&resolved.url).await
        } else {
            None
        };
        if !wait_for_play(generation).await {
            return Ok(Outcome::Aborted);
        }
        #[cfg(target_os = "ios")]
        {
            let active = media_session::activate().await;
            if !live(generation) {
                return Ok(Outcome::Aborted);
            }
            if !active {
                set_status(AudioStatus::Paused);
                return Ok(Outcome::Blocked);
            }
            if status_now() == AudioStatus::Paused {
                continue;
            }
        }
        let rate = state().with_untracked(|s| s.rate);
        let src = local.unwrap_or_else(|| resolved.url.clone());
        log::info!("audio: playing {}:{}", item.surah, item.ayah);
        let shared = player::open_player(&src, rate);
        RT.with(|rt| {
            let mut rt = rt.borrow_mut();
            rt.player = Some(shared.clone());
            rt.start_sec = resolved.start_sec;
        });
        let outcome = player::play_span(
            &shared,
            resolved.start_sec,
            resolved.end_sec,
            &Observer(Cell::new(false)),
        )
        .await;
        if !live(generation) {
            return Ok(Outcome::Aborted);
        }
        close_player();
        match outcome {
            Outcome::Ended | Outcome::Aborted => return Ok(outcome),
            Outcome::Blocked => {
                set_status(AudioStatus::Paused);
                return Ok(Outcome::Blocked);
            }
            Outcome::Error => {}
        }
        attempt += 1;
        let wait = retry_delay_ms(attempt).ok_or(LoadError)?;
        state().update(|s| {
            s.attempt = attempt;
            if s.status.wants_playback() {
                s.status = AudioStatus::Loading;
            }
        });
        timer(Duration::from_millis(wait)).await;
    }
}

fn current_recording() -> Option<AudioRecording> {
    let id = state().with_untracked(|s| s.recording_id.clone())?;
    catalogue().recording_by_id(&id).cloned()
}

/// `#drive`: plays the queue from its index to its end.
async fn drive(generation: u64) {
    loop {
        if !live(generation) {
            return;
        }
        let queue = state().with_untracked(|s| s.queue.clone());
        let recording = current_recording();
        let (Some(queue), Some(recording)) = (queue, recording) else {
            set_status(AudioStatus::Error);
            return;
        };
        let Some(item) = queue.current() else {
            set_status(AudioStatus::Error);
            return;
        };
        let at = AyahRef {
            surah: item.surah,
            ayah: item.ayah,
        };
        match play_item(generation, &recording, at).await {
            Ok(Outcome::Ended) => {}
            Ok(_) => return,
            Err(LoadError) => {
                if live(generation) {
                    set_status(AudioStatus::Error);
                }
                return;
            }
        }
        let Some(next) = queue.step(true) else {
            set_status(AudioStatus::Idle);
            return;
        };
        state().update(|s| s.queue = Some(next));
        persist();
    }
}

fn run_queue() {
    state().update(|s| s.repeat_step = None);
    start(|generation| {
        Box::pin(async move {
            drive(generation).await;
            finish(generation);
        })
    });
}

async fn drive_repeat(generation: u64, recording: AudioRecording, mut run: RepeatRun) {
    loop {
        match run.next_action() {
            RepeatAction::Play(step) => {
                state().update(|s| s.repeat_step = Some(step));
                let at = AyahRef {
                    surah: step.surah,
                    ayah: step.ayah,
                };
                match play_item(generation, &recording, at).await {
                    Ok(Outcome::Ended) => {}
                    Ok(Outcome::Aborted) => return,
                    _ => {
                        if live(generation) {
                            set_status(AudioStatus::Error);
                        }
                        return;
                    }
                }
            }
            RepeatAction::Wait(ms) => timer(Duration::from_millis(ms)).await,
            RepeatAction::Done => {
                set_status(AudioStatus::Idle);
                return;
            }
            RepeatAction::Cancelled => return,
        }
    }
}

/// The seconds of the web's `seekbackward` and `seekforward`.
const SEEK_STEP_SEC: f64 = 10.0;

/// The player store handle (app-wide; no context needed).
#[derive(Clone, Copy)]
pub struct AudioStore;

pub fn audio_store() -> AudioStore {
    AudioStore
}

impl AudioStore {
    /// Binds the player's tasks to the dock's owner (lives with the shell).
    /// Once, from the dock's body.
    pub fn install(self) {
        let owner = Owner::current();
        let (commands, mut requests) = mpsc::unbounded();
        RT.with(|rt| rt.borrow_mut().owner = Some(owner));
        *COMMANDS.lock().unwrap_or_else(PoisonError::into_inner) = Some(commands);
        spawn(async move {
            while let Ok(command) = requests.recv().await {
                self.run_command(command);
            }
        });
        cleanup(|| {
            COMMANDS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            let (task, player, wake, shown) = RT.with(|rt| {
                let mut rt = rt.borrow_mut();
                rt.generation += 1;
                rt.resume_loading.take();
                rt.owner = None;
                (
                    rt.task.take(),
                    rt.player.take(),
                    rt.wake.take(),
                    rt.shown.take(),
                )
            });
            if let Some(task) = task {
                task.cancel();
            }
            if let Some(player) = player {
                player.borrow().close();
            }
            drop(wake);
            if shown.is_some() {
                media_session::update(None);
            }
        });
        effect(move || sync_media_session(now_playing()));
        // The browser drops its lock while the page is hidden, and the web
        // takes it again when it shows.
        effect(move || {
            sync_wake_lock(state().with(|s| s.awake) && lifecycle() != Lifecycle::Background);
        });
        if dev_template().is_some() {
            log::info!(
                "audio: dev recording on, data dir {:?}",
                crate::services::files::app_data_dir()
            );
            self.dev_autoplay();
        }
    }

    /// A command of the system's media controls: the dock's own actions.
    fn run_command(self, command: Command) {
        match command {
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Toggle => self.toggle(),
            Command::Previous => self.prev(),
            Command::Next => self.next(),
            Command::SeekBackward => self.seek_by(-SEEK_STEP_SEC),
            Command::SeekForward => self.seek_by(SEEK_STEP_SEC),
            Command::Stop => self.stop(),
            Command::Interrupt => {
                if status_now().wants_playback() {
                    state().update(|s| {
                        s.interruption.begin(s.status);
                    });
                    self.pause_playback();
                }
            }
            Command::ResumeInterruption => {
                if clear_interruption() {
                    self.play();
                }
            }
            #[cfg(target_os = "linux")]
            Command::Seek(offset) => self.seek_by(offset),
            #[cfg(target_os = "linux")]
            Command::SetPosition { track_id, seconds } => {
                if state()
                    .with_untracked(|s| s.metadata.as_ref().is_some_and(|m| m.track_id == track_id))
                {
                    self.seek(seconds);
                }
            }
            #[cfg(target_os = "linux")]
            Command::Rate(rate) => self.set_rate(rate),
        }
    }

    /// Debug builds with the dev recording: `EQ_AUDIO_DEV_AUTOPLAY=S:A`
    /// plays from that verse to the surah's end at launch (player smoke test).
    fn dev_autoplay(self) {
        let Some((surah, ayah)) = std::env::var(DEV_AUTOPLAY_ENV).ok().and_then(|v| {
            let (s, a) = v.split_once(':')?;
            Some((s.parse::<u16>().ok()?, a.parse::<u16>().ok()?))
        }) else {
            return;
        };
        let count = eq_core::quran::meta::meta()
            .surah(surah)
            .map_or(0, |s| s.ayah_count);
        let segment = QueueSegment {
            surah,
            from: ayah,
            to: count,
        };
        self.play_queue("dev", &[segment]);
    }

    pub fn status(self) -> AudioStatus {
        state().with(|s| s.status)
    }

    /// Playing or loading (the dock's pause face).
    pub fn is_playing(self) -> bool {
        matches!(self.status(), AudioStatus::Playing | AudioStatus::Loading)
    }

    pub fn recording(self) -> Option<AudioRecording> {
        let id = state().with(|s| s.recording_id.clone())?;
        catalogue().recording_by_id(&id).cloned()
    }

    pub fn queue(self) -> Option<PlayQueue> {
        state().with(|s| s.queue.clone())
    }

    /// The ayah at the queue's index.
    pub fn item(self) -> Option<QueueItem> {
        state().with(|s| s.queue.as_ref().and_then(PlayQueue::current))
    }

    /// The verse the player is on (`(surah, ayah)`) while it is not idle;
    /// tracked, for a reader highlight.
    pub fn playing_verse(self) -> Option<(u16, u16)> {
        state().with(|s| {
            if s.status == AudioStatus::Idle {
                return None;
            }
            if let Some(step) = s.repeat_step {
                return Some((step.surah, step.ayah));
            }
            s.queue
                .as_ref()
                .and_then(PlayQueue::current)
                .map(|i| (i.surah, i.ayah))
        })
    }

    pub fn repeat_step(self) -> Option<RepeatStep> {
        state().with(|s| s.repeat_step)
    }

    pub fn position(self) -> f64 {
        progress().with(|p| p.position)
    }

    pub fn duration(self) -> f64 {
        progress().with(|p| p.duration)
    }

    pub fn rate(self) -> f32 {
        state().with(|s| s.rate)
    }

    pub fn attempt(self) -> u32 {
        state().with(|s| s.attempt)
    }

    pub fn caching(self) -> bool {
        global::<Caching>().get().0
    }

    pub fn panel_open(self) -> bool {
        state().with(|s| s.panel_open)
    }

    pub fn repeat_request(self) -> Option<RepeatRequest> {
        state().with(|s| s.repeat_request)
    }

    /// `hydrate`: restores the saved queue paused. Never autoplays. Once.
    pub fn hydrate(self) {
        let first = RT.with(|rt| !std::mem::replace(&mut rt.borrow_mut().hydrated, true));
        if !first {
            return;
        }
        let Some(saved) = load_session(&NshKv) else {
            return;
        };
        if catalogue().recording_by_id(&saved.recording_id).is_none() {
            return;
        }
        let Some(queue) = build_queue(&saved.segments) else {
            return;
        };
        let queue = queue.at(saved.index).unwrap_or(queue);
        state().update(|s| {
            s.recording_id = Some(saved.recording_id);
            s.queue = Some(queue);
            s.rate = nearest_rate(f64::from(saved.rate));
            s.status = AudioStatus::Paused;
        });
    }

    /// `playQueue`: replaces the queue and starts it from its first ayah.
    pub fn play_queue(self, recording_id: &str, segments: &[QueueSegment]) -> bool {
        if catalogue().recording_by_id(recording_id).is_none() {
            return false;
        }
        let Some(queue) = build_queue(segments) else {
            return false;
        };
        state().update(|s| {
            s.recording_id = Some(recording_id.to_owned());
            s.queue = Some(queue);
        });
        persist();
        run_queue();
        true
    }

    pub fn play(self) {
        if status_now().wants_playback() {
            return;
        }
        clear_interruption();
        let (running, player, loading) = RT.with(|rt| {
            let mut rt = rt.borrow_mut();
            (
                rt.task.is_some(),
                rt.player.clone(),
                rt.resume_loading.take(),
            )
        });
        if running {
            set_status(AudioStatus::Loading);
            if let Some(resume) = loading {
                let _ = resume.send(());
            }
            if let Some(shared) = player {
                #[cfg(not(target_os = "ios"))]
                shared.borrow().play();
                #[cfg(target_os = "ios")]
                {
                    let generation = RT.with(|rt| rt.borrow().generation);
                    spawn(async move {
                        let active = media_session::activate().await;
                        if live(generation) && status_now() == AudioStatus::Loading {
                            if active {
                                shared.borrow().play();
                            } else {
                                set_status(AudioStatus::Paused);
                            }
                        }
                    });
                }
            }
            return;
        }
        if state().with_untracked(|s| s.queue.is_some()) {
            run_queue();
        }
    }

    pub fn pause(self) {
        clear_interruption();
        self.pause_playback();
    }

    fn pause_playback(self) {
        let shared = RT.with(|rt| rt.borrow().player.clone());
        if let Some(shared) = shared {
            shared.borrow().pause();
        }
        if matches!(status_now(), AudioStatus::Playing | AudioStatus::Loading) {
            set_status(AudioStatus::Paused);
        }
    }

    pub fn toggle(self) {
        if matches!(status_now(), AudioStatus::Playing | AudioStatus::Loading) {
            self.pause();
            return;
        }
        self.play();
    }

    fn move_to(self, next: Option<PlayQueue>) {
        let Some(next) = next else {
            return;
        };
        state().update(|s| s.queue = Some(next));
        persist();
        run_queue();
    }

    fn with_queue<R>(self, f: impl FnOnce(&PlayQueue) -> Option<R>) -> Option<R> {
        state().with_untracked(|s| s.queue.as_ref().and_then(f))
    }

    pub fn next(self) {
        self.move_to(self.with_queue(|q| q.step(true)));
    }

    pub fn prev(self) {
        self.move_to(self.with_queue(|q| q.step(false)));
    }

    pub fn next_surah(self) {
        if let Some(i) = self.with_queue(|q| q.surah_boundary(true)) {
            self.jump_to(i);
        }
    }

    pub fn prev_surah(self) {
        if let Some(i) = self.with_queue(|q| q.surah_boundary(false)) {
            self.jump_to(i);
        }
    }

    pub fn jump_to(self, index: usize) {
        self.move_to(self.with_queue(|q| q.at(index)));
    }

    /// Seconds into the current ayah, clamped to its length.
    pub fn seek(self, sec: f64) {
        if !sec.is_finite() {
            return;
        }
        let (shared, start) = RT.with(|rt| {
            let rt = rt.borrow();
            (rt.player.clone(), rt.start_sec)
        });
        let Some(shared) = shared else {
            return;
        };
        let span = progress().with_untracked(|p| p.duration).max(0.0);
        let at = start + sec.clamp(0.0, span);
        shared.borrow().seek(Duration::from_secs_f64(at));
    }

    fn seek_by(self, sec: f64) {
        self.seek(progress().with_untracked(|p| p.position) + sec);
    }

    pub fn set_rate(self, value: f64) {
        let rate = nearest_rate(value);
        state().update(|s| s.rate = rate);
        let shared = RT.with(|rt| rt.borrow().player.clone());
        if let Some(shared) = shared {
            let player = shared.borrow();
            let mut settings = player.settings();
            settings.rate = rate;
            player.set_settings(settings);
        }
        persist();
    }

    pub fn set_panel_open(self, open: bool) {
        state().update(|s| s.panel_open = open);
    }

    /// Opens the full player with the repeat panel set to this range.
    pub fn request_repeat(self, surah: u16, from: u16, to: u16) {
        state().update(|s| {
            let seq = s.repeat_request.map_or(0, |r| r.seq) + 1;
            s.repeat_request = Some(RepeatRequest {
                surah,
                from,
                to,
                seq,
            });
            s.panel_open = true;
        });
    }

    /// Retries the current ayah after a failure.
    pub fn retry(self) {
        if state().with_untracked(|s| s.queue.is_some()) {
            run_queue();
        }
    }

    /// Stops playback and any repeat run; keeps the queue.
    pub fn stop(self) {
        cancel();
        progress().set(Progress::default());
        state().update(|s| {
            s.repeat_step = None;
            s.metadata = None;
            s.status = if s.queue.is_some() {
                AudioStatus::Paused
            } else {
                AudioStatus::Idle
            };
        });
    }

    /// `startRepeat`: false when the plan is invalid.
    pub fn start_repeat(self, recording_id: &str, input: RepeatPlanInput, ayah_count: u16) -> bool {
        let Some(recording) = catalogue().recording_by_id(recording_id).cloned() else {
            return false;
        };
        let Some(plan) = normalize_plan(input, ayah_count) else {
            return false;
        };
        state().update(|s| s.recording_id = Some(recording.id.clone()));
        let run = RepeatRun::new(plan_steps(&plan), plan.delay_ms);
        start(move |generation| {
            state().update(|s| s.awake = true);
            Box::pin(async move {
                drive_repeat(generation, recording, run).await;
                if live(generation) {
                    state().update(|s| s.repeat_step = None);
                    release_wake_lock();
                }
                finish(generation);
            })
        });
        true
    }

    pub fn stop_repeat(self) {
        if state().with_untracked(|s| s.repeat_step.is_none()) {
            return;
        }
        self.stop();
    }

    /// `cacheQueue`: saves every file of the queue for offline listening.
    pub async fn cache_queue(self) -> CacheResult {
        let recording = current_recording();
        let queue = state().with_untracked(|s| s.queue.clone());
        let (Some(recording), Some(queue)) = (recording, queue) else {
            return CacheResult::Failed;
        };
        if offline::admit_recording(&recording) != CacheResult::Ok {
            return CacheResult::Failed;
        }
        let mut urls: Vec<String> = Vec::new();
        for item in &queue.items {
            let at = AyahRef {
                surah: item.surah,
                ayah: item.ayah,
            };
            if let Some(resolved) = resolve_ayah_audio(&recording, at, None)
                && !urls.contains(&resolved.url)
            {
                urls.push(resolved.url);
            }
        }
        global::<Caching>().set(Caching(true));
        let mut result = CacheResult::Ok;
        for url in &urls {
            result = player::cache_file(url).await;
            if result != CacheResult::Ok {
                break;
            }
        }
        global::<Caching>().set(Caching(false));
        result
    }
}

#[cfg(test)]
mod media_tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    pub(super) static DEV_TEMPLATE: OnceLock<&str> = OnceLock::new();

    #[component]
    fn MediaProbe() -> impl IntoElement {
        let audio = audio_store();
        audio.install();
        view()
            .child(crate::ui::button::button("Start queue", move || {
                assert!(audio.play_queue(
                    "dev",
                    &[QueueSegment {
                        surah: 1,
                        from: 1,
                        to: 2
                    }]
                ));
            }))
            .child(crate::ui::button::button("Start repeat", move || {
                assert!(audio.start_repeat(
                    "dev",
                    RepeatPlanInput {
                        surah: 1,
                        from: 1.0,
                        to: 1.0,
                        ayah_repeat: 2.0,
                        set_repeat: 1.0,
                        delay_ms: 0.0,
                    },
                    7,
                ));
            }))
            .child(text(move || {
                let verse = audio.playing_verse().map_or(0, |(_, ayah)| ayah);
                format!("{:?}:{verse}", audio.status())
            }))
            .child(text(move || {
                format!("repeat-awake:{}", state().with(|s| s.awake))
            }))
    }

    #[test]
    fn queue_repeat_and_media_commands_drive_the_player() -> Result<(), String> {
        DEV_TEMPLATE
            .set("https://audio.parity.test/{surah}{ayah}.mp3")
            .unwrap();
        let mut app = Headless::start(EngineConfig::new(Root::of::<MediaProbe>()))
            .map_err(|e| e.to_string())?;
        app.wait_for("role:button[Start queue]")?;
        app.press("role:button[Start queue]")?;
        app.wait_for("text:Playing:1")?;
        send_command(Command::Pause);
        app.wait_for("text:Paused:1")?;
        send_command(Command::Play);
        app.wait_for("text:Playing:1")?;
        app.end_audio()?;
        app.wait_for("text:Playing:2")?;
        assert!(app.audio_calls().iter().any(|call| {
            call.command == "open" && call.src == "https://audio.parity.test/001002.mp3"
        }));
        app.press("role:button[Start repeat]")?;
        app.wait_for("text:Playing:1")?;
        app.wait_for("text:repeat-awake:true")?;
        let opened = |app: &Headless| {
            app.audio_calls()
                .iter()
                .filter(|call| {
                    call.command == "open" && call.src == "https://audio.parity.test/001001.mp3"
                })
                .count()
        };
        let first = opened(&app);
        app.end_audio()?;
        for _ in 0..40 {
            if opened(&app) == first + 1 {
                break;
            }
            app.run_for(Duration::from_millis(50))?;
        }
        assert_eq!(opened(&app), first + 1);
        app.end_audio()?;
        app.wait_for("text:repeat-awake:false")?;
        app.wait_for("text:Idle:0")?;
        Ok(())
    }

    #[test]
    fn interruption_only_resumes_playback_once_and_an_explicit_pause_revokes_it() {
        let mut interruption = Interruption::default();
        assert!(!interruption.begin(AudioStatus::Paused));
        assert!(!interruption.clear());

        assert!(interruption.begin(AudioStatus::Loading));
        assert!(!interruption.begin(AudioStatus::Paused));
        assert!(interruption.clear());
        assert!(!interruption.clear());

        assert!(interruption.begin(AudioStatus::Playing));
        interruption.clear();
        assert!(!interruption.clear());
    }
}
