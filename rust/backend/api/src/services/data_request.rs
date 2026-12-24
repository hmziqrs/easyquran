use std::time::Duration;

use chrono::Utc;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, Statement, TransactionTrait,
};
use serde::Serialize;
use serde_json::{json, Value};
use tracing::{info, warn};

use crate::db::sea_models::media;
use crate::db::sea_models::media_usage::{self, EntityType};
use crate::error::ErrorResponse;
use crate::services::audit::{self, AuditAction, AuditEvent};
use crate::services::job_log::{self, OUTCOME_ERROR, OUTCOME_OK};
use crate::services::{legal_hold, media_takedown, operator_alert, retention};
use crate::state::AppState;

pub const ORIGIN_ADMIN: &str = "admin";
pub const ORIGIN_SELF: &str = "self";
const SUBJECT_USER: &str = "user";
pub(crate) const SUBJECT_MEDIA: &str = "media";
pub const RESPONSE_SECS: i64 = 30 * 86_400;
pub const CLOCK_JOB: &str = "data_request_clock";
pub const CLOCK_INTERVAL_SECS: u64 = 6 * 3_600;
const ERASED_NAME: &str = "Erased user";
pub const ANONYMOUS_AUTHOR_ID: i32 = -1;
const ANONYMOUS_AUTHOR_NAME: &str = "Former member";
const ANONYMOUS_AUTHOR_EMAIL: &str = "former-member@erased.invalid";
const QUEUE_LIMIT: u64 = 200;
pub const ERASURE_PENDING_REASON: &str = "account_deletion_pending";

#[derive(Debug)]
pub enum RequestError {
    Db(DbErr),
    AlreadyOpen,
    NotFound,
    Closed,
    Storage(ErrorResponse),
}

impl From<DbErr> for RequestError {
    fn from(err: DbErr) -> Self {
        Self::Db(err)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRow {
    pub id: i64,
    pub subject_id: String,
    pub due_at: i64,
    pub closed_at: Option<i64>,
}

impl RequestRow {
    pub fn user_id(&self) -> Option<i32> {
        self.subject_id.parse().ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueueRow {
    pub id: i64,
    pub subject_id: String,
    pub received_at: i64,
    pub due_at: i64,
    pub deferred_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EraseOutcome {
    pub receipt_id: i64,
    pub deleted: i64,
    pub retained_tables: usize,
    pub user_row_erased: bool,
    pub media_deleted: usize,
    pub posts_anonymized: i64,
}

#[derive(Debug, Clone, Default)]
pub struct MediaPass {
    pub removed: usize,
    pub retained: Vec<Value>,
    pub user_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overdue {
    pub count: i64,
    pub oldest_due_at: Option<i64>,
}

async fn scalar_i64<C: ConnectionTrait>(
    conn: &C,
    sql: &str,
    values: Vec<sea_orm::Value>,
) -> Result<Option<i64>, DbErr> {
    let Some(row) = conn
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            sql.to_string(),
            values,
        ))
        .await?
    else {
        return Ok(None);
    };
    row.try_get_by_index::<Option<i64>>(0)
}

async fn load<C: ConnectionTrait>(conn: &C, id: i64) -> Result<Option<RequestRow>, DbErr> {
    let Some(row) = conn
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT id, subject_id, due_at, closed_at FROM data_requests WHERE id = ?",
            [id.into()],
        ))
        .await?
    else {
        return Ok(None);
    };
    Ok(Some(RequestRow {
        id: row.try_get_by_index::<i64>(0)?,
        subject_id: row.try_get_by_index::<String>(1)?,
        due_at: row.try_get_by_index::<i64>(2)?,
        closed_at: row.try_get_by_index::<Option<i64>>(3)?,
    }))
}

pub async fn get(db: &DatabaseConnection, id: i64) -> Result<Option<RequestRow>, DbErr> {
    load(db, id).await
}

pub async fn open(
    db: &DatabaseConnection,
    actor: Option<i32>,
    origin: &str,
    user_id: i32,
    now: i64,
) -> Result<i64, RequestError> {
    let txn = db.begin().await?;
    let id = open_in(&txn, actor, origin, user_id, now).await?;
    txn.commit().await?;
    Ok(id)
}

pub async fn open_or_existing(
    db: &DatabaseConnection,
    user_id: i32,
    now: i64,
) -> Result<i64, RequestError> {
    let txn = db.begin().await?;
    let existing = open_request_id(&txn, user_id).await?;
    let id = match existing {
        Some(id) => id,
        None => open_in(&txn, Some(user_id), ORIGIN_SELF, user_id, now).await?,
    };
    txn.commit().await?;
    Ok(id)
}

pub async fn erase_self(
    state: &AppState,
    user_id: i32,
    now: i64,
) -> Result<EraseOutcome, RequestError> {
    let id = open_or_existing(&state.sea_db, user_id, now).await?;
    erase(state, Some(user_id), id, now).await
}

pub async fn erase_by_admin(
    state: &AppState,
    actor: i32,
    user_id: i32,
    user_delete_snapshot: Value,
    now: i64,
) -> Result<EraseOutcome, RequestError> {
    let txn = state.sea_db.begin().await?;
    let existing = open_request_id(&txn, user_id).await?;
    let id = match existing {
        Some(id) => id,
        None => open_in(&txn, Some(actor), ORIGIN_ADMIN, user_id, now).await?,
    };
    txn.commit().await?;
    let media = takedown_subject_media(state, user_id, Some(actor), now).await?;
    let txn = state.sea_db.begin().await?;
    let out = erase_in(&txn, Some(actor), id, &media, now).await?;
    if out.user_row_erased {
        audit::record(
            &txn,
            AuditEvent {
                actor_id: Some(actor),
                action: AuditAction::UserDelete,
                resource_id: user_id.to_string(),
                metadata: user_delete_snapshot,
            },
        )
        .await?;
    }
    txn.commit().await?;
    Ok(out)
}

async fn open_request_id<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<Option<i64>, DbErr> {
    scalar_i64(
        conn,
        "SELECT id FROM data_requests WHERE subject_kind = ? AND subject_id = ? \
         AND closed_at IS NULL ORDER BY id LIMIT 1",
        vec![SUBJECT_USER.into(), user_id.to_string().into()],
    )
    .await
}

pub async fn erasure_pending<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<bool, DbErr> {
    let found = scalar_i64(
        conn,
        "SELECT id FROM data_requests WHERE subject_kind = ? AND subject_id = ? \
         AND closed_at IS NULL AND deferred_at IS NOT NULL LIMIT 1",
        vec![SUBJECT_USER.into(), user_id.to_string().into()],
    )
    .await?;
    Ok(found.is_some())
}

async fn open_in<C: ConnectionTrait>(
    txn: &C,
    actor: Option<i32>,
    origin: &str,
    user_id: i32,
    now: i64,
) -> Result<i64, RequestError> {
    let subject = user_id.to_string();
    let existing = scalar_i64(
        txn,
        "SELECT COUNT(*) FROM data_requests WHERE subject_kind = ? AND subject_id = ? AND closed_at IS NULL",
        vec![SUBJECT_USER.into(), subject.clone().into()],
    )
    .await?
    .unwrap_or(0);
    if existing > 0 {
        return Err(RequestError::AlreadyOpen);
    }
    let due_at = now + RESPONSE_SECS;
    let res = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "INSERT INTO data_requests \
             (subject_kind, subject_id, origin, received_at, due_at, closed_at, receipt_id, \
              opened_by, expires_at, retention_class) \
             VALUES (?, ?, ?, ?, ?, NULL, NULL, ?, ?, ?)",
            [
                SUBJECT_USER.into(),
                subject.into(),
                origin.into(),
                now.into(),
                due_at.into(),
                actor.into(),
                (now + retention::ERASURE_RETENTION_DAYS * 86_400).into(),
                retention::ERASURE_RETENTION_CLASS.into(),
            ],
        ))
        .await?;
    let id = res.last_insert_id() as i64;
    audit::record(
        txn,
        AuditEvent {
            actor_id: actor,
            action: AuditAction::DataRequestOpen,
            resource_id: id.to_string(),
            metadata: json!({ "origin": origin, "due_at": due_at }),
        },
    )
    .await?;
    Ok(id)
}

