use std::time::Duration;

use chrono::Utc;
use sea_orm::sea_query::{Expr, Func, OnConflict};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Select, Set, Statement, TransactionTrait,
};
use serde::Serialize;
use serde_json::{json, Value};
use tracing::{info, warn};

use crate::db::sea_models::media_usage::{self, EntityType};
use crate::db::sea_models::{data_request, media, post, user, user_session};
use crate::error::ErrorResponse;
use crate::services::audit::{self, AuditAction, AuditEvent};
use crate::services::billing::{cancel, router::BillingRouter};
use crate::services::job_log::{self, OUTCOME_ERROR, OUTCOME_OK};
use crate::services::{legal_hold, media_takedown, operator_alert, paywall, retention};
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
    pub held: bool,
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
    let row = data_request::Entity::find_by_id(id).one(conn).await?;
    Ok(row.map(|row| RequestRow {
        id: row.id,
        subject_id: row.subject_id,
        due_at: row.due_at,
        closed_at: row.closed_at,
    }))
}

fn open_requests(user_id: i32) -> Select<data_request::Entity> {
    data_request::Entity::find()
        .filter(data_request::Column::SubjectKind.eq(SUBJECT_USER))
        .filter(data_request::Column::SubjectId.eq(user_id.to_string()))
        .filter(data_request::Column::ClosedAt.is_null())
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
    cancel_in_background(state);
    Ok(out)
}

async fn open_request_id<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<Option<i64>, DbErr> {
    let row = open_requests(user_id)
        .order_by_asc(data_request::Column::Id)
        .one(conn)
        .await?;
    Ok(row.map(|row| row.id))
}

pub async fn erasure_pending<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<bool, DbErr> {
    let found = open_requests(user_id)
        .filter(data_request::Column::DeferredAt.is_not_null())
        .one(conn)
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
    if open_requests(user_id).count(txn).await? > 0 {
        return Err(RequestError::AlreadyOpen);
    }
    let due_at = now + RESPONSE_SECS;
    let res = data_request::Entity::insert(data_request::ActiveModel {
        subject_kind: Set(SUBJECT_USER.into()),
        subject_id: Set(user_id.to_string()),
        origin: Set(origin.into()),
        received_at: Set(now),
        due_at: Set(due_at),
        closed_at: Set(None),
        receipt_id: Set(None),
        opened_by: Set(actor),
        expires_at: Set(now + retention::ERASURE_RETENTION_DAYS * 86_400),
        retention_class: Set(retention::ERASURE_RETENTION_CLASS.into()),
        ..Default::default()
    })
    .exec(txn)
    .await?;
    let id = res.last_insert_id;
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
    let no_text = Option::<String>::None;
    user::Entity::update_many()
        .col_expr(user::Column::Name, Expr::value(ERASED_NAME))
        .col_expr(user::Column::Email, Expr::value(email))
        .col_expr(user::Column::Password, Expr::value(no_text.clone()))
        .col_expr(user::Column::AvatarId, Expr::value(Option::<i32>::None))
        .col_expr(user::Column::IsVerified, Expr::value(false))
        .col_expr(user::Column::TwoFaEnabled, Expr::value(false))
        .col_expr(user::Column::TwoFaSecret, Expr::value(no_text.clone()))
        .col_expr(user::Column::TwoFaBackupCodes, Expr::value(no_text.clone()))
        .col_expr(
            user::Column::TwoFaLastTotpCounter,
            Expr::value(Option::<i64>::None),
        )
        .col_expr(user::Column::GoogleId, Expr::value(no_text.clone()))
        .col_expr(user::Column::OauthProvider, Expr::value(no_text.clone()))
        .col_expr(user::Column::SessionAuthSecret, Expr::value(secret))
        .col_expr(user::Column::VerificationIdentityHash, Expr::value(no_text))
        .filter(user::Column::Id.eq(user_id))
        .exec(conn)
        .await?;
    Ok(())
}

