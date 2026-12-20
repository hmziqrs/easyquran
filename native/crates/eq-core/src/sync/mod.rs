pub mod clock;
pub mod engine;
pub mod ids;
pub mod round_status;
pub mod transport;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SyncDomain {
    Bookmarks,
    Sessions,
    Preferences,
}

impl SyncDomain {
    pub const ALL: [SyncDomain; 3] = [
        SyncDomain::Bookmarks,
        SyncDomain::Sessions,
        SyncDomain::Preferences,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SyncDomain::Bookmarks => "bookmarks",
            SyncDomain::Sessions => "sessions",
            SyncDomain::Preferences => "preferences",
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            SyncDomain::Bookmarks => crate::store::bookmarks::SYNC_PATH,
            SyncDomain::Sessions => crate::store::sessions::SYNC_PATH,
            SyncDomain::Preferences => crate::store::preferences::SYNC_PATH,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SyncDomain::Bookmarks => "bookmarks sync",
            SyncDomain::Sessions => "reading-session sync",
            SyncDomain::Preferences => "preference sync",
        }
    }

    pub fn mismatch_message(self) -> &'static str {
        match self {
            SyncDomain::Bookmarks => crate::store::bookmarks::MISMATCH_MESSAGE,
            SyncDomain::Sessions => crate::store::sessions::MISMATCH_MESSAGE,
            SyncDomain::Preferences => crate::store::preferences::MISMATCH_MESSAGE,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoundApplied {
    pub more: bool,
    pub settings: Vec<(String, Value)>,
}
