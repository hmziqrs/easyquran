use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sea_orm::{
    ColumnTrait, ConnectOptions, ConnectionTrait, Database, DatabaseBackend, DatabaseConnection,
    DbErr, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set, Statement, TransactionTrait,
};
use serde_json::json;
use tracing::{error, info, warn};

use crate::db::sea_models::{erasure_receipt, job_run};
use crate::services::audit::{self, AuditAction, AuditEvent};
use crate::services::data_request::{self, ReplayAccount};
use crate::services::job_log::{self, OUTCOME_ERROR, OUTCOME_OK};
use crate::services::{legal_hold, operator_alert};
use crate::state::AppState;

pub const MODE_ENV: &str = "RETENTION_SWEEP_MODE";
pub const JOB: &str = "retention_sweep";
pub const CANARY_JOB: &str = "retention_canary";
pub const INTERVAL_SECS: u64 = 6 * 3_600;
pub const JITTER_MAX_SECS: u64 = 300;
pub const BATCH_SIZE: i64 = 500;
pub const MAX_BATCHES_PER_TABLE: usize = 20;
pub const TOMBSTONE_DAYS: i64 = 180;
const BATCH_PAUSE: Duration = Duration::from_millis(50);
const ACCOUNT_LIFETIME: &str = "account_lifetime";
pub const SUBJECT_KIND_USER: &str = "user";
const BOOKMARKS_DOMAIN: &str = "bookmarks";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    DryRun,
    Enforce,
}