async fn scrub_user_row<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<(), DbErr> {
    let email = format!("erased-{user_id}@erased.invalid");
    let secret = uuid::Uuid::new_v4().to_string();
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "UPDATE users SET name = ?, email = ?, password = NULL, avatar_id = NULL, \
         is_verified = 0, two_fa_enabled = 0, two_fa_secret = NULL, two_fa_backup_codes = NULL, \
         two_fa_last_totp_counter = NULL, google_id = NULL, oauth_provider = NULL, \
         session_auth_secret = ?, verification_identity_hash = NULL WHERE id = ?",
        [
            ERASED_NAME.into(),
            email.into(),
            secret.into(),
            user_id.into(),
        ],
    ))
    .await?;
    Ok(())
}

async fn ensure_anonymous_author<C: ConnectionTrait>(conn: &C) -> Result<(), DbErr> {
    let now = Utc::now().to_rfc3339();
    let secret = uuid::Uuid::new_v4().to_string();
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "INSERT OR IGNORE INTO users (id, name, email, password, is_verified, role, \
         two_fa_enabled, session_auth_secret, created_at, updated_at) \
         VALUES (?, ?, ?, NULL, 0, 'user', 0, ?, ?, ?)",
        [
            ANONYMOUS_AUTHOR_ID.into(),
            ANONYMOUS_AUTHOR_NAME.into(),
            ANONYMOUS_AUTHOR_EMAIL.into(),
            secret.into(),
            now.clone().into(),
            now.into(),
        ],
    ))
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplayAccount {
    Missing,
    Erased,
    Restored,
    Unverified,
}