async fn ensure_anonymous_author<C: ConnectionTrait>(conn: &C) -> Result<(), DbErr> {
    let now = Utc::now().fixed_offset();
    user::Entity::insert(user::ActiveModel {
        id: Set(ANONYMOUS_AUTHOR_ID),
        name: Set(ANONYMOUS_AUTHOR_NAME.into()),
        email: Set(ANONYMOUS_AUTHOR_EMAIL.into()),
        password: Set(None),
        is_verified: Set(false),
        role: Set(user::UserRole::User),
        two_fa_enabled: Set(false),
        session_auth_secret: Set(uuid::Uuid::new_v4().to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    })
    .on_conflict(OnConflict::new().do_nothing().to_owned())
    .exec_without_returning(conn)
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
    let (posts, _) = anonymize_authored_posts(conn, user_id, hold_expiry, now).await?;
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

fn held_posts_line(rows: i64, expires_at: i64) -> Value {
    json!({
        "table": "posts",
        "rows": rows,
        "basis": "legal_hold",
        "expires_at": expires_at,
    })
}

async fn anonymize_authored_posts<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    hold_expiry: i64,
    now: i64,
) -> Result<(i64, Vec<Value>), DbErr> {
    let count = post::Entity::find()
        .filter(post::Column::AuthorId.eq(user_id))
        .count(conn)
        .await? as i64;
    if count == 0 {
        return Ok((0, Vec::new()));
    }
    if hold_expiry != 0 {
        return Ok((0, vec![held_posts_line(count, hold_expiry)]));
    }
    ensure_anonymous_author(conn).await?;
    let free = retention::hold_clause("post", "s.subject_id = CAST(posts.id AS TEXT)", now);
    let moved = conn
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!("UPDATE posts SET author_id = ? WHERE author_id = ?{free}"),
            [ANONYMOUS_AUTHOR_ID.into(), user_id.into()],
        ))
        .await?
        .rows_affected() as i64;
    if moved == count {
        return Ok((moved, Vec::new()));
    }
    let until = legal_hold::content_hold_expiry(conn, user_id, now).await?;
    Ok((moved, vec![held_posts_line(count - moved, until)]))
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
        pass.held |= user_hold != 0;
        let media_hold = legal_hold::media_hold_expiry(db, media_id, now).await?;
        if let Some(line) = held_media_entry(media_id, user_hold.max(media_hold)) {
            pass.held = true;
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
    let out = commit_erasure(&state.sea_db, actor, request_id, &media, now).await?;
    cancel_in_background(state);
    Ok(out)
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
    let content_expiry = legal_hold::content_hold_expiry(txn, user_id, now).await?;
    let (posts_anonymized, post_lines) =
        anonymize_authored_posts(txn, user_id, hold_expiry, now).await?;
    let mut extra = media.retained.clone();
    extra.extend(post_lines);
    let held = hold_expiry != 0 || content_expiry != 0 || media.held;
    if held && hold_expiry == 0 {
        extra.push(json!({
            "table": "users",
            "rows": 1,
            "basis": "legal_hold",
            "expires_at": content_expiry.max(now),
        }));
    }
    let report = retention::erase_subject_in(txn, actor, user_id, now, extra).await?;
    if held {
        defer_request(txn, user_id, request_id, report.receipt_id, now).await?;
    } else {
        scrub_account(txn, user_id).await?;
        data_request::Entity::update_many()
            .col_expr(data_request::Column::ClosedAt, Expr::value(now))
            .col_expr(
                data_request::Column::ReceiptId,
                Expr::value(report.receipt_id),
            )
            .filter(data_request::Column::Id.eq(request_id))
            .filter(data_request::Column::ClosedAt.is_null())
            .exec(txn)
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
    data_request::Entity::update_many()
        .col_expr(
            data_request::Column::DeferredAt,
            Func::if_null(Expr::col(data_request::Column::DeferredAt), now).into(),
        )
        .col_expr(data_request::Column::ReceiptId, Expr::value(receipt_id))
        .filter(data_request::Column::Id.eq(request_id))
        .filter(data_request::Column::ClosedAt.is_null())
        .exec(txn)
        .await?;
    let revoked_at = chrono::DateTime::<Utc>::from_timestamp(now, 0)
        .unwrap_or_else(Utc::now)
        .fixed_offset();
    user_session::Entity::update_many()
        .col_expr(user_session::Column::RevokedAt, Expr::value(revoked_at))
        .filter(user_session::Column::UserId.eq(user_id))
        .filter(user_session::Column::RevokedAt.is_null())
        .exec(txn)
        .await?;
    user::Entity::update_many()
        .col_expr(
            user::Column::SessionAuthSecret,
            Expr::value(uuid::Uuid::new_v4().to_string()),
        )
        .filter(user::Column::Id.eq(user_id))
        .exec(txn)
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

async fn erasure_would_progress(
    db: &DatabaseConnection,
    user_id: i32,
    now: i64,
) -> Result<bool, DbErr> {
    if retention::has_erasable_rows(db, user_id, now).await? {
        return Ok(true);
    }
    for media_id in subject_media_ids(db, user_id).await? {
        if legal_hold::media_hold_expiry(db, media_id, now).await? == 0 {
            return Ok(true);
        }
    }
    let free = retention::hold_clause("post", "s.subject_id = CAST(posts.id AS TEXT)", now);
    let post = scalar_i64(
        db,
        &format!("SELECT id FROM posts WHERE author_id = ?{free} LIMIT 1"),
        vec![user_id.into()],
    )
    .await?;
    Ok(post.is_some())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Completion {
    pub completed: usize,
    pub failed: usize,
}

pub async fn reopen_stranded(db: &DatabaseConnection, now: i64) -> Result<usize, DbErr> {
    const KEPT: &str = "LIKE '%\"table\":\"users\"%'";
    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT r.id, r.subject_id, r.received_at, e.id, e.created_at \
                 FROM data_requests r JOIN erasure_receipts e ON e.id = r.receipt_id \
                 WHERE r.subject_kind = ? AND r.closed_at IS NOT NULL AND e.retained {KEPT} \
                 AND NOT EXISTS (SELECT 1 FROM data_requests o \
                  WHERE o.subject_kind = r.subject_kind AND o.subject_id = r.subject_id \
                  AND (o.id > r.id OR o.closed_at IS NULL)) \
                 AND NOT EXISTS (SELECT 1 FROM erasure_receipts l \
                  WHERE l.subject_kind = r.subject_kind AND l.subject_id = r.subject_id \
                  AND l.id > e.id AND l.retained NOT {KEPT}) \
                 ORDER BY r.id"
            ),
            [SUBJECT_USER.into()],
        ))
        .await?;
    let mut reopened = 0;
    for row in rows {
        let request_id = row.try_get_by_index::<i64>(0)?;
        let Ok(user_id) = row.try_get_by_index::<String>(1)?.parse::<i32>() else {
            continue;
        };
        let received_at = row.try_get_by_index::<i64>(2)?;
        let receipt_id = row.try_get_by_index::<i64>(3)?;
        let erased_at = row.try_get_by_index::<i64>(4)?;
        if !same_account_as_requested(db, user_id, received_at).await? {
            continue;
        }
        let txn = db.begin().await?;
        match replay_account(&txn, user_id, erased_at).await? {
            ReplayAccount::Restored => {}
            ReplayAccount::Unverified => {
                warn!(
                    request_id,
                    "account used since its held erasure; left for an operator"
                );
                continue;
            }
            ReplayAccount::Missing | ReplayAccount::Erased => continue,
        }
        let claimed = data_request::Entity::update_many()
            .col_expr(
                data_request::Column::ClosedAt,
                Expr::value(Option::<i64>::None),
            )
            .filter(data_request::Column::Id.eq(request_id))
            .filter(data_request::Column::ClosedAt.is_not_null())
            .exec(&txn)
            .await?
            .rows_affected;
        if claimed == 0 {
            continue;
        }
        defer_request(&txn, user_id, request_id, receipt_id, now).await?;
        audit::record(
            &txn,
            AuditEvent {
                actor_id: None,
                action: AuditAction::DataRequestDefer,
                resource_id: request_id.to_string(),
                metadata: json!({ "receipt_id": receipt_id, "reopened": true }),
            },
        )
        .await?;
        txn.commit().await?;
        reopened += 1;
        info!(request_id, "held erasure reopened as deferred");
    }
    Ok(reopened)
}