impl Mode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dry_run" => Self::DryRun,
            "enforce" => Self::Enforce,
            _ => Self::Off,
        }
    }

    pub fn from_env() -> Self {
        Self::parse(&std::env::var(MODE_ENV).unwrap_or_default())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::DryRun => "dry_run",
            Self::Enforce => "enforce",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Expiry {
    ExpiresAt,
    AgeDays { expr: &'static str, days: i64 },
}

pub struct Hold {
    pub kind: &'static str,
    pub match_sql: &'static str,
}

pub struct Table {
    pub name: &'static str,
    pub expiry: Expiry,
    pub extra: Option<&'static str>,
    pub user_col: Option<&'static str>,
    pub hold: Option<Hold>,
    pub tombstone_domain: Option<&'static str>,
}

const TOMBSTONE_AGE: Expiry = Expiry::AgeDays {
    expr: "julianday(t.deleted_at)",
    days: TOMBSTONE_DAYS,
};

pub const TABLES: &[Table] = &[
    Table {
        name: "rate_limit_events",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: None,
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "job_runs",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: None,
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "newsletter_subscribers",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: None,
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "media_deletions",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: Some("uploader_id"),
        hold: Some(Hold {
            kind: "media",
            match_sql: "s.subject_id = CAST(t.media_id AS TEXT)",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "audit_logs",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: Some("user_id"),
        hold: Some(Hold {
            kind: "user",
            match_sql: "s.subject_id = t.resource_id AND t.resource_type = 'user'",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "erasure_receipts",
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: None,
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "data_requests",
        expiry: Expiry::ExpiresAt,
        extra: Some("t.closed_at IS NOT NULL"),
        user_col: None,
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "user_sessions",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.last_seen)",
            days: 90,
        },
        extra: Some(
            "t.revoked_at IS NOT NULL OR NOT EXISTS \
             (SELECT 1 FROM auth_session_binding b WHERE b.user_session_id = t.id)",
        ),
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "devices",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.last_seen_at)",
            days: 90,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "user_devices",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.last_seen_at)",
            days: 90,
        },
        extra: Some(
            "NOT EXISTS (SELECT 1 FROM user_sessions u \
             JOIN auth_session_binding b ON b.user_session_id = u.id \
             WHERE u.user_id = t.user_id AND u.device_id = t.id AND u.revoked_at IS NULL)",
        ),
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "post_views",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.created_at)",
            days: 90,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "reading_sessions",
        expiry: TOMBSTONE_AGE,
        extra: Some("t.deleted_at IS NOT NULL"),
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: Some("sessions"),
    },
    Table {
        name: "bookmarks",
        expiry: TOMBSTONE_AGE,
        extra: Some("t.deleted_at IS NOT NULL"),
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: Some(BOOKMARKS_DOMAIN),
    },
    Table {
        name: "bookmark_folders",
        expiry: TOMBSTONE_AGE,
        extra: Some(
            "t.deleted_at IS NOT NULL AND NOT EXISTS (SELECT 1 FROM bookmarks AS child \
             WHERE child.user_id = t.user_id AND child.folder_id = t.id)",
        ),
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: Some(BOOKMARKS_DOMAIN),
    },
    Table {
        name: "user_bans",
        expiry: Expiry::AgeDays {
            expr: "MAX(julianday(t.created_at), IFNULL(julianday(t.revoked_at), 0), IFNULL(julianday(t.expires_at), 0))",
            days: 365,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "enforcement_notices",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.created_at, 'unixepoch')",
            days: 365,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
    Table {
        name: "case_evidence",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.captured_at, 'unixepoch')",
            days: 365,
        },
        extra: None,
        user_col: None,
        hold: Some(Hold {
            kind: "",
            match_sql: "(s.subject_kind = t.kind AND s.subject_id = t.subject_id AND t.kind <> 'user') \
                OR (s.subject_kind = 'comment' AND s.subject_id = t.subject_id) \
                OR (s.subject_kind = 'user' AND EXISTS (SELECT 1 FROM case_evidence a \
                  WHERE a.subject_id = t.subject_id \
                  AND ((a.kind = 'comment' \
                    AND CAST(json_extract(a.snapshot, '$.user_id') AS TEXT) = s.subject_id) \
                  OR (a.kind = 'user' \
                    AND CAST(json_extract(a.snapshot, '$.id') AS TEXT) = s.subject_id)))) \
                OR (s.subject_kind = 'media' \
                  AND CAST(json_extract(t.snapshot, '$.avatar.id') AS TEXT) = s.subject_id) \
                OR h.case_ref = t.case_ref",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "reports",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.created_at)",
            days: 365,
        },
        extra: None,
        user_col: None,
        hold: Some(Hold {
            kind: "",
            match_sql: "s.subject_kind = t.target_kind AND s.subject_id = t.target_id",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "post_comments",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.updated_at)",
            days: 365,
        },
        extra: Some("t.hidden = 1"),
        user_col: Some("user_id"),
        hold: Some(Hold {
            kind: "comment",
            match_sql: "s.subject_id = CAST(t.id AS TEXT)",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "comment_flags",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.created_at)",
            days: 365,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: Some(Hold {
            kind: "comment",
            match_sql: "s.subject_id = CAST(t.comment_id AS TEXT)",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "appeals",
        expiry: Expiry::ExpiresAt,
        extra: Some("t.decided_at IS NOT NULL"),
        user_col: Some("user_id"),
        hold: Some(Hold {
            kind: "comment",
            match_sql: "s.subject_id = CAST((SELECT n.comment_id FROM enforcement_notices n \
                WHERE n.id = t.notice_id) AS TEXT)",
        }),
        tombstone_domain: None,
    },
    Table {
        name: "notifications",
        expiry: Expiry::AgeDays {
            expr: "julianday(t.created_at)",
            days: 365,
        },
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    },
];

pub(crate) fn hold_clause(kind: &str, match_sql: &str, now: i64) -> String {
    let kind_sql = if kind.is_empty() {
        String::new()
    } else {
        format!("s.subject_kind = '{kind}' AND ")
    };
    format!(
        " AND NOT EXISTS (SELECT 1 FROM legal_holds h \
         JOIN legal_hold_subjects s ON s.hold_id = h.id \
         WHERE h.released_at IS NULL AND (h.auto_release = 0 OR h.expires_at > {now}) \
         AND {kind_sql}({match_sql}))"
    )
}

fn where_clause(table: &Table, now: i64) -> String {
    let mut clause = match table.expiry {
        Expiry::ExpiresAt => {
            format!("t.expires_at < {now} AND t.retention_class <> '{ACCOUNT_LIFETIME}'")
        }
        Expiry::AgeDays { expr, days } => {
            format!("({expr}) < julianday({now}, 'unixepoch', '-{days} days')")
        }
    };
    if let Some(extra) = table.extra {
        clause.push_str(&format!(" AND ({extra})"));
    }
    if let Some(col) = table.user_col {
        clause.push_str(&format!(
            " AND NOT EXISTS (SELECT 1 FROM user_bans b \
             WHERE b.user_id = t.{col} AND b.revoked_at IS NULL \
             AND (b.expires_at IS NULL \
              OR IFNULL(julianday(b.expires_at) > julianday({now}, 'unixepoch'), 1)))"
        ));
        clause.push_str(&hold_clause(
            "user",
            &format!("s.subject_id = CAST(t.{col} AS TEXT)"),
            now,
        ));
    }
    if let Some(hold) = &table.hold {
        clause.push_str(&hold_clause(hold.kind, hold.match_sql, now));
    }
    clause
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableReport {
    pub name: &'static str,
    pub eligible: i64,
    pub deleted: i64,
    pub failed: bool,
}

#[derive(Debug, Default)]
pub struct Report {
    pub tables: Vec<TableReport>,
    pub alerts: Vec<String>,
}

impl Report {
    pub fn deleted_total(&self) -> i64 {
        self.tables.iter().map(|t| t.deleted).sum()
    }

    pub fn failed(&self) -> bool {
        self.tables.iter().any(|t| t.failed)
    }

    pub fn eligible_summary(&self) -> String {
        self.tables
            .iter()
            .map(|t| format!("{}:{}", t.name, t.eligible))
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub fn zero_delete_alert(name: &str, eligible: i64, deleted: i64) -> Option<String> {
    if eligible > 0 && deleted == 0 {
        return Some(format!("zero_delete table={name} eligible={eligible}"));
    }
    None
}

async fn count(db: &DatabaseConnection, sql: &str) -> Result<i64, DbErr> {
    let Some(row) = db
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            sql.to_string(),
        ))
        .await?
    else {
        return Ok(0);
    };
    row.try_get_by_index::<i64>(0)
}

async fn advance_floors(
    db: &DatabaseConnection,
    table: &Table,
    domain: &str,
    now: i64,
) -> Result<(), DbErr> {
    let name = table.name;
    let clause = where_clause(table, now);
    let exists = format!(
        "EXISTS (SELECT 1 FROM {name} AS t WHERE t.user_id = sync_counters.user_id AND {clause})"
    );
    let txn = db.begin().await?;
    txn.execute(Statement::from_string(
        DatabaseBackend::Sqlite,
        format!(
            "UPDATE sync_counters SET floor_rev = MAX(floor_rev, \
             (SELECT MAX(t.rev) FROM {name} AS t WHERE t.user_id = sync_counters.user_id AND {clause})) \
             WHERE domain = '{domain}' AND {exists}"
        ),
    ))
    .await?;
    if domain == BOOKMARKS_DOMAIN {
        let cutoff_ms = (now - TOMBSTONE_DAYS * 86_400) * 1_000;
        txn.execute(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!(
                "UPDATE sync_counters SET floor_ms = MAX(floor_ms, {cutoff_ms}) \
                 WHERE domain = '{domain}' AND {exists}"
            ),
        ))
        .await?;
    }
    txn.commit().await
}

async fn sweep_table(
    db: &DatabaseConnection,
    table: &Table,
    now: i64,
    delete: bool,
) -> Result<TableReport, DbErr> {
    let name = table.name;
    let clause = where_clause(table, now);
    let eligible = count(
        db,
        &format!("SELECT COUNT(*) FROM {name} AS t WHERE {clause}"),
    )
    .await?;
    let mut deleted = 0;
    if delete && eligible > 0 {
        if let Some(domain) = table.tombstone_domain {
            advance_floors(db, table, domain, now).await?;
        }
        let sql = format!(
            "DELETE FROM {name} WHERE rowid IN \
             (SELECT t.rowid FROM {name} AS t WHERE {clause} LIMIT {BATCH_SIZE})"
        );
        for _ in 0..MAX_BATCHES_PER_TABLE {
            let n = db
                .execute(Statement::from_string(DatabaseBackend::Sqlite, sql.clone()))
                .await?
                .rows_affected() as i64;
            deleted += n;
            if n < BATCH_SIZE {
                break;
            }
            tokio::time::sleep(BATCH_PAUSE).await;
        }
    }
    Ok(TableReport {
        name,
        eligible,
        deleted,
        failed: false,
    })
}

pub async fn run_once(db: &DatabaseConnection, delete: bool, now: i64) -> Report {
    let mut report = Report::default();
    for table in TABLES {
        match sweep_table(db, table, now, delete).await {
            Ok(tr) => {
                let alert = zero_delete_alert(tr.name, tr.eligible, tr.deleted);
                if let Some(alert) = alert.filter(|_| delete) {
                    error!(target: "retention_alert", %alert, "retention alert");
                    report.alerts.push(alert);
                }
                report.tables.push(tr);
            }
            Err(e) => {
                warn!(table = table.name, error = %e, "retention table failed (non-fatal)");
                let alert = format!("table_failed table={}", table.name);
                error!(target: "retention_alert", %alert, "retention alert");
                report.alerts.push(alert);
                report.tables.push(TableReport {
                    name: table.name,
                    eligible: 0,
                    deleted: 0,
                    failed: true,
                });
            }
        }
    }
    report
}

pub async fn insert_canary(db: &DatabaseConnection, now: i64) -> Result<(), DbErr> {
    job_run::Entity::insert(job_run::ActiveModel {
        job: Set(CANARY_JOB.into()),
        started_at: Set(now),
        finished_at: Set(now),
        outcome: Set("canary".into()),
        detail: Set(None),
        expires_at: Set(now - 1),
        retention_class: Set(job_log::JOB_RUNS_RETENTION_CLASS.into()),
        ..Default::default()
    })
    .exec(db)
    .await?;
    Ok(())
}

async fn dry_run_recorded(db: &DatabaseConnection) -> Result<bool, DbErr> {
    let n = job_run::Entity::find()
        .filter(job_run::Column::Job.eq(JOB))
        .filter(job_run::Column::Outcome.eq(OUTCOME_OK))
        .filter(job_run::Column::Detail.like("mode=dry_run%"))
        .count(db)
        .await?;
    Ok(n > 0)
}

async fn canary_survived(db: &DatabaseConnection) -> Result<bool, DbErr> {
    let n = job_run::Entity::find()
        .filter(job_run::Column::Job.eq(CANARY_JOB))
        .count(db)
        .await?;
    Ok(n > 0)
}

pub async fn run_recorded(db: &DatabaseConnection, requested: Mode, now: i64) -> Report {
    let started = job_log::epoch_now();
    let mut effective = requested;
    let mut gate_alerts = Vec::new();
    if requested == Mode::Enforce && !dry_run_recorded(db).await.unwrap_or(false) {
        let alert = "enforce_blocked no_prior_dry_run".to_string();
        error!(target: "retention_alert", %alert, "retention enforce blocked");
        gate_alerts.push(alert);
        effective = Mode::DryRun;
    }
    let delete = effective == Mode::Enforce;
    let mut report = run_once(db, delete, now).await;
    report.alerts.extend(gate_alerts);

    if delete && canary_survived(db).await.unwrap_or(false) {
        let alert = "canary_survived".to_string();
        error!(target: "retention_alert", %alert, "retention canary not deleted");
        report.alerts.push(alert);
    }
    if delete && report.deleted_total() > 0 {
        let res = audit::record(
            db,
            AuditEvent {
                actor_id: None,
                action: AuditAction::RetentionSweep,
                resource_id: JOB.to_string(),
                metadata: json!({ "deleted": report.deleted_total() }),
            },
        )
        .await;
        if let Err(e) = res {
            warn!(error = %e, "retention audit row failed (non-fatal)");
        }
    }

    let outcome = if report.failed() {
        OUTCOME_ERROR
    } else {
        OUTCOME_OK
    };
    let detail = format!(
        "mode={} eligible={} deleted={} alerts={}",
        effective.label(),
        report.eligible_summary(),
        report.deleted_total(),
        report.alerts.len()
    );
    info!(detail = %detail, "retention sweep finished");
    job_log::record(
        db,
        JOB,
        started,
        job_log::epoch_now(),
        outcome,
        Some(&detail),
    )
    .await;
    report
}

pub const ERASURE_RETENTION_DAYS: i64 = 730;
pub const ERASURE_RETENTION_CLASS: &str = "erasure_24m";
pub const ERASURE_SCOPE_USER: &str = "user_data_media_posts";
pub const WAL_CHECKPOINT_JOB: &str = "wal_checkpoint";
pub const WAL_CHECKPOINT_INTERVAL_SECS: u64 = 6 * 3_600;
pub const BACKUP_JOB: &str = "db_backup";
pub const BACKUP_INTERVAL_SECS: u64 = 24 * 3_600;
pub const BACKUP_RETENTION_DAYS: i64 = 30;
pub const BACKUP_DIR_ENV: &str = "BACKUP_DIR";
const DEFAULT_BACKUP_DIR: &str = "./data/backups";
const BACKUP_PREFIX: &str = "easyquran-";
const BACKUP_STAMP_FORMAT: &str = "%Y%m%d-%H%M%S";
const ERASE_EVIDENCE: &[&str] = &[
    "audit_logs",
    "user_bans",
    "enforcement_notices",
    "media_deletions",
    "appeals",
];
pub(crate) const NEVER_EXPIRES: i64 = 253_402_300_799;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErasureReport {
    pub receipt_id: i64,
    pub deleted: i64,
    pub retained_tables: usize,
}

const fn account_table(name: &'static str) -> Table {
    Table {
        name,
        expiry: Expiry::ExpiresAt,
        extra: None,
        user_col: Some("user_id"),
        hold: None,
        tombstone_domain: None,
    }
}

const ERASE_EXTRA_TABLES: &[Table] = &[
    account_table("user_oauth_identities"),
    account_table("passkey_credentials"),
    account_table("email_verifications"),
    account_table("forgot_passwords"),
    account_table("email_change_pending"),
    account_table("user_preferences"),
    account_table("reminder_schedules"),
    account_table("post_likes"),
    account_table("reading_progress"),
    account_table("reading_events"),
    account_table("reading_daily"),
    account_table("reading_ayah_totals"),
    account_table("user_device_salts"),
    account_table("sync_counters"),
    account_table("billing_checkout_intents"),
];

const FINANCIAL_RECORDS: &[(&str, &[&str])] = &[
    ("subscriptions", &["provider_customer_id", "metadata"]),
    ("payments", &["metadata"]),
    ("post_purchases", &[]),
    ("invoices", &["pdf_url", "metadata"]),
];

struct Financial {
    scrubbed: u64,
    kept: Vec<(&'static str, i64)>,
}

async fn scrub_financial_records<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    held: bool,
) -> Result<Financial, DbErr> {
    let mut done = Financial {
        scrubbed: 0,
        kept: Vec::new(),
    };
    for &(table, private) in FINANCIAL_RECORDS {
        let exists = scalar(
            conn,
            Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
                [table.into()],
            ),
        )
        .await?;
        if exists == 0 {
            continue;
        }
        if !held && !private.is_empty() {
            let cleared: Vec<String> = private.iter().map(|c| format!("{c} = NULL")).collect();
            let filled: Vec<String> = private.iter().map(|c| format!("{c} IS NOT NULL")).collect();
            done.scrubbed += conn
                .execute(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    format!(
                        "UPDATE {table} SET {} WHERE user_id = ? AND ({})",
                        cleared.join(", "),
                        filled.join(" OR ")
                    ),
                    [user_id.into()],
                ))
                .await?
                .rows_affected();
        }
        let rows = scalar(
            conn,
            Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                format!("SELECT COUNT(*) FROM {table} WHERE user_id = ?"),
                [user_id.into()],
            ),
        )
        .await?;
        if rows > 0 {
            done.kept.push((table, rows));
        }
    }
    Ok(done)
}

