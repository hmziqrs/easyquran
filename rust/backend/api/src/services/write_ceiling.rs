use std::time::Duration;

use chrono::{DateTime, Utc};
use rux_request_gate::{GateError, InMemoryStore, RateLimitStore};
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, Statement, Value};
use tracing::warn;

use crate::error::{ErrorCode, ErrorResponse};
use crate::services::rate_limit_store::{key_class, LEDGER_RETENTION_CLASS, LEDGER_RETENTION_SECS};

pub const DAILY_WRITE_CEILING: u64 = 5_000;
pub const CEILING_EVENT: &str = "daily_ceiling";
const CEILING_SCOPE: &str = "day";
const DAY_FALLBACK_SECS: u64 = 86_400;

pub fn writes_key(user_id: i32) -> String {
    format!("writes:user:{user_id}")
}

pub fn secs_until_midnight_utc(now: DateTime<Utc>) -> u64 {
    let Some(next) = now
        .date_naive()
        .succ_opt()
        .and_then(|day| day.and_hms_opt(0, 0, 0))
    else {
        return DAY_FALLBACK_SECS;
    };
    (next.and_utc() - now).num_seconds().max(1) as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charge {
    pub accepted: bool,
    pub retry_after: u64,
    pub transition: bool,
}

pub async fn charge(
    store: &InMemoryStore,
    user_id: i32,
    now: DateTime<Utc>,
) -> Result<Charge, GateError> {
    let window = Duration::from_secs(secs_until_midnight_utc(now));
    let (count, ttl) = store.incr_expire(&writes_key(user_id), window).await?;
    let accepted = count <= DAILY_WRITE_CEILING;
    Ok(Charge {
        accepted,
        retry_after: ttl.max(1),
        transition: !accepted && count == DAILY_WRITE_CEILING + 1,
    })
}

#[derive(Debug, Default)]
pub struct CeilingLedger {
    transitioned: bool,
}

impl CeilingLedger {
    pub async fn charge(
        &mut self,
        store: &InMemoryStore,
        user_id: i32,
        now: DateTime<Utc>,
    ) -> Result<Charge, ErrorResponse> {
        let charge = charge(store, user_id, now)
            .await
            .map_err(|_| ErrorResponse::new(ErrorCode::ServiceUnavailable))?;
        self.transitioned |= charge.transition;
        Ok(charge)
    }

    pub async fn settle(self, db: &DatabaseConnection, user_id: i32, now: DateTime<Utc>) {
        if !self.transitioned {
            return;
        }
        if let Err(err) = record_transition(db, user_id, now).await {
            warn!(error = %err, "daily write ceiling ledger write failed (non-fatal)");
        }
    }
}

pub fn ceiling_error(retry_after: u64) -> ErrorResponse {
    ErrorResponse::new(ErrorCode::RateLimited)
        .with_message("Daily sync limit reached. Changes resume after midnight UTC.")
        .with_retry_after(retry_after)
}

pub async fn record_transition(
    db: &DatabaseConnection,
    user_id: i32,
    now: DateTime<Utc>,
) -> Result<(), DbErr> {
    let key = writes_key(user_id);
    let day_start = now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .map_or(0, |midnight| midnight.and_utc().timestamp());
    let issued_at = now.timestamp();
    db.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "INSERT INTO rate_limit_events \
         (key, key_class, scope, event, issued_at, expires_at, retention_class) \
         SELECT ?, ?, ?, ?, ?, ?, ? \
         WHERE NOT EXISTS (SELECT 1 FROM rate_limit_events \
                           WHERE key = ? AND event = ? AND issued_at >= ?)",
        vec![
            Value::from(key.clone()),
            Value::from(key_class(&key)),
            Value::from(CEILING_SCOPE),
            Value::from(CEILING_EVENT),
            Value::from(issued_at),
            Value::from(issued_at + LEDGER_RETENTION_SECS),
            Value::from(LEDGER_RETENTION_CLASS),
            Value::from(key),
            Value::from(CEILING_EVENT),
            Value::from(day_start),
        ],
    ))
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 6, h, m, s).unwrap()
    }

    #[test]
    fn midnight_countdown_runs_to_next_utc_day() {
        assert_eq!(secs_until_midnight_utc(at(0, 0, 0)), 86_400);
        assert_eq!(secs_until_midnight_utc(at(23, 59, 59)), 1);
        assert_eq!(secs_until_midnight_utc(at(12, 0, 0)), 43_200);
    }

    #[test]
    fn writes_key_is_per_user() {
        assert_eq!(writes_key(7), "writes:user:7");
        assert_ne!(writes_key(7), writes_key(8));
    }

    #[tokio::test]
    async fn ceiling_admits_exactly_the_quota_then_refuses_with_one_transition() {
        let store = InMemoryStore::default();
        let now = at(10, 0, 0);
        let mut accepted = 0u64;
        let mut transitions = 0u64;
        for _ in 0..(DAILY_WRITE_CEILING + 3) {
            let c = charge(&store, 1, now).await.unwrap();
            if c.accepted {
                accepted += 1;
            }
            if c.transition {
                transitions += 1;
            }
            assert!(c.retry_after >= 1);
        }
        assert_eq!(accepted, DAILY_WRITE_CEILING);
        assert_eq!(transitions, 1, "the first refusal is the only transition");
    }

    #[tokio::test]
    async fn ceiling_is_per_user() {
        let store = InMemoryStore::default();
        let now = at(10, 0, 0);
        for _ in 0..DAILY_WRITE_CEILING {
            charge(&store, 1, now).await.unwrap();
        }
        assert!(!charge(&store, 1, now).await.unwrap().accepted);
        assert!(charge(&store, 2, now).await.unwrap().accepted);
    }

    #[tokio::test]
    async fn ledger_collects_transition_across_charges() {
        let store = InMemoryStore::default();
        let now = at(10, 0, 0);
        let mut ledger = CeilingLedger::default();
        for _ in 0..DAILY_WRITE_CEILING {
            assert!(ledger.charge(&store, 3, now).await.unwrap().accepted);
        }
        assert!(!ledger.transitioned, "reaching the quota is not a refusal");
        assert!(!ledger.charge(&store, 3, now).await.unwrap().accepted);
        assert!(ledger.transitioned);
    }

    #[test]
    fn ceiling_error_is_429_with_retry_after() {
        let err = ceiling_error(120);
        assert_eq!(err.code, ErrorCode::RateLimited);
        assert_eq!(err.retry_after, Some(120));
    }
}
