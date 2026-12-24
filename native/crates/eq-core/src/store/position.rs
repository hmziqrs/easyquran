use std::collections::HashSet;

use rusqlite::Connection;

use super::{
    StoreError,
    rows::{kv_get, kv_keys_with_prefix, kv_remove, kv_remove_prefix, kv_set},
};
use crate::sync::SyncDomain;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Position {
    pub since: i64,
    pub after: i64,
    pub base: i64,
    pub sweep: bool,
    pub history: bool,
    pub epoch: Option<String>,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            since: 0,
            after: -1,
            base: 0,
            sweep: false,
            history: false,
            epoch: None,
        }
    }
}

fn key(domain: SyncDomain, field: &str) -> String {
    format!("sync.{}.{field}", domain.key())
}

fn seen_prefix(domain: SyncDomain) -> String {
    key(domain, "seen.")
}

pub(crate) fn mark_pulled(
    conn: &Connection,
    domain: SyncDomain,
    id: &str,
) -> Result<(), StoreError> {
    kv_set(conn, &format!("{}{id}", seen_prefix(domain)), "1")
}

pub(crate) fn pulled_ids(
    conn: &Connection,
    domain: SyncDomain,
) -> Result<HashSet<String>, StoreError> {
    let prefix = seen_prefix(domain);
    Ok(kv_keys_with_prefix(conn, &prefix)?
        .into_iter()
        .map(|k| k[prefix.len()..].to_owned())
        .collect())
}

pub(crate) fn forget_pulled(conn: &Connection, domain: SyncDomain) -> Result<(), StoreError> {
    kv_remove_prefix(conn, &seen_prefix(domain))
}

impl Position {
    pub(crate) fn load(conn: &Connection, domain: SyncDomain) -> Result<Self, StoreError> {
        let num = |field: &str, fallback: i64| -> Result<i64, StoreError> {
            Ok(kv_get(conn, &key(domain, field))?
                .and_then(|v| v.parse().ok())
                .unwrap_or(fallback))
        };
        Ok(Self {
            since: num("since", 0)?.max(0),
            after: num("after", -1)?.max(-1),
            base: num("base", 0)?.max(0),
            sweep: num("sweep", 0)? == 1,
            history: num("history", 0)? == 1,
            epoch: kv_get(conn, &key(domain, "epoch"))?.filter(|e| !e.is_empty()),
        })
    }

    pub(crate) fn save(&self, conn: &Connection, domain: SyncDomain) -> Result<(), StoreError> {
        kv_set(conn, &key(domain, "since"), &self.since.to_string())?;
        kv_set(conn, &key(domain, "after"), &self.after.to_string())?;
        kv_set(conn, &key(domain, "base"), &self.base.to_string())?;
        for (field, on) in [("sweep", self.sweep), ("history", self.history)] {
            if on {
                kv_set(conn, &key(domain, field), "1")?;
            } else {
                kv_remove(conn, &key(domain, field))?;
            }
        }
        match &self.epoch {
            Some(epoch) => kv_set(conn, &key(domain, "epoch"), epoch),
            None => kv_remove(conn, &key(domain, "epoch")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageMeta {
    pub server_time: Option<i64>,
    pub sync_epoch: Option<String>,
    pub rev: i64,
    pub latest_rev: i64,
    pub more: bool,
    pub tombstone_floor: i64,
    pub history: bool,
}

impl PageMeta {
    pub(crate) fn decode(round: &serde_json::Value) -> Self {
        let num = |k: &str| round.get(k).and_then(serde_json::Value::as_i64);
        Self {
            server_time: num("serverTime"),
            sync_epoch: round
                .get("syncEpoch")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            rev: num("rev").unwrap_or(0).max(0),
            latest_rev: num("latestRev").unwrap_or(0).max(0),
            more: round.get("more").and_then(serde_json::Value::as_bool) == Some(true),
            tombstone_floor: num("tombstoneFloor").unwrap_or(0).max(0),
            history: round.get("history").and_then(serde_json::Value::as_bool) == Some(true),
        }
    }

    pub(crate) fn whole_history(&self, position: &Position) -> bool {
        self.history && (position.after < 0 || position.history)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageVerdict {
    pub restored: bool,
    pub below_floor: bool,
}

impl PageVerdict {
    pub(crate) fn of(position: &Position, meta: &PageMeta) -> Self {
        let epoch_changed = position.epoch.is_some() && meta.sync_epoch != position.epoch;
        let ahead = position.since > meta.latest_rev;
        Self {
            restored: epoch_changed || ahead,
            below_floor: position.since > 0 && position.since < meta.tombstone_floor,
        }
    }

    pub(crate) fn reset(self) -> bool {
        self.restored || self.below_floor
    }

    pub(crate) fn sweeping(self, position: &Position) -> bool {
        !self.reset() && position.since == 0 && (position.after < 0 || position.sweep)
    }

    pub(crate) fn completes_full_pull(self, position: &Position, meta: &PageMeta) -> bool {
        !self.reset() && position.since == 0 && !meta.more
    }

    pub(crate) fn next(self, position: &Position, meta: &PageMeta) -> Position {
        let epoch = meta.sync_epoch.clone().or_else(|| position.epoch.clone());
        if self.reset() {
            return Position {
                epoch,
                ..Position::default()
            };
        }
        if position.since > 0 {
            return Position {
                since: meta.rev,
                epoch,
                ..Position::default()
            };
        }
        let base = if position.after < 0 {
            meta.latest_rev
        } else {
            position.base
        };
        if meta.more {
            return Position {
                after: meta.rev,
                base,
                sweep: self.sweeping(position),
                history: meta.whole_history(position),
                epoch,
                ..Position::default()
            };
        }
        Position {
            since: base,
            epoch,
            ..Position::default()
        }
    }
}