fn erase_tables() -> impl Iterator<Item = &'static Table> {
    TABLES
        .iter()
        .filter(|t| t.user_col.is_some() && !ERASE_EVIDENCE.contains(&t.name))
        .chain(ERASE_EXTRA_TABLES.iter())
}

async fn scalar<C: ConnectionTrait>(conn: &C, stmt: Statement) -> Result<i64, DbErr> {
    let Some(row) = conn.query_one(stmt).await? else {
        return Ok(0);
    };
    row.try_get_by_index::<i64>(0)
}

fn erasable_clause(table: &Table, col: &str, now: i64) -> String {
    let mut clause = format!("CAST(t.{col} AS TEXT) = ?");
    clause.push_str(&hold_clause(
        "user",
        &format!("s.subject_id = CAST(t.{col} AS TEXT)"),
        now,
    ));
    if let Some(hold) = &table.hold {
        clause.push_str(&hold_clause(hold.kind, hold.match_sql, now));
    }
    clause
}

pub(crate) async fn has_erasable_rows<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    now: i64,
) -> Result<bool, DbErr> {
    for table in erase_tables() {
        let Some(col) = table.user_col else {
            continue;
        };
        let name = table.name;
        let clause = erasable_clause(table, col, now);
        let found = scalar(
            conn,
            Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                format!("SELECT EXISTS (SELECT 1 FROM {name} AS t WHERE {clause})"),
                [user_id.to_string().into()],
            ),
        )
        .await?;
        if found != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn delete_subject_rows<C: ConnectionTrait>(
    conn: &C,
    table: &Table,
    subject: &str,
    now: i64,
) -> Result<i64, DbErr> {
    let Some(col) = table.user_col else {
        return Ok(0);
    };
    let name = table.name;
    let clause = erasable_clause(table, col, now);
    let res = conn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "DELETE FROM {name} WHERE rowid IN (SELECT t.rowid FROM {name} AS t WHERE {clause})"
            ),
            [subject.into()],
        ))
        .await?;
    Ok(res.rows_affected() as i64)
}