pub(crate) async fn replay_account<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    erased_at: i64,
) -> Result<ReplayAccount, DbErr> {
    let cutoff = erased_at + 1;
    let Some(row) = conn
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT \
             (u.name = ? AND u.email = 'erased-' || u.id || '@erased.invalid' \
              AND u.password IS NULL AND u.google_id IS NULL), \
             IFNULL(julianday(u.created_at) <= julianday(?, 'unixepoch') \
              AND julianday(u.updated_at) <= julianday(?, 'unixepoch'), 0), \
             EXISTS (SELECT 1 FROM user_sessions x WHERE x.user_id = u.id \
              AND julianday(x.last_seen) > julianday(?, 'unixepoch')) \
             OR EXISTS (SELECT 1 FROM user_devices x WHERE x.user_id = u.id \
              AND julianday(x.last_seen_at) > julianday(?, 'unixepoch')) \
             OR EXISTS (SELECT 1 FROM devices x WHERE x.user_id = u.id \
              AND julianday(x.last_seen_at) > julianday(?, 'unixepoch')) \
             FROM users u WHERE u.id = ?",
            [
                ERASED_NAME.into(),
                cutoff.into(),
                cutoff.into(),
                cutoff.into(),
                cutoff.into(),
                cutoff.into(),
                user_id.into(),
            ],
        ))
        .await?
    else {
        return Ok(ReplayAccount::Missing);
    };
    if row.try_get_by_index::<Option<i64>>(0)?.unwrap_or(0) != 0 {
        return Ok(ReplayAccount::Erased);
    }
    let predates = row.try_get_by_index::<i64>(1)? != 0;
    let active_since = row.try_get_by_index::<i64>(2)? != 0;
    if predates && !active_since {
        return Ok(ReplayAccount::Restored);
    }
    Ok(ReplayAccount::Unverified)
}

pub(crate) async fn replay_account_scrub<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    account: ReplayAccount,
    now: i64,
) -> Result<i64, DbErr> {
    let hold_expiry = retention::user_hold_expiry(conn, &user_id.to_string(), now).await?;
    let (posts, _) = anonymize_authored_posts(conn, user_id, hold_expiry).await?;
    if account == ReplayAccount::Restored && hold_expiry == 0 {
        scrub_account(conn, user_id).await?;
    }
    Ok(posts)
}

async fn scrub_account<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<(), DbErr> {
    scrub_user_row(conn, user_id).await?;
    media_usage::Entity::delete_many()
        .filter(media_usage::Column::EntityType.eq(EntityType::User))
        .filter(media_usage::Column::EntityId.eq(user_id))
        .exec(conn)
        .await?;
    Ok(())
}

async fn anonymize_authored_posts<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    hold_expiry: i64,
) -> Result<(i64, Vec<Value>), DbErr> {
    let count = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM posts WHERE author_id = ?",
        vec![user_id.into()],
    )
    .await?
    .unwrap_or(0);
    if count == 0 {
        return Ok((0, Vec::new()));
    }
    if hold_expiry != 0 {
        let line = json!({
            "table": "posts",
            "rows": count,
            "basis": "legal_hold",
            "expires_at": hold_expiry,
        });
        return Ok((0, vec![line]));
    }
    ensure_anonymous_author(conn).await?;
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "UPDATE posts SET author_id = ? WHERE author_id = ?",
        [ANONYMOUS_AUTHOR_ID.into(), user_id.into()],
    ))
    .await?;
    Ok((count, Vec::new()))
}

pub fn held_media_entry(media_id: i32, hold_expiry: i64) -> Option<Value> {
    if hold_expiry == 0 {
        return None;
    }
    Some(json!({
        "table": "media",
        "rows": 1,
        "id": media_id,
        "basis": "legal_hold",
        "expires_at": hold_expiry,
    }))
}

async fn subject_media_ids(db: &DatabaseConnection, user_id: i32) -> Result<Vec<i32>, DbErr> {
    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT m.id FROM media m WHERE m.uploader_id = ? \
             OR (m.uploader_id IS NULL \
              AND m.id = (SELECT avatar_id FROM users WHERE id = ?) \
              AND NOT EXISTS (SELECT 1 FROM users o WHERE o.avatar_id = m.id AND o.id <> ?)) \
             ORDER BY m.id",
            [user_id.into(), user_id.into(), user_id.into()],
        ))
        .await?;
    rows.iter()
        .map(|row| row.try_get_by_index::<i32>(0))
        .collect()
}

async fn shared_avatar_line<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
) -> Result<Option<Value>, DbErr> {
    let avatar = scalar_i64(
        conn,
        "SELECT m.id FROM users u JOIN media m ON m.id = u.avatar_id WHERE u.id = ? \
         AND IFNULL(m.uploader_id, 0) <> ? AND (m.uploader_id IS NOT NULL \
          OR EXISTS (SELECT 1 FROM users o WHERE o.avatar_id = m.id AND o.id <> ?))",
        vec![user_id.into(), user_id.into(), user_id.into()],
    )
    .await?;
    Ok(avatar.map(|id| {
        json!({
            "table": "media",
            "rows": 1,
            "id": id,
            "basis": "owned_by_another_account",
        })
    }))
}

