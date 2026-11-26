//! MPRIS on the session bus, on a thread of its own: without a bus the
//! thread ends and nothing is shown.

use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Instant,
};

use zbus::{
    blocking::{Connection, connection},
    interface,
    object_server::SignalEmitter,
    zvariant::{ObjectPath, Value},
};

use super::{Command, Labels, NowPlaying, Sink};

const NAME: &str = "org.mpris.MediaPlayer2.easyquran";
const PATH: &str = "/org/mpris/MediaPlayer2";
fn track(now: &NowPlaying) -> ObjectPath<'static> {
    let id = format!("/fyi/easyquran/track/{}", now.metadata.track_id);
    ObjectPath::try_from(id).expect("numeric track id")
}

static UPDATES: OnceLock<Sender<Option<NowPlaying>>> = OnceLock::new();

struct Root;

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {}

    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &str {
        crate::APP_NAME
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct Player {
    sink: Arc<Sink>,
    now: Option<NowPlaying>,
    /// When `now` was shown: clients extrapolate from `Position`.
    since: Instant,
}

impl Player {
    fn position_now(&self) -> f64 {
        match &self.now {
            Some(now) if now.playing => {
                let position =
                    now.position + self.since.elapsed().as_secs_f64() * f64::from(now.rate);
                if now.duration > 0.0 {
                    position.min(now.duration)
                } else {
                    position
                }
            }
            Some(now) => now.position,
            None => 0.0,
        }
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn play(&self) {
        if self.can_play() {
            (self.sink)(Command::Play);
        }
    }

    fn pause(&self) {
        if self.can_pause() {
            (self.sink)(Command::Pause);
        }
    }

    fn play_pause(&self) {
        if self.can_play() {
            (self.sink)(Command::Toggle);
        }
    }

    fn stop(&self) {
        if self.can_control() {
            (self.sink)(Command::Stop);
        }
    }

    fn previous(&self) {
        if self.can_go_previous() {
            (self.sink)(Command::Previous);
        }
    }

    fn next(&self) {
        if self.can_go_next() {
            (self.sink)(Command::Next);
        }
    }

    fn seek(&self, offset: i64) {
        if self.can_seek() && offset != 0 {
            (self.sink)(Command::Seek(offset as f64 / 1_000_000.0));
        }
    }

    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        if let Some(now) = &self.now
            && track(now) == track_id
            && (0..=micros(now.duration)).contains(&position)
            && self.can_seek()
        {
            (self.sink)(Command::SetPosition {
                track_id: now.metadata.track_id,
                seconds: position as f64 / 1_000_000.0,
            });
        }
    }

    fn open_uri(&self, _uri: &str) {}

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        match &self.now {
            Some(now) if now.playing => "Playing",
            Some(_) => "Paused",
            None => "Stopped",
        }
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.now.as_ref().map_or(1.0, |now| f64::from(now.rate))
    }

    #[zbus(property)]
    fn set_rate(&self, rate: f64) -> zbus::fdo::Result<()> {
        if !rate.is_finite() || !(self.minimum_rate()..=self.maximum_rate()).contains(&rate) {
            return Err(zbus::fdo::Error::InvalidArgs(
                "Unsupported playback rate".into(),
            ));
        }
        (self.sink)(Command::Rate(rate));
        Ok(())
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        f64::from(eq_core::audio::policy::PLAYBACK_RATES[0])
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        f64::from(
            eq_core::audio::policy::PLAYBACK_RATES
                .last()
                .copied()
                .unwrap_or(1.0),
        )
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Value<'static>> {
        let Some(now) = &self.now else {
            return HashMap::new();
        };
        let data = &now.metadata;
        let mut map = HashMap::from([
            ("mpris:trackid".to_owned(), Value::from(track(now))),
            ("xesam:title".to_owned(), Value::from(data.title.clone())),
            (
                "xesam:artist".to_owned(),
                Value::from(vec![data.artist.clone()]),
            ),
            ("xesam:album".to_owned(), Value::from(data.album.clone())),
        ]);
        if now.duration > 0.0 {
            map.insert("mpris:length".to_owned(), Value::from(micros(now.duration)));
        }
        map
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        1.0
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(self.position_now())
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.can_next)
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.can_previous)
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.now.is_some()
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.now.is_some()
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.duration > 0.0)
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn can_control(&self) -> bool {
        true
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}

fn micros(seconds: f64) -> i64 {
    (seconds * 1_000_000.0) as i64
}

pub fn install(sink: Sink, _: &Labels) {
    let (tx, rx) = channel();
    if UPDATES.set(tx).is_err() {
        return;
    }
    let spawned = thread::Builder::new()
        .name("eq-mpris".to_owned())
        .spawn(move || {
            if let Err(error) = serve(Arc::new(sink), &rx) {
                log::info!("audio: no MPRIS: {error}");
            }
        });
    if let Err(error) = spawned {
        log::warn!("audio: no MPRIS thread: {error}");
    }
}

/// On the bus while something plays: a player that shows nothing is not
/// listed.
fn serve(sink: Arc<Sink>, updates: &Receiver<Option<NowPlaying>>) -> zbus::Result<()> {
    let connection = connection::Builder::session()?
        .serve_at(PATH, Root)?
        .serve_at(
            PATH,
            Player {
                sink,
                now: None,
                since: Instant::now(),
            },
        )?
        .build()?;
    let mut named = false;
    while let Ok(now) = updates.recv() {
        if now.is_some() && !named {
            connection.request_name(NAME)?;
            named = true;
        }
        let gone = now.is_none();
        show(&connection, now)?;
        if gone && named {
            connection.release_name(NAME)?;
            named = false;
        }
    }
    Ok(())
}

fn show(connection: &Connection, now: Option<NowPlaying>) -> zbus::Result<()> {
    let player = connection.object_server().interface::<_, Player>(PATH)?;
    let seeked = {
        let mut player = player.get_mut();
        let seeked = player
            .now
            .as_ref()
            .zip(now.as_ref())
            .and_then(|(old, new)| {
                (old.metadata.track_id == new.metadata.track_id
                    && (player.position_now() - new.position).abs() >= 1.0)
                    .then(|| micros(new.position))
            });
        player.now = now;
        player.since = Instant::now();
        seeked
    };
    let emitter = player.signal_emitter();
    let player = player.get();
    async_io::block_on(async {
        player.playback_status_changed(emitter).await?;
        player.rate_changed(emitter).await?;
        player.metadata_changed(emitter).await?;
        player.can_go_next_changed(emitter).await?;
        player.can_go_previous_changed(emitter).await?;
        player.can_play_changed(emitter).await?;
        player.can_pause_changed(emitter).await?;
        player.can_seek_changed(emitter).await?;
        if let Some(position) = seeked {
            Player::seeked(emitter, position).await?;
        }
        Ok(())
    })
}

pub fn update(now: Option<&NowPlaying>) {
    if let Some(updates) = UPDATES.get() {
        let _ = updates.send(now.cloned());
    }
}