async fn count_subject_rows<C: ConnectionTrait>(
    conn: &C,
    table: &Table,
    subject: &str,
) -> Result<i64, DbErr> {
    let Some(col) = table.user_col else {
        return Ok(0);
    };
    let name = table.name;
    scalar(
        conn,
        Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!("SELECT COUNT(*) FROM {name} AS t WHERE CAST(t.{col} AS TEXT) = ?"),
            [subject.into()],
        ),
    )
    .await
}

pub(crate) async fn subject_hold_expiry<C: ConnectionTrait>(
    conn: &C,
    kind: &str,
    subject: &str,
    now: i64,
) -> Result<i64, DbErr> {
    scalar(
        conn,
        Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT IFNULL(MAX(CASE WHEN h.auto_release = 0 THEN {NEVER_EXPIRES} \
                 ELSE h.expires_at END), 0) FROM legal_holds h \
                 JOIN legal_hold_subjects s ON s.hold_id = h.id \
                 WHERE h.released_at IS NULL AND (h.auto_release = 0 OR h.expires_at > {now}) \
                 AND s.subject_kind = ? AND s.subject_id = ?"
            ),
            [kind.into(), subject.into()],
        ),
    )
    .await
}

pub(crate) async fn user_hold_expiry<C: ConnectionTrait>(
    conn: &C,
    subject: &str,
    now: i64,
) -> Result<i64, DbErr> {
    subject_hold_expiry(conn, SUBJECT_KIND_USER, subject, now).await
}

pub async fn erase_subject(
    db: &DatabaseConnection,
    actor: Option<i32>,
    user_id: i32,
    now: i64,
) -> Result<ErasureReport, DbErr> {
    let txn = db.begin().await?;
    let report = erase_subject_in(&txn, actor, user_id, now, Vec::new()).await?;
    txn.commit().await?;
    Ok(report)
}

pub async fn erase_subject_in<C: ConnectionTrait>(
    conn: &C,
    actor: Option<i32>,
    user_id: i32,
    now: i64,
    extra_retained: Vec<serde_json::Value>,
) -> Result<ErasureReport, DbErr> {
    let subject = user_id.to_string();
    let hold_expiry = user_hold_expiry(conn, &subject, now).await?;
    let row_expiry = if hold_expiry != 0 {
        hold_expiry
    } else {
        legal_hold::content_hold_expiry(conn, user_id, now).await?
    };
    let mut deleted = 0;
    let mut retained = Vec::new();
    for table in erase_tables() {
        deleted += delete_subject_rows(conn, table, &subject, now).await?;
        let left = count_subject_rows(conn, table, &subject).await?;
        if left > 0 {
            retained.push(json!({
                "table": table.name,
                "rows": left,
                "basis": "legal_hold",
                "expires_at": row_expiry,
            }));
        }
    }
    let financial = scrub_financial_records(conn, user_id, hold_expiry != 0).await?;
    for (table, rows) in financial.kept {
        retained.push(json!({
            "table": table,
            "rows": rows,
            "basis": "financial_record",
        }));
    }
    if hold_expiry != 0 {
        retained.push(json!({
            "table": "users",
            "rows": 1,
            "basis": "legal_hold",
            "expires_at": hold_expiry,
        }));
    }
    retained.extend(extra_retained);
    let retained_tables = retained.len();
    let retained_json = serde_json::Value::Array(retained).to_string();
    let res = erasure_receipt::Entity::insert(erasure_receipt::ActiveModel {
        subject_kind: Set(SUBJECT_KIND_USER.into()),
        subject_id: Set(subject),
        scope: Set(ERASURE_SCOPE_USER.into()),
        retained: Set(retained_json),
        created_at: Set(now),
        expires_at: Set(now + ERASURE_RETENTION_DAYS * 86_400),
        retention_class: Set(ERASURE_RETENTION_CLASS.into()),
        ..Default::default()
    })
    .exec(conn)
    .await?;
    let receipt_id = res.last_insert_id;
    audit::record(
        conn,
        AuditEvent {
            actor_id: actor,
            action: AuditAction::ErasureRecord,
            resource_id: receipt_id.to_string(),
            metadata: json!({ "deleted": deleted, "retained_tables": retained_tables }),
        },
    )
    .await?;
    Ok(ErasureReport {
        receipt_id,
        deleted,
        retained_tables,
    })
}

