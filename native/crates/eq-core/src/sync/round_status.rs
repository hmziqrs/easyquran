use serde_json::{Value, json};

use crate::net::NetError;

pub const SYNC_PROTOCOL: u32 = 1;
const DEFAULT_RETRY_AFTER_S: u64 = 60;
const ACCOUNT_CHANGED: &str = "account_changed";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientInfo {
    pub platform: String,
    pub app_version: String,
}

impl ClientInfo {
    pub fn to_json(&self) -> Value {
        json!({
            "protocol": SYNC_PROTOCOL,
            "platform": self.platform.chars().take(16).collect::<String>(),
            "appVersion": self.app_version.chars().take(32).collect::<String>(),
        })
    }
}

impl Default for ClientInfo {
    fn default() -> Self {
        Self {
            platform: "native".into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundFailure {
    Paused { status: u16, account_mismatch: bool },
    UpgradeRequired,
    RetryAfter { seconds: u64 },
    SnapshotTooLarge { message: String },
    Failed { message: String, offline: bool },
}

impl RoundFailure {
    pub fn message(&self) -> String {
        match self {
            RoundFailure::Paused { status, .. } => format!("sync paused ({status})"),
            RoundFailure::UpgradeRequired => "sync paused: update required".into(),
            RoundFailure::RetryAfter { seconds } => format!("sync rate limited ({seconds}s)"),
            RoundFailure::SnapshotTooLarge { message } | RoundFailure::Failed { message, .. } => {
                message.clone()
            }
        }
    }
}

pub fn classify(label: &str, mismatch_message: &str, error: &NetError) -> RoundFailure {
    let Some(http) = error.as_http() else {
        return match error {
            NetError::Offline(_) => RoundFailure::Failed {
                message: "offline".into(),
                offline: true,
            },
            other => RoundFailure::Failed {
                message: format!("{label} failed: {other}"),
                offline: false,
            },
        };
    };
    match http.status {
        401 => RoundFailure::Paused {
            status: 401,
            account_mismatch: false,
        },
        403 => RoundFailure::Paused {
            status: 403,
            account_mismatch: http.reason.as_deref() == Some(ACCOUNT_CHANGED)
                || http.message.as_deref() == Some(mismatch_message),
        },
        426 => RoundFailure::UpgradeRequired,
        429 => RoundFailure::RetryAfter {
            seconds: http.retry_after.unwrap_or(DEFAULT_RETRY_AFTER_S),
        },
        507 => RoundFailure::SnapshotTooLarge {
            message: format!(
                "{label} failed (507): the library is larger than a full sync can send"
            ),
        },
        status => RoundFailure::Failed {
            message: format!("{label} failed ({status})"),
            offline: false,
        },
    }
}

pub fn merged_dirty(
    a: (bool, &[Option<String>]),
    b: (bool, &[Option<String>]),
    merged: &[Option<String>],
) -> bool {
    let (a_dirty, a_stamps) = a;
    let (b_dirty, b_stamps) = b;
    let same = a_stamps
        .iter()
        .enumerate()
        .all(|(i, s)| b_stamps.get(i) == Some(s));
    if same {
        return a_dirty && b_dirty;
    }
    let contributes = |x: &[Option<String>], y: &[Option<String>]| {
        merged
            .iter()
            .enumerate()
            .any(|(i, s)| x.get(i) == Some(s) && y.get(i) != Some(s))
    };
    (a_dirty && contributes(a_stamps, b_stamps)) || (b_dirty && contributes(b_stamps, a_stamps))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(status: u16, body: Value) -> RoundFailure {
        let message = body
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let err = NetError::http(status, None, message);
        classify("bookmarks sync", "Bookmark sync account changed", &err)
    }

    #[test]
    fn maps_every_status_in_the_table() {
        assert_eq!(
            failure(401, Value::Null),
            RoundFailure::Paused {
                status: 401,
                account_mismatch: false
            }
        );
        assert_eq!(
            failure(403, json!({"message": "Bookmark sync account changed"})),
            RoundFailure::Paused {
                status: 403,
                account_mismatch: true
            }
        );
        assert_eq!(failure(426, Value::Null), RoundFailure::UpgradeRequired);
        assert_eq!(
            failure(429, Value::Null),
            RoundFailure::RetryAfter { seconds: 60 }
        );
        assert!(matches!(
            failure(507, Value::Null),
            RoundFailure::SnapshotTooLarge { .. }
        ));
        for status in [400, 404, 500, 503] {
            assert!(matches!(
                failure(status, Value::Null),
                RoundFailure::Failed { offline: false, .. }
            ));
        }
        assert_eq!(
            classify("x", "y", &NetError::Offline("timeout".into())),
            RoundFailure::Failed {
                message: "offline".into(),
                offline: true
            }
        );
    }

    #[test]
    fn reads_an_account_change_from_the_reason_alone() {
        let refused = |reason: &str| {
            let err = NetError::Http(crate::net::HttpFailure {
                status: 403,
                retry_after: None,
                message: None,
                reason: Some(reason.to_owned()),
            });
            classify("bookmarks sync", "Bookmark sync account changed", &err)
        };
        let paused = |account_mismatch| RoundFailure::Paused {
            status: 403,
            account_mismatch,
        };
        assert_eq!(refused("account_changed"), paused(true));
        assert_eq!(refused("banned"), paused(false));
    }

    #[test]
    fn dirty_is_or_except_an_ack_is_final_for_its_stamps() {
        let s = |v: &str| Some(v.to_string());
        let one = [s("a")];
        let two = [s("b")];
        assert!(!merged_dirty((true, &one), (false, &one), &one));
        assert!(merged_dirty((true, &one), (true, &one), &one));
        assert!(merged_dirty((true, &two), (false, &one), &two));
        assert!(!merged_dirty((true, &one), (false, &two), &two));
    }
}