const ERASED_ACCOUNT: &str = "u.name = ?1 AND u.email = 'erased-' || u.id || '@erased.invalid' \
     AND u.password IS NULL AND u.google_id IS NULL";

pub async fn released_media(db: &DatabaseConnection, now: i64) -> Result<Vec<(i32, i32)>, DbErr> {
    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT m.id, u.id FROM media m JOIN users u ON u.id = m.uploader_id \
                 WHERE {ERASED_ACCOUNT} \
                 UNION SELECT m.id, u.id FROM erasure_receipts e \
                  JOIN json_each(CASE WHEN json_valid(e.retained) THEN e.retained ELSE '[]' END) l \
                  JOIN media m ON m.id = json_extract(l.value, '$.id') \
                  JOIN users u ON CAST(u.id AS TEXT) = e.subject_id \
                 WHERE e.subject_kind = 'user' AND json_extract(l.value, '$.table') = 'media' \
                  AND json_extract(l.value, '$.basis') = 'legal_hold' AND m.uploader_id IS NULL \
                  AND NOT EXISTS (SELECT 1 FROM users o WHERE o.avatar_id = m.id) \
                  AND CAST(strftime('%s', m.created_at) AS INTEGER) <= e.created_at \
                  AND {ERASED_ACCOUNT}"
            ),
            [ERASED_NAME.into()],
        ))
        .await?;
    let mut released = Vec::new();
    for row in rows {
        let media_id = row.try_get_by_index::<i32>(0)?;
        let user_id = row.try_get_by_index::<i32>(1)?;
        if retention::user_hold_expiry(db, &user_id.to_string(), now).await? == 0
            && legal_hold::media_hold_expiry(db, media_id, now).await? == 0
        {
            released.push((media_id, user_id));
        }
    }
    Ok(released)
}