struct Receipt {
    id: i64,
    subject: String,
    created_at: i64,
    keeps_account: bool,
}

fn keeps_account(retained: &str) -> bool {
    let Ok(lines) = serde_json::from_str::<Vec<serde_json::Value>>(retained) else {
        return true;
    };
    lines.iter().any(|line| line["table"] == "users")
}

async fn user_receipts(db: &DatabaseConnection, now: i64) -> Result<Vec<Receipt>, DbErr> {
    let rows = erasure_receipt::Entity::find()
        .filter(erasure_receipt::Column::SubjectKind.eq(SUBJECT_KIND_USER))
        .filter(erasure_receipt::Column::ExpiresAt.gt(now))
        .order_by_asc(erasure_receipt::Column::Id)
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| Receipt {
            id: row.id,
            keeps_account: keeps_account(&row.retained),
            subject: row.subject_id,
            created_at: row.created_at,
        })
        .collect())
}

async fn surface_partial_receipt(db: &DatabaseConnection, receipt: &Receipt) -> Result<(), DbErr> {
    let Ok(user_id) = receipt.subject.parse::<i32>() else {
        return Ok(());
    };
    if data_request::erasure_pending(db, user_id).await? {
        return Ok(());
    }
    let account = data_request::replay_account(db, user_id, receipt.created_at).await?;
    if matches!(account, ReplayAccount::Missing | ReplayAccount::Erased) {
        return Ok(());
    }
    warn!(
        receipt_id = receipt.id,
        "erasure receipt kept the account; nothing replayed until the data request clock retries it"
    );
    Ok(())
}

async fn replay_one(db: &DatabaseConnection, receipt: &Receipt, now: i64) -> Result<i64, DbErr> {
    let Ok(user_id) = receipt.subject.parse::<i32>() else {
        return Ok(0);
    };
    let txn = db.begin().await?;
    if user_hold_expiry(&txn, &receipt.subject, now).await? != 0 {
        return Ok(0);
    }
    let account = data_request::replay_account(&txn, user_id, receipt.created_at).await?;
    if account == ReplayAccount::Unverified {
        warn!(
            receipt_id = receipt.id,
            "account does not match the erasure receipt; nothing replayed"
        );
        return Ok(0);
    }
    let mut deleted = 0;
    for table in erase_tables() {
        deleted += delete_subject_rows(&txn, table, &receipt.subject, now).await?;
    }
    let posts = data_request::replay_account_scrub(&txn, user_id, account, now).await?;
    let financial = scrub_financial_records(&txn, user_id, false).await?;
    let restored = account == ReplayAccount::Restored;
    if deleted > 0 || posts > 0 || financial.scrubbed > 0 || restored {
        audit::record(
            &txn,
            AuditEvent {
                actor_id: None,
                action: AuditAction::ErasureReplay,
                resource_id: receipt.id.to_string(),
                metadata: json!({
                    "deleted": deleted,
                    "posts_anonymized": posts,
                    "user_row_erased": restored,
                }),
            },
        )
        .await?;
    }
    txn.commit().await?;
    Ok(deleted)
}

pub async fn replay_erasures(db: &DatabaseConnection, now: i64) -> Result<i64, DbErr> {
    let receipts = user_receipts(db, now).await?;
    let completed: HashSet<&str> = receipts
        .iter()
        .filter(|r| !r.keeps_account)
        .map(|r| r.subject.as_str())
        .collect();
    let mut total = 0;
    for receipt in &receipts {
        if !receipt.keeps_account {
            total += replay_one(db, receipt, now).await?;
        } else if !completed.contains(receipt.subject.as_str()) {
            surface_partial_receipt(db, receipt).await?;
        }
    }
    if total > 0 {
        warn!(
            deleted = total,
            "erasure replay removed rows a restore brought back"
        );
    }
    Ok(total)
}

pub async fn checkpoint_wal(db: &DatabaseConnection) -> Result<String, DbErr> {
    let row = db
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "PRAGMA wal_checkpoint(TRUNCATE)".to_string(),
        ))
        .await?;
    let Some(row) = row else {
        return Ok("no_row".to_string());
    };
    let busy = row.try_get_by_index::<i64>(0)?;
    let log = row.try_get_by_index::<i64>(1)?;
    let done = row.try_get_by_index::<i64>(2)?;
    Ok(format!("busy={busy} log={log} checkpointed={done}"))
}

pub async fn run_wal_checkpoint(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(WAL_CHECKPOINT_INTERVAL_SECS));
    loop {
        interval.tick().await;
        let started = job_log::epoch_now();
        let (outcome, detail) = match checkpoint_wal(&state.sea_db).await {
            Ok(d) => (OUTCOME_OK, d),
            Err(e) => {
                warn!(error = %e, "wal checkpoint failed (non-fatal)");
                (OUTCOME_ERROR, "error".to_string())
            }
        };
        job_log::record(
            &state.sea_db,
            WAL_CHECKPOINT_JOB,
            started,
            job_log::epoch_now(),
            outcome,
            Some(&detail),
        )
        .await;
    }
}

pub fn backup_dir() -> PathBuf {
    std::env::var(BACKUP_DIR_ENV)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BACKUP_DIR))
}

pub fn db_file_path() -> Option<PathBuf> {
    let url = crate::db::sea_connect::get_db_url().ok()?;
    let path = url.strip_prefix("sqlite:")?.split('?').next()?.to_string();
    if path.is_empty() || path == ":memory:" {
        return None;
    }
    Some(PathBuf::from(path))
}