async fn remove_media_object(
    state: &AppState,
    row: &media::Model,
    actor_id: i32,
) -> Result<(), RequestError> {
    let db = &state.sea_db;
    let bucket = row
        .bucket
        .clone()
        .unwrap_or_else(|| state.storage.config.bucket.clone());
    let row_keys = media_takedown::variant_keys(db, row.id)
        .await
        .map_err(RequestError::Storage)?;
    let keys =
        media_takedown::takedown_keys(&state.storage.client, &bucket, &row.object_key, &row_keys)
            .await
            .map_err(RequestError::Storage)?;
    media_takedown::delete_objects(&state.storage.client, &bucket, &keys)
        .await
        .map_err(RequestError::Storage)?;
    media_takedown::purge_cdn(
        &state.http_client,
        &state.storage.config.public_url,
        &bucket,
        &keys,
    )
    .await
    .map_err(RequestError::Storage)?;
    media_takedown::remove_rows(db, row, &keys, actor_id)
        .await
        .map_err(RequestError::Storage)?;
    Ok(())
}

pub async fn takedown_subject_media(
    state: &AppState,
    user_id: i32,
    actor: Option<i32>,
    now: i64,
) -> Result<MediaPass, RequestError> {
    let db = &state.sea_db;
    let subject = user_id.to_string();
    let mut pass = MediaPass::default();
    pass.retained.extend(shared_avatar_line(db, user_id).await?);
    for media_id in subject_media_ids(db, user_id).await? {
        let user_hold = retention::user_hold_expiry(db, &subject, now).await?;
        pass.user_held |= user_hold != 0;
        let media_hold = legal_hold::media_hold_expiry(db, media_id, now).await?;
        if let Some(line) = held_media_entry(media_id, user_hold.max(media_hold)) {
            pass.retained.push(line);
            continue;
        }
        let Some(row) = media::Entity::find_by_id(db, media_id)
            .await
            .map_err(RequestError::Storage)?
        else {
            continue;
        };
        remove_media_object(state, &row, actor.unwrap_or(user_id)).await?;
        pass.removed += 1;
    }
    Ok(pass)
}

pub async fn erase(
    state: &AppState,
    actor: Option<i32>,
    request_id: i64,
    now: i64,
) -> Result<EraseOutcome, RequestError> {
    let Some(req) = load(&state.sea_db, request_id).await? else {
        return Err(RequestError::NotFound);
    };
    if req.closed_at.is_some() {
        return Err(RequestError::Closed);
    }
    let Some(user_id) = req.user_id() else {
        return Err(RequestError::NotFound);
    };
    let media = takedown_subject_media(state, user_id, actor, now).await?;
    commit_erasure(&state.sea_db, actor, request_id, &media, now).await
}

pub async fn commit_erasure(
    db: &DatabaseConnection,
    actor: Option<i32>,
    request_id: i64,
    media: &MediaPass,
    now: i64,
) -> Result<EraseOutcome, RequestError> {
    let txn = db.begin().await?;
    let out = erase_in(&txn, actor, request_id, media, now).await?;
    txn.commit().await?;
    Ok(out)
}

async fn erase_in<C: ConnectionTrait>(
    txn: &C,
    actor: Option<i32>,
    request_id: i64,
    media: &MediaPass,
    now: i64,
) -> Result<EraseOutcome, RequestError> {
    let claimed = txn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "UPDATE data_requests SET due_at = due_at WHERE id = ? AND closed_at IS NULL",
            [request_id.into()],
        ))
        .await?
        .rows_affected();
    let Some(req) = load(txn, request_id).await? else {
        return Err(RequestError::NotFound);
    };
    if claimed == 0 {
        return Err(RequestError::Closed);
    }
    let Some(user_id) = req.user_id() else {
        return Err(RequestError::NotFound);
    };
    let hold_expiry = retention::user_hold_expiry(txn, &user_id.to_string(), now).await?;
    let (posts_anonymized, post_lines) =
        anonymize_authored_posts(txn, user_id, hold_expiry).await?;
    let mut extra = media.retained.clone();
    extra.extend(post_lines);
    let held = hold_expiry != 0 || media.user_held;
    if held && hold_expiry == 0 {
        extra.push(json!({
            "table": "users",
            "rows": 1,
            "basis": "legal_hold",
            "expires_at": now,
        }));
    }
    let report = retention::erase_subject_in(txn, actor, user_id, now, extra).await?;
    if held {
        defer_request(txn, user_id, request_id, report.receipt_id, now).await?;
    } else {
        scrub_account(txn, user_id).await?;
        txn.execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "UPDATE data_requests SET closed_at = ?, receipt_id = ? \
             WHERE id = ? AND closed_at IS NULL",
            [now.into(), report.receipt_id.into(), request_id.into()],
        ))
        .await?;
    }
    let action = if held {
        AuditAction::DataRequestDefer
    } else {
        AuditAction::DataRequestClose
    };
    audit::record(
        txn,
        AuditEvent {
            actor_id: actor,
            action,
            resource_id: request_id.to_string(),
            metadata: json!({
                "receipt_id": report.receipt_id,
                "deleted": report.deleted,
                "retained_tables": report.retained_tables,
                "user_row_erased": !held,
                "media_deleted": media.removed,
                "posts_anonymized": posts_anonymized,
            }),
        },
    )
    .await?;
    info!(
        request_id,
        receipt_id = report.receipt_id,
        media_deleted = media.removed,
        posts_anonymized,
        deferred = held,
        "data request processed"
    );
    Ok(EraseOutcome {
        receipt_id: report.receipt_id,
        deleted: report.deleted,
        retained_tables: report.retained_tables,
        user_row_erased: !held,
        media_deleted: media.removed,
        posts_anonymized,
    })
}