async fn erase_released_rows(db: &DatabaseConnection, now: i64) -> Result<(), DbErr> {
    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT DISTINCT u.id FROM erasure_receipts e \
                  JOIN users u ON CAST(u.id AS TEXT) = e.subject_id \
                 WHERE e.subject_kind = 'user' \
                  AND e.retained LIKE '%\"basis\":\"legal_hold\"%' AND {ERASED_ACCOUNT}"
            ),
            [ERASED_NAME.into()],
        ))
        .await?;
    for row in rows {
        let user_id = row.try_get_by_index::<i32>(0)?;
        if retention::has_erasable_rows(db, user_id, now).await? {
            retention::erase_subject(db, None, user_id, now).await?;
        }
    }
    Ok(())
}

async fn finish_released(state: &AppState, now: i64) -> Result<usize, DbErr> {
    let db = &state.sea_db;
    let mut failed = 0;
    for (media_id, user_id) in released_media(db, now).await? {
        let removed = match media::Entity::find_by_id(db, media_id).await {
            Ok(Some(row)) => remove_media_object(state, &row, user_id).await,
            Ok(None) => Ok(()),
            Err(err) => Err(RequestError::Storage(err)),
        };
        if let Err(err) = removed {
            warn!(media_id, error = ?err, "released media removal failed; will retry");
            failed += 1;
        }
    }
    erase_released_rows(db, now).await?;
    Ok(failed)
}