pub fn backup_file_name(now: i64) -> Option<String> {
    let at = chrono::DateTime::<chrono::Utc>::from_timestamp(now, 0)?;
    Some(format!(
        "{BACKUP_PREFIX}{}.db",
        at.format(BACKUP_STAMP_FORMAT)
    ))
}

pub async fn backup_once(db_path: &Path, dir: &Path, now: i64) -> Result<PathBuf, DbErr> {
    std::fs::create_dir_all(dir).map_err(|e| DbErr::Custom(e.to_string()))?;
    let name = backup_file_name(now).ok_or_else(|| DbErr::Custom("clock out of range".into()))?;
    let target = dir.join(name);
    if target.exists() {
        return Err(DbErr::Custom("backup file already exists".into()));
    }
    let target_sql = target.to_string_lossy().replace('\'', "''");
    let url = format!("sqlite:{}?mode=ro", db_path.to_string_lossy());
    let mut opt = ConnectOptions::new(url);
    opt.max_connections(1);
    let ro = Database::connect(opt).await?;
    ro.execute_unprepared(&format!("VACUUM INTO '{target_sql}'"))
        .await?;
    let _ = ro.close().await;
    Ok(target)
}

fn backup_stamp(path: &Path) -> Option<i64> {
    let name = path.file_name()?.to_str()?;
    let stamp = name.strip_prefix(BACKUP_PREFIX)?.strip_suffix(".db")?;
    let naive = chrono::NaiveDateTime::parse_from_str(stamp, BACKUP_STAMP_FORMAT).ok()?;
    Some(naive.and_utc().timestamp())
}