async fn defer_request<C: ConnectionTrait>(
    txn: &C,
    user_id: i32,
    request_id: i64,
    receipt_id: i64,
    now: i64,
) -> Result<(), DbErr> {
    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "UPDATE data_requests SET deferred_at = IFNULL(deferred_at, ?), receipt_id = ? \
         WHERE id = ? AND closed_at IS NULL",
        [now.into(), receipt_id.into(), request_id.into()],
    ))
    .await?;
    let revoked_at = chrono::DateTime::<Utc>::from_timestamp(now, 0)
        .unwrap_or_else(Utc::now)
        .to_rfc3339();
    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "UPDATE user_sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL",
        [revoked_at.into(), user_id.into()],
    ))
    .await?;
    txn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        "UPDATE users SET session_auth_secret = ? WHERE id = ?",
        [uuid::Uuid::new_v4().to_string().into(), user_id.into()],
    ))
    .await?;
    Ok(())
}

async fn same_account_as_requested(
    db: &DatabaseConnection,
    user_id: i32,
    received_at: i64,
) -> Result<bool, DbErr> {
    let found = scalar_i64(
        db,
        "SELECT id FROM users WHERE id = ? \
         AND julianday(created_at) <= julianday(?, 'unixepoch')",
        vec![user_id.into(), (received_at + 1).into()],
    )
    .await?;
    Ok(found.is_some())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Completion {
    pub completed: usize,
    pub failed: usize,
}

pub async fn complete_deferred(state: &AppState, now: i64) -> Result<Completion, DbErr> {
    let db = &state.sea_db;
    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT id, subject_id, received_at FROM data_requests \
             WHERE closed_at IS NULL AND deferred_at IS NOT NULL ORDER BY id"
                .to_string(),
        ))
        .await?;
    let mut done = Completion::default();
    for row in rows {
        let request_id = row.try_get_by_index::<i64>(0)?;
        let subject = row.try_get_by_index::<String>(1)?;
        let received_at = row.try_get_by_index::<i64>(2)?;
        if retention::user_hold_expiry(db, &subject, now).await? != 0 {
            continue;
        }
        let user_id = subject.parse::<i32>().ok();
        let same_account = match user_id {
            Some(user_id) => same_account_as_requested(db, user_id, received_at).await?,
            None => false,
        };
        if !same_account {
            warn!(
                request_id,
                "pending erasure does not match an account; left for an operator"
            );
            done.failed += 1;
            continue;
        }
        match erase(state, None, request_id, now).await {
            Ok(out) if out.user_row_erased => done.completed += 1,
            Ok(_) | Err(RequestError::Closed) => {}
            Err(err) => {
                warn!(request_id, error = ?err, "pending erasure failed; will retry");
                done.failed += 1;
            }
        }
    }
    Ok(done)
}

pub async fn open_queue(db: &DatabaseConnection) -> Result<Vec<QueueRow>, DbErr> {
    use sea_orm::QueryResult;
    let rows: Vec<QueryResult> = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT id, subject_id, received_at, due_at, deferred_at FROM data_requests \
             WHERE closed_at IS NULL ORDER BY due_at, id LIMIT ?",
            [(QUEUE_LIMIT as i64).into()],
        ))
        .await?;
    rows.iter()
        .map(|row| {
            Ok(QueueRow {
                id: row.try_get_by_index::<i64>(0)?,
                subject_id: row.try_get_by_index::<String>(1)?,
                received_at: row.try_get_by_index::<i64>(2)?,
                due_at: row.try_get_by_index::<i64>(3)?,
                deferred_at: row.try_get_by_index::<Option<i64>>(4)?,
            })
        })
        .collect()
}

pub async fn overdue(db: &DatabaseConnection, now: i64) -> Result<Overdue, DbErr> {
    let not_held = retention::hold_clause("user", "s.subject_id = r.subject_id", now);
    let filter = format!(
        "FROM data_requests r WHERE r.closed_at IS NULL AND r.due_at < ? \
         AND (r.deferred_at IS NULL OR (1{not_held}))"
    );
    let count = scalar_i64(db, &format!("SELECT COUNT(*) {filter}"), vec![now.into()])
        .await?
        .unwrap_or(0);
    let oldest_due_at = scalar_i64(
        db,
        &format!("SELECT MIN(r.due_at) {filter}"),
        vec![now.into()],
    )
    .await?;
    Ok(Overdue {
        count,
        oldest_due_at,
    })
}