pub async fn cancel_departed_subscriptions(
    db: &DatabaseConnection,
    router: &BillingRouter,
) -> Result<usize, DbErr> {
    let billing = scalar_i64(
        db,
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'subscriptions'",
        Vec::new(),
    )
    .await?;
    if billing.is_none() {
        return Ok(0);
    }
    let rows = db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT DISTINCT u.id FROM subscriptions s JOIN users u ON u.id = s.user_id \
                 WHERE s.provider_subscription_id <> '' AND (({ERASED_ACCOUNT}) \
                  OR EXISTS (SELECT 1 FROM data_requests d WHERE d.subject_kind = 'user' \
                   AND d.subject_id = CAST(u.id AS TEXT) AND d.closed_at IS NULL \
                   AND d.deferred_at IS NOT NULL))"
            ),
            [ERASED_NAME.into()],
        ))
        .await?;
    let mut failed = 0;
    for row in rows {
        let user_id = row.try_get_by_index::<i32>(0)?;
        for failure in cancel::cancel_live_subscriptions(db, router, user_id).await? {
            warn!(
                subscription_id = failure.subscription_id,
                provider = failure.provider,
                error = failure.error,
                "subscription of a deleted account is still live; will retry"
            );
            failed += 1;
        }
    }
    Ok(failed)
}

async fn retry_cancellations(state: &AppState) -> usize {
    if !paywall::BILLING_MOUNTED {
        return 0;
    }
    match cancel_departed_subscriptions(&state.sea_db, &state.billing_router).await {
        Ok(failed) => failed,
        Err(err) => {
            warn!(error = %err, "subscription cancellation scan failed (non-fatal)");
            1
        }
    }
}

fn cancel_in_background(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move { retry_cancellations(&state).await });
}

pub async fn complete_deferred(state: &AppState, now: i64) -> Result<Completion, DbErr> {
    let db = &state.sea_db;
    reopen_stranded(db, now).await?;
    let rows = data_request::Entity::find()
        .filter(data_request::Column::ClosedAt.is_null())
        .filter(data_request::Column::DeferredAt.is_not_null())
        .order_by_asc(data_request::Column::Id)
        .all(db)
        .await?;
    let mut done = Completion {
        failed: finish_released(state, now).await?,
        ..Completion::default()
    };
    for row in rows {
        let (request_id, subject, received_at) = (row.id, row.subject_id, row.received_at);
        if retention::user_hold_expiry(db, &subject, now).await? != 0 {
            continue;
        }
        let same_account = match subject.parse::<i32>() {
            Ok(user_id) if same_account_as_requested(db, user_id, received_at).await? => {
                Some(user_id)
            }
            _ => None,
        };
        let Some(user_id) = same_account else {
            warn!(
                request_id,
                "pending erasure does not match an account; left for an operator"
            );
            done.failed += 1;
            continue;
        };
        if legal_hold::content_hold_expiry(db, user_id, now).await? != 0
            && !erasure_would_progress(db, user_id, now).await?
        {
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
    let rows = data_request::Entity::find()
        .filter(data_request::Column::ClosedAt.is_null())
        .order_by_asc(data_request::Column::DueAt)
        .order_by_asc(data_request::Column::Id)
        .limit(QUEUE_LIMIT)
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| QueueRow {
            id: row.id,
            subject_id: row.subject_id,
            received_at: row.received_at,
            due_at: row.due_at,
            deferred_at: row.deferred_at,
        })
        .collect())
}

pub async fn overdue(db: &DatabaseConnection, now: i64) -> Result<Overdue, DbErr> {
    let held = legal_hold::owner_held_clause("r.subject_id", now);
    let filter = format!(
        "FROM data_requests r WHERE r.closed_at IS NULL AND r.due_at < ? \
         AND (r.deferred_at IS NULL OR NOT {held})"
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
        let uncancelled = retry_cancellations(&state).await;
        if uncancelled > 0 {
            outcome = OUTCOME_ERROR;
            detail.push_str(&format!(" cancel_failed={uncancelled}"));
        }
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
