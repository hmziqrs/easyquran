#[cfg_attr(
    any(target_os = "macos", target_os = "ios"),
    path = "media_session/apple.rs"
)]
#[cfg_attr(target_os = "android", path = "media_session/android.rs")]
#[cfg_attr(target_os = "windows", path = "media_session/windows.rs")]
#[cfg_attr(target_os = "linux", path = "media_session/linux.rs")]
#[cfg_attr(
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "windows",
        target_os = "linux"
    )),
    path = "media_session/unsupported.rs"
)]
mod platform;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Play,
    Pause,
    Toggle,
    Previous,
    Next,
    SeekBackward,
    SeekForward,
    Stop,
    Interrupt,
    ResumeInterruption,
    #[cfg(target_os = "linux")]
    Seek(f64),
    #[cfg(target_os = "linux")]
    SetPosition {
        track_id: u64,
        seconds: f64,
    },
    #[cfg(target_os = "linux")]
    Rate(f64),
}

impl Command {
    #[cfg(target_os = "android")]
    pub fn from_number(n: i32) -> Option<Self> {
        use Command::*;
        [
            Play,
            Pause,
            Toggle,
            Previous,
            Next,
            SeekBackward,
            SeekForward,
            Stop,
            Interrupt,
            ResumeInterruption,
        ]
        .get(usize::try_from(n).ok()?)
        .copied()
    }
}

pub type Sink = Box<dyn Fn(Command) + Send + Sync>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    #[cfg(target_os = "linux")]
    pub track_id: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NowPlaying {
    pub metadata: Metadata,
    pub playing: bool,
    #[cfg(target_os = "android")]
    pub loading: bool,
    #[cfg(target_os = "android")]
    pub interrupted: bool,
    pub position: f64,
    pub duration: f64,
    pub rate: f32,
    pub can_previous: bool,
    pub can_next: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Labels {
    pub channel: String,
    pub play: String,
    pub pause: String,
    pub previous: String,
    pub next: String,
}

pub fn install(sink: Sink, labels: &Labels) {
    platform::install(sink, labels);
}

pub fn update(now: Option<&NowPlaying>) {
    platform::update(now);
}

#[cfg(target_os = "ios")]
pub use platform::activate;