pub async fn run_clock(state: AppState) {
    let mut interval = tokio::time::interval(Duration::from_secs(CLOCK_INTERVAL_SECS));
    loop {
        interval.tick().await;
        let started = job_log::epoch_now();
        let now = started;
        let completion = match complete_deferred(&state, now).await {
            Ok(done) => done,
            Err(err) => {
                warn!(error = %err, "pending erasure scan failed (non-fatal)");
                Completion {
                    completed: 0,
                    failed: 1,
                }
            }
        };
        let (mut outcome, mut detail) = match overdue(&state.sea_db, now).await {
            Ok(o) if o.count == 0 => (OUTCOME_OK, "overdue=0".to_string()),
            Ok(o) => {
                let oldest_days = o.oldest_due_at.map_or(0, |due| (now - due) / 86_400);
                let mail = operator_alert::send_overdue_alert(&state, o.count, oldest_days).await;
                warn!(
                    overdue = o.count,
                    "data requests past their response deadline"
                );
                (
                    OUTCOME_ERROR,
                    format!(
                        "overdue={} oldest_days={oldest_days} mail={}",
                        o.count,
                        mail.label()
                    ),
                )
            }
            Err(err) => {
                warn!(error = %err, "data request clock failed (non-fatal)");
                (OUTCOME_ERROR, "error".to_string())
            }
        };
        if completion.failed > 0 {
            outcome = OUTCOME_ERROR;
        }
        detail.push_str(&format!(
            " completed={} completion_failed={}",
            completion.completed, completion.failed
        ));
        job_log::record(
            &state.sea_db,
            CLOCK_JOB,
            started,
            job_log::epoch_now(),
            outcome,
            Some(&detail),
        )
        .await;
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

    async fn count(db: &DatabaseConnection, sql: &str) -> i64 {
        scalar_i64(db, sql, vec![]).await.unwrap().unwrap_or(0)
    }

    async fn insert_user(db: &DatabaseConnection, id: i32) {
        let t = Utc::now().to_rfc3339();
        exec(
            db,
            &format!(
                "INSERT INTO users (id, name, email, password, is_verified, role, two_fa_enabled, \
                 session_auth_secret, created_at, updated_at) VALUES \
                 ({id}, 'Real Name', 'u{id}@example.com', 'hash', 1, 'user', 0, 's', '{t}', '{t}')"
            ),
        )
        .await;
    }

    async fn insert_notification(db: &DatabaseConnection, user: i32) {
        exec(
            db,
            &format!(
                "INSERT INTO notifications (user_id, kind, title, body, created_at) \
                 VALUES ({user}, 'k', 't', 'b', '2019-01-01 00:00:00')"
            ),
        )
        .await;
    }

    async fn insert_media(db: &DatabaseConnection, id: i32, uploader: i32) {
        exec(
            db,
            &format!(
                "INSERT INTO media (id, bucket, object_key, mime_type, size, uploader_id, \
                 is_optimized, created_at, updated_at) VALUES \
                 ({id}, 'bucket', 'media/2019/01/{id}.png', 'image/png', 10, {uploader}, 0, \
                 '2019-01-01 00:00:00', '2019-01-01 00:00:00')"
            ),
        )
        .await;
    }

    async fn insert_post(db: &DatabaseConnection, id: i32, author: i32) {
        exec(
            db,
            &format!(
                "INSERT INTO posts (id, title, slug, content, status, author_id, category_id, \
                 tag_ids, created_at, updated_at) VALUES \
                 ({id}, 't', 's{id}', '{{}}', 'draft', {author}, 1, '[]', \
                 '2019-01-01 00:00:00', '2019-01-01 00:00:00')"
            ),
        )
        .await;
    }

    async fn place_user_hold(db: &DatabaseConnection, user: i32) {
        actions::place(
            db,
            NewHold {
                rule: HoldRule::Enforcement12m,
                authority: "test".into(),
                reason: "test".into(),
                owner: "test".into(),
                case_ref: None,
                subjects: vec![HoldSubject {
                    kind: "user".into(),
                    id: user.to_string(),
                    user_id: Some(user),
                }],
            },
            Utc::now(),
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn second_open_request_for_same_subject_is_refused() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        open(&db, Some(1), ORIGIN_ADMIN, 70, now).await.unwrap();
        let again = open(&db, Some(1), ORIGIN_ADMIN, 70, now).await;
        assert!(matches!(again, Err(RequestError::AlreadyOpen)));
    }

    #[tokio::test]
    async fn erase_deletes_rest_scrubs_user_row_closes_request_and_writes_receipt() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user(&db, 71).await;
        insert_notification(&db, 71).await;
        let id = open(&db, Some(1), ORIGIN_ADMIN, 71, now).await.unwrap();

        let out = commit_erasure(&db, Some(1), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert!(out.user_row_erased);
        assert!(out.deleted >= 1);
        let left = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 71").await;
        assert_eq!(left, 0);
        let scrubbed = count(
            &db,
            "SELECT COUNT(*) FROM users WHERE id = 71 AND name = 'Erased user' \
             AND email = 'erased-71@erased.invalid' AND password IS NULL",
        )
        .await;
        assert_eq!(scrubbed, 1);
        let closed = count(
            &db,
            &format!("SELECT COUNT(*) FROM data_requests WHERE id = {id} AND closed_at = {now} AND receipt_id = {}", out.receipt_id),
        )
        .await;
        assert_eq!(closed, 1);
        let receipts = count(
            &db,
            "SELECT COUNT(*) FROM erasure_receipts WHERE subject_id = '71' AND retention_class = 'erasure_24m' \
             AND scope = 'user_data_media_posts'",
        )
        .await;
        assert_eq!(receipts, 1);
        let again = commit_erasure(&db, Some(1), id, &MediaPass::default(), now).await;
        assert!(matches!(again, Err(RequestError::Closed)));
    }

    #[tokio::test]
    async fn self_erase_opens_answers_and_clears_rows_sessions_and_device_tokens() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user(&db, 77).await;
        insert_notification(&db, 77).await;
        exec(
            &db,
            "INSERT INTO user_sessions (user_id, last_seen) VALUES (77, '2019-01-01 00:00:00')",
        )
        .await;
        exec(
            &db,
            "INSERT INTO user_devices (user_id, id, platform, client, form_factor, created_at, last_seen_at, \
             expires_at, retention_class) \
             VALUES (77, 'dev-77', 'web', 'web', 'desktop', '2019-01-01 00:00:00', '2019-01-01 00:00:00', \
             253402300799, 'account_lifetime')",
        )
        .await;

        let id = open_or_existing(&db, 77, now).await.unwrap();
        let out = commit_erasure(&db, Some(77), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert!(out.user_row_erased);
        let open = count(
            &db,
            "SELECT COUNT(*) FROM data_requests WHERE subject_id = '77' AND closed_at IS NULL",
        )
        .await;
        assert_eq!(open, 0, "request opened and answered in one step");
        let origin = count(
            &db,
            "SELECT COUNT(*) FROM data_requests WHERE subject_id = '77' AND origin = 'self'",
        )
        .await;
        assert_eq!(origin, 1);
        let left = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 77").await;
        assert_eq!(left, 0);
        let sessions = count(&db, "SELECT COUNT(*) FROM user_sessions WHERE user_id = 77").await;
        assert_eq!(sessions, 0, "sessions gone");
        let devices = count(&db, "SELECT COUNT(*) FROM user_devices WHERE user_id = 77").await;
        assert_eq!(devices, 0, "device rows and their push tokens gone");
        let scrubbed = count(
            &db,
            "SELECT COUNT(*) FROM users WHERE id = 77 AND name = 'Erased user' AND password IS NULL",
        )
        .await;
        assert_eq!(scrubbed, 1);
    }

    #[tokio::test]
    async fn self_erase_answers_an_open_operator_request_without_restarting_clock() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user(&db, 78).await;
        let admin_id = open(&db, Some(1), ORIGIN_ADMIN, 78, now - 100)
            .await
            .unwrap();

        let id = open_or_existing(&db, 78, now).await.unwrap();
        assert_eq!(id, admin_id, "the open operator request is reused");
        let out = commit_erasure(&db, Some(78), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert!(out.user_row_erased);
        let closed = count(
            &db,
            &format!("SELECT COUNT(*) FROM data_requests WHERE id = {admin_id} AND origin = 'admin' AND closed_at IS NOT NULL"),
        )
        .await;
        assert_eq!(closed, 1);
        let total = count(
            &db,
            "SELECT COUNT(*) FROM data_requests WHERE subject_id = '78'",
        )
        .await;
        assert_eq!(total, 1, "no second request row");
    }

    #[tokio::test]
    async fn legal_hold_keeps_subject_rows_and_user_row_and_evidence() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user(&db, 72).await;
        insert_notification(&db, 72).await;
        audit::record(
            &db,
            AuditEvent {
                actor_id: Some(72),
                action: AuditAction::UserDelete,
                resource_id: "72".into(),
                metadata: json!({}),
            },
        )
        .await
        .unwrap();
        place_user_hold(&db, 72).await;
        let id = open(&db, Some(1), ORIGIN_ADMIN, 72, now).await.unwrap();

        let out = commit_erasure(&db, Some(1), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert!(!out.user_row_erased);
        let kept = count(&db, "SELECT COUNT(*) FROM notifications WHERE user_id = 72").await;
        assert_eq!(kept, 1, "held subject rows stay");
        let identity = count(
            &db,
            "SELECT COUNT(*) FROM users WHERE id = 72 AND name = 'Real Name' AND password = 'hash'",
        )
        .await;
        assert_eq!(identity, 1, "held user row stays");
        let audited = count(&db, "SELECT COUNT(*) FROM audit_logs WHERE user_id = 72").await;
        assert!(audited >= 1, "audit evidence stays");
        let listed = count(
            &db,
            "SELECT COUNT(*) FROM erasure_receipts WHERE subject_id = '72' AND retained LIKE '%\"table\":\"users\"%'",
        )
        .await;
        assert_eq!(listed, 1, "receipt lists the held user row");
    }

    #[tokio::test]
    async fn authored_posts_keep_the_post_and_lose_the_author_reference() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(&db, "PRAGMA foreign_keys = OFF").await;
        insert_user(&db, 80).await;
        insert_post(&db, 900, 80).await;
        insert_post(&db, 901, 80).await;
        let id = open(&db, Some(1), ORIGIN_ADMIN, 80, now).await.unwrap();

        let out = commit_erasure(&db, Some(1), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert_eq!(out.posts_anonymized, 2);
        let kept = count(&db, "SELECT COUNT(*) FROM posts WHERE id IN (900, 901)").await;
        assert_eq!(kept, 2, "posts stay");
        let linked = count(&db, "SELECT COUNT(*) FROM posts WHERE author_id = 80").await;
        assert_eq!(linked, 0, "no post points at the erased subject");
        let anon = count(
            &db,
            &format!(
                "SELECT COUNT(*) FROM posts WHERE id IN (900, 901) AND author_id = {ANONYMOUS_AUTHOR_ID}"
            ),
        )
        .await;
        assert_eq!(anon, 2);
        let anon_row = count(
            &db,
            &format!(
                "SELECT COUNT(*) FROM users WHERE id = {ANONYMOUS_AUTHOR_ID} AND password IS NULL AND is_verified = 0"
            ),
        )
        .await;
        assert_eq!(anon_row, 1, "anonymous author cannot sign in");
    }

    #[tokio::test]
    async fn posts_stay_linked_under_a_user_hold_and_appear_in_the_receipt() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        exec(&db, "PRAGMA foreign_keys = OFF").await;
        insert_user(&db, 81).await;
        insert_post(&db, 910, 81).await;
        place_user_hold(&db, 81).await;
        let id = open(&db, Some(1), ORIGIN_ADMIN, 81, now).await.unwrap();

        let out = commit_erasure(&db, Some(1), id, &MediaPass::default(), now)
            .await
            .unwrap();

        assert_eq!(out.posts_anonymized, 0);
        let linked = count(
            &db,
            "SELECT COUNT(*) FROM posts WHERE id = 910 AND author_id = 81",
        )
        .await;
        assert_eq!(linked, 1, "held author link stays");
        let listed = count(
            &db,
            "SELECT COUNT(*) FROM erasure_receipts WHERE subject_id = '81' AND retained LIKE '%\"table\":\"posts\"%'",
        )
        .await;
        assert_eq!(listed, 1, "receipt lists the held posts");
    }

    #[test]
    fn held_media_becomes_a_receipt_line_and_free_media_does_not() {
        assert!(held_media_entry(5, 0).is_none());
        let line = held_media_entry(5, 123).expect("held");
        assert_eq!(line["table"], "media");
        assert_eq!(line["id"], 5);
        assert_eq!(line["basis"], "legal_hold");
        assert_eq!(line["expires_at"], 123);
    }

    #[tokio::test]
    async fn media_held_by_its_own_hold_is_listed_while_the_rest_of_the_subject_is_not_held() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        insert_user(&db, 82).await;
        insert_media(&db, 500, 82).await;
        actions::place(
            &db,
            NewHold {
                rule: HoldRule::Enforcement12m,
                authority: "test".into(),
                reason: "test".into(),
                owner: "test".into(),
                case_ref: None,
                subjects: vec![HoldSubject {
                    kind: SUBJECT_MEDIA.into(),
                    id: "500".into(),
                    user_id: Some(82),
                }],
            },
            Utc::now(),
        )
        .await
        .unwrap();

        let media_hold = retention::subject_hold_expiry(&db, SUBJECT_MEDIA, "500", now)
            .await
            .unwrap();
        let user_hold = retention::user_hold_expiry(&db, "82", now).await.unwrap();
        assert_ne!(media_hold, 0);
        assert_eq!(user_hold, 0);
        assert!(held_media_entry(500, media_hold).is_some());
        assert_eq!(
            subject_media_ids(&db, 82).await.unwrap(),
            vec![500],
            "the upload is in the subject's media set"
        );
    }

    #[tokio::test]
    async fn overdue_counts_only_open_requests_past_deadline() {
        let db = test_db().await;
        let now = job_log::epoch_now();
        let late = now - RESPONSE_SECS - 10;
        open(&db, None, ORIGIN_SELF, 74, late).await.unwrap();
        open(&db, None, ORIGIN_SELF, 75, now).await.unwrap();

        let before = overdue(&db, now).await.unwrap();
        assert_eq!(before.count, 1);
        assert_eq!(before.oldest_due_at, Some(late + RESPONSE_SECS));

        let late_id = count(&db, "SELECT id FROM data_requests WHERE subject_id = '74'").await;
        commit_erasure(&db, None, late_id, &MediaPass::default(), now)
            .await
            .unwrap();
        let after = overdue(&db, now).await.unwrap();
        assert_eq!(
            after,
            Overdue {
                count: 0,
                oldest_due_at: None
            }
        );
    }
}