pub fn prune_backups(dir: &Path, now: i64) -> std::io::Result<usize> {
    let cutoff = now - BACKUP_RETENTION_DAYS * 86_400;
    let mut removed = 0;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(stamp) = backup_stamp(&path) else {
            continue;
        };
        if stamp < cutoff {
            std::fs::remove_file(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

pub async fn run_backups(state: AppState) {
    let Some(db_path) = db_file_path() else {
        info!("Nightly backup off: database is not a file");
        return;
    };
    let dir = backup_dir();
    let period = Duration::from_secs(BACKUP_INTERVAL_SECS);
    let mut interval = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    loop {
        interval.tick().await;
        let now = job_log::epoch_now();
        let started = now;
        let (outcome, detail) = match backup_once(&db_path, &dir, now).await {
            Ok(path) => {
                let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let pruned = match prune_backups(&dir, now) {
                    Ok(n) => n,
                    Err(e) => {
                        warn!(error = %e, "backup prune failed (non-fatal)");
                        0
                    }
                };
                (OUTCOME_OK, format!("bytes={bytes} pruned={pruned}"))
            }
            Err(e) => {
                error!(error = %e, "nightly backup failed");
                (OUTCOME_ERROR, "error".to_string())
            }
        };
        job_log::record(
            &state.sea_db,
            BACKUP_JOB,
            started,
            job_log::epoch_now(),
            outcome,
            Some(&detail),
        )
        .await;
    }
}

fn jitter_secs() -> u64 {
    use rand::Rng;
    rand::rng().random_range(0..=JITTER_MAX_SECS)
}

pub async fn run(state: AppState) {
    let mode = Mode::from_env();
    if mode == Mode::Off {
        info!("Retention sweeper off ({MODE_ENV} unset or off)");
        return;
    }
    if let Err(e) = insert_canary(&state.sea_db, job_log::epoch_now()).await {
        warn!(error = %e, "retention canary insert failed (non-fatal)");
    }
    info!(mode = mode.label(), "Retention sweeper started");
    let mut wait = jitter_secs();
    loop {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        let report = run_recorded(&state.sea_db, mode, job_log::epoch_now()).await;
        if !report.alerts.is_empty() {
            operator_alert::send_retention_alert(&state, &report.alerts).await;
        }
        wait = INTERVAL_SECS + jitter_secs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sea_models::legal_hold::{actions, HoldRule, HoldSubject, NewHold};
    use chrono::Utc;
    use migration::{Migrator, MigratorTrait};
    use sea_orm::{ConnectOptions, Database};

    async fn test_db() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        Migrator::up(&db, None).await.unwrap();
        db
    }

    async fn exec(db: &DatabaseConnection, sql: &str) {
        db.execute(Statement::from_string(
            DatabaseBackend::Sqlite,
            sql.to_string(),
        ))
        .await
        .unwrap();
    }

    async fn insert_media_deletion(
        db: &DatabaseConnection,
        media_id: i64,
        uploader: Option<i64>,
        expires_at: i64,
    ) {
        let uploader = uploader.map_or("NULL".to_string(), |u| u.to_string());
        exec(
            db,
            &format!(
                "INSERT INTO media_deletions (media_id, bucket, object_keys, uploader_id, \
                 deleted_by, deleted_at, expires_at, retention_class) \
                 VALUES ({media_id}, NULL, '[]', {uploader}, NULL, 0, {expires_at}, 'media_12m')"
            ),
        )
        .await;
    }

    async fn media_ids(db: &DatabaseConnection) -> Vec<i64> {
        let rows = db
            .query_all(Statement::from_string(
                DatabaseBackend::Sqlite,
                "SELECT media_id FROM media_deletions ORDER BY media_id".to_string(),
            ))
            .await
            .unwrap();
        rows.iter()
            .map(|r| r.try_get_by_index::<i64>(0).unwrap())
            .collect()
    }

    #[test]
    fn mode_defaults_off_and_unknown_is_off() {
        assert_eq!(Mode::parse(""), Mode::Off);
        assert_eq!(Mode::parse("on"), Mode::Off);
        assert_eq!(Mode::parse("ENFORCE "), Mode::Enforce);
        assert_eq!(Mode::parse("dry_run"), Mode::DryRun);
    }

    #[test]
    fn zero_delete_alert_only_when_eligible_and_none_deleted() {
        assert!(zero_delete_alert("job_runs", 3, 0).is_some());
        assert!(zero_delete_alert("job_runs", 0, 0).is_none());
        assert!(zero_delete_alert("job_runs", 3, 3).is_none());
    }

    #[test]
    fn every_swept_table_has_a_migration() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/migration/src");
        let mut sources = String::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                sources.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
        for table in TABLES {
            assert!(
                sources.contains(table.name),
                "no migration for {}",
                table.name
            );
        }
        assert!(sources.contains("expires_at"));
        assert!(sources.contains("retention_class"));
    }

    #[test]
    fn every_delete_clause_keeps_the_ban_and_hold_guards() {
        for table in TABLES {
            let clause = where_clause(table, 1_700_000_000);
            if table.user_col.is_some() {
                assert!(clause.contains("b.revoked_at IS NULL"), "{}", table.name);
            }
            if table.user_col.is_some() || table.hold.is_some() {
                assert!(clause.contains("legal_hold_subjects"), "{}", table.name);
            }
        }
    }

    #[tokio::test]
    async fn dry_run_counts_and_deletes_nothing() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_media_deletion(&db, 50, None, now - 10).await;

        let report = run_recorded(&db, Mode::DryRun, now).await;

        assert_eq!(media_ids(&db).await, vec![50]);
        let media = report
            .tables
            .iter()
            .find(|t| t.name == "media_deletions")
            .unwrap();
        assert_eq!(media.eligible, 1);
        assert_eq!(media.deleted, 0);
        let detail = count(
            &db,
            "SELECT COUNT(*) FROM job_runs WHERE job = 'retention_sweep' \
             AND detail LIKE 'mode=dry_run%eligible=%media_deletions:1%'",
        )
        .await
        .unwrap();
        assert_eq!(detail, 1);
    }

    #[tokio::test]
    async fn enforce_refused_without_recorded_dry_run() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_media_deletion(&db, 60, None, now - 10).await;

        let report = run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(media_ids(&db).await, vec![60]);
        assert!(report.alerts.iter().any(|a| a.contains("no_prior_dry_run")));
    }

    #[tokio::test]
    async fn canary_deleted_by_first_enforced_sweep_and_job_row_written() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        run_recorded(&db, Mode::DryRun, now).await;
        insert_canary(&db, now).await.unwrap();

        let report = run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM job_runs WHERE job = 'retention_canary'"
            )
            .await
            .unwrap(),
            0
        );
        assert!(report.deleted_total() >= 1);
        assert!(report.alerts.is_empty());
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM job_runs WHERE job = 'retention_sweep'"
            )
            .await
            .unwrap(),
            2
        );
    }

    #[tokio::test]
    async fn row_under_legal_hold_survives_enforced_sweep() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_media_deletion(&db, 42, None, now - 10).await;
        insert_media_deletion(&db, 43, None, now - 10).await;
        actions::place(
            &db,
            NewHold {
                rule: HoldRule::Enforcement12m,
                authority: "test".into(),
                reason: "test".into(),
                owner: "test".into(),
                case_ref: None,
                subjects: vec![HoldSubject {
                    kind: "media".into(),
                    id: "42".into(),
                    user_id: None,
                }],
            },
            Utc::now(),
        )
        .await
        .unwrap();
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(media_ids(&db).await, vec![42]);
    }

    #[tokio::test]
    async fn row_under_live_ban_survives_and_revoked_ban_does_not_protect() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at) \
             VALUES (7, 'test', '2026-01-01T00:00:00Z')",
        )
        .await;
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at, revoked_at) \
             VALUES (8, 'test', '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z')",
        )
        .await;
        insert_media_deletion(&db, 70, Some(7), now - 10).await;
        insert_media_deletion(&db, 80, Some(8), now - 10).await;
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(media_ids(&db).await, vec![70]);
    }

    #[tokio::test]
    async fn expired_ban_stops_protecting_and_open_data_requests_are_kept() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at, expires_at) \
             VALUES (9, 'test', '2019-01-01T00:00:00Z', '2019-01-02T00:00:00Z')",
        )
        .await;
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at, expires_at) \
             VALUES (10, 'test', '2019-01-01T00:00:00Z', '2999-01-01T00:00:00Z')",
        )
        .await;
        insert_media_deletion(&db, 91, Some(9), now - 10).await;
        insert_media_deletion(&db, 92, Some(10), now - 10).await;
        exec(
            &db,
            "INSERT INTO data_requests (subject_kind, subject_id, origin, received_at, due_at, \
             expires_at, retention_class) VALUES ('user', '9', 'self', 0, 0, 1, 'erasure_24m')",
        )
        .await;
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(media_ids(&db).await, vec![92]);
        let open = count(&db, "SELECT COUNT(*) FROM data_requests")
            .await
            .unwrap();
        assert_eq!(open, 1, "an unanswered request outlives its retention date");
    }

    #[tokio::test]
    async fn account_lifetime_rows_are_never_swept() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(
            &db,
            &format!(
                "INSERT INTO media_deletions (media_id, bucket, object_keys, uploader_id, \
                 deleted_by, deleted_at, expires_at, retention_class) \
                 VALUES (90, NULL, '[]', NULL, NULL, 0, {}, 'account_lifetime')",
                now - 10
            ),
        )
        .await;
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        assert_eq!(media_ids(&db).await, vec![90]);
    }

    #[tokio::test]
    async fn aged_revoked_ban_deleted_and_live_ban_kept() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at, revoked_at) \
             VALUES (21, 'old', '2019-01-01T00:00:00Z', '2019-02-01T00:00:00Z')",
        )
        .await;
        exec(
            &db,
            "INSERT INTO user_bans (user_id, reason, created_at) \
             VALUES (22, 'live', '2019-01-01T00:00:00Z')",
        )
        .await;
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        let left = count(
            &db,
            "SELECT COUNT(*) FROM user_bans WHERE user_id IN (21, 22)",
        )
        .await
        .unwrap();
        assert_eq!(left, 1);
    }

    #[tokio::test]
    async fn tombstone_floor_rises_before_aged_tombstone_is_deleted() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user_row(&db, 31).await;
        exec(
            &db,
            "INSERT INTO sync_counters (user_id, domain, rev) VALUES (31, 'bookmarks', 12)",
        )
        .await;
        exec(
            &db,
            "INSERT INTO bookmark_folders (user_id, id, name, created_at, updated_at, deleted_at, rev) \
             VALUES (31, 'gone', 'x', '2019-01-01T00:00:00Z', '2019-01-01T00:00:00Z', \
             '2019-01-02T00:00:00Z', 7)",
        )
        .await;
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        let folders = count(
            &db,
            "SELECT COUNT(*) FROM bookmark_folders WHERE user_id = 31",
        )
        .await
        .unwrap();
        assert_eq!(folders, 0);
        let floor = count(
            &db,
            "SELECT floor_rev FROM sync_counters WHERE user_id = 31 AND domain = 'bookmarks'",
        )
        .await
        .unwrap();
        assert_eq!(floor, 7);
    }

    #[tokio::test]
    async fn notification_under_user_hold_survives() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user_row(&db, 41).await;
        exec(
            &db,
            "INSERT INTO notifications (user_id, kind, title, body, created_at) \
             VALUES (41, 'k', 't', 'b', '2019-01-01 00:00:00')",
        )
        .await;
        actions::place(
            &db,
            NewHold {
                rule: HoldRule::Enforcement12m,
                authority: "test".into(),
                reason: "test".into(),
                owner: "test".into(),
                case_ref: None,
                subjects: vec![HoldSubject {
                    kind: "user".into(),
                    id: "41".into(),
                    user_id: Some(41),
                }],
            },
            Utc::now(),
        )
        .await
        .unwrap();
        run_recorded(&db, Mode::DryRun, now).await;

        run_recorded(&db, Mode::Enforce, now).await;

        let kept = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 41")
            .await
            .unwrap();
        assert_eq!(kept, 1);
    }

    async fn insert_user_row(db: &DatabaseConnection, user: i32) {
        exec(
            db,
            &format!(
                "INSERT OR IGNORE INTO users (id, name, email, password, is_verified, role, two_fa_enabled, \
                 session_auth_secret, created_at, updated_at) VALUES \
                 ({user}, 'n', 'n{user}@example.com', 'hash', 1, 'user', 0, 's', \
                 '2019-01-01 00:00:00', '2019-01-01 00:00:00')"
            ),
        )
        .await;
    }

    async fn insert_notification(db: &DatabaseConnection, user: i32) {
        insert_user_row(db, user).await;
        exec(
            db,
            &format!(
                "INSERT INTO notifications (user_id, kind, title, body, created_at) \
                 VALUES ({user}, 'k', 't', 'b', '2019-01-01 00:00:00')"
            ),
        )
        .await;
    }

    #[tokio::test]
    async fn erase_deletes_unheld_rows_and_writes_receipt_and_audit() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_notification(&db, 61).await;

        let report = erase_subject(&db, Some(1), 61, now).await.unwrap();

        assert!(report.deleted >= 1);
        assert_eq!(report.retained_tables, 0);
        let left = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 61")
            .await
            .unwrap();
        assert_eq!(left, 0);
        let receipts = count(
            &db,
            "SELECT COUNT(*) FROM erasure_receipts WHERE subject_id = '61' \
             AND retained = '[]' AND retention_class = 'erasure_24m'",
        )
        .await
        .unwrap();
        assert_eq!(receipts, 1);
        let audited = count(
            &db,
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'erasure.record' AND resource_type = 'erasure'",
        )
        .await
        .unwrap();
        assert_eq!(audited, 1);
    }

    #[tokio::test]
    async fn erase_keeps_rows_under_live_hold_and_lists_them_in_receipt() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_notification(&db, 62).await;
        actions::place(
            &db,
            NewHold {
                rule: HoldRule::Enforcement12m,
                authority: "test".into(),
                reason: "test".into(),
                owner: "test".into(),
                case_ref: None,
                subjects: vec![HoldSubject {
                    kind: "user".into(),
                    id: "62".into(),
                    user_id: Some(62),
                }],
            },
            Utc::now(),
        )
        .await
        .unwrap();

        let report = erase_subject(&db, None, 62, now).await.unwrap();

        assert!(report.retained_tables >= 1);
        let kept = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 62")
            .await
            .unwrap();
        assert_eq!(kept, 1);
        let listed = count(
            &db,
            "SELECT COUNT(*) FROM erasure_receipts WHERE subject_id = '62' \
             AND retained LIKE '%\"table\":\"notifications\"%' AND retained LIKE '%legal_hold%'",
        )
        .await
        .unwrap();
        assert_eq!(listed, 1);
    }

    #[tokio::test]
    async fn replay_removes_rows_a_restore_brought_back() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_notification(&db, 63).await;
        erase_subject(&db, None, 63, now).await.unwrap();
        insert_notification(&db, 63).await;

        let deleted = replay_erasures(&db, now).await.unwrap();

        assert!(deleted >= 1);
        let left = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 63")
            .await
            .unwrap();
        assert_eq!(left, 0);
        let replayed = count(
            &db,
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'erasure.replay'",
        )
        .await
        .unwrap();
        assert_eq!(replayed, 1);
    }

    #[tokio::test]
    async fn replay_skips_receipts_past_retention() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(
            &db,
            "INSERT INTO erasure_receipts (subject_kind, subject_id, scope, retained, \
             created_at, expires_at, retention_class) \
             VALUES ('user', '64', 'user_data', '[]', 0, 1, 'erasure_24m')",
        )
        .await;
        insert_notification(&db, 64).await;

        let deleted = replay_erasures(&db, now).await.unwrap();

        assert_eq!(deleted, 0);
        let kept = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 64")
            .await
            .unwrap();
        assert_eq!(kept, 1);
    }

    #[tokio::test]
    async fn wal_checkpoint_returns_counts() {
        let db = test_db().await;
        let detail = checkpoint_wal(&db).await.unwrap();
        assert!(!detail.is_empty());
    }

    #[tokio::test]
    async fn nightly_backup_copies_db_and_prune_drops_only_aged_backup_files() {
        let root = std::env::temp_dir().join(format!("easyquran-a33-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let db_path = root.join("live.db");
        let mut opt = ConnectOptions::new(format!("sqlite:{}?mode=rwc", db_path.display()));
        opt.max_connections(1);
        let live = Database::connect(opt).await.unwrap();
        Migrator::up(&live, None).await.unwrap();
        let now = job_log::epoch_now();

        let written = backup_once(&db_path, &root, now).await.unwrap();

        assert!(written.exists());
        assert!(std::fs::metadata(&written).unwrap().len() > 0);
        let aged_name = backup_file_name(now - 31 * 86_400).unwrap();
        std::fs::write(root.join(&aged_name), b"").unwrap();
        std::fs::write(root.join("notes.txt"), b"").unwrap();

        let removed = prune_backups(&root, now).unwrap();

        assert_eq!(removed, 1);
        assert!(!root.join(&aged_name).exists());
        assert!(written.exists());
        assert!(root.join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
