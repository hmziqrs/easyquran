use chrono::Utc;
use sea_orm::{
    ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, EntityTrait, QueryOrder,
    QuerySelect, Statement, TransactionTrait,
};
use serde_json::json;

use crate::db::sea_models::legal_hold::{self, model::Model, subject, NewHold};
use crate::error::{DbResult, ErrorCode, ErrorResponse};

use super::audit::{self, AuditAction, AuditEvent};
use super::data_request::SUBJECT_MEDIA;
use super::retention::{subject_hold_expiry, NEVER_EXPIRES};

const UNDELETABLE: &str = "This item cannot be deleted";
const UNDELETABLE_HELD: &str = "Content here is under a legal hold, so it cannot be deleted";

#[derive(Debug, Clone, Copy)]
pub enum PostScope {
    Post(i32),
    Category(i32),
}

fn live_hold(now: i64) -> String {
    format!("h.released_at IS NULL AND (h.auto_release = 0 OR h.expires_at > {now})")
}

async fn claim_write_lock<C: ConnectionTrait>(conn: &C) -> Result<(), DbErr> {
    conn.execute_unprepared("UPDATE legal_holds SET renewals = renewals WHERE 0")
        .await?;
    Ok(())
}

fn owned_content_match(owner: &str) -> String {
    let mine = format!(
        "(CAST(m.uploader_id AS TEXT) = {owner} OR (m.uploader_id IS NULL AND EXISTS \
         (SELECT 1 FROM users u WHERE u.avatar_id = m.id AND CAST(u.id AS TEXT) = {owner})))"
    );
    format!(
        "(s.subject_kind = 'comment' AND EXISTS (SELECT 1 FROM post_comments c \
          WHERE CAST(c.id AS TEXT) = s.subject_id AND CAST(c.user_id AS TEXT) = {owner})) \
         OR (s.subject_kind = 'post' AND EXISTS (SELECT 1 FROM posts p \
          WHERE CAST(p.id AS TEXT) = s.subject_id AND CAST(p.author_id AS TEXT) = {owner})) \
         OR (s.subject_kind = 'media' AND EXISTS (SELECT 1 FROM media m \
          WHERE CAST(m.id AS TEXT) = s.subject_id AND {mine})) \
         OR (s.subject_kind = 'post' AND EXISTS (SELECT 1 FROM posts f \
          JOIN media m ON m.id = f.featured_image_id \
          WHERE CAST(f.id AS TEXT) = s.subject_id AND {mine})) \
         OR (s.subject_kind = 'user' AND EXISTS (SELECT 1 FROM users a \
          JOIN media m ON m.id = a.avatar_id \
          WHERE CAST(a.id AS TEXT) = s.subject_id AND {mine}))"
    )
}

pub(crate) fn owner_held_clause(owner: &str, now: i64) -> String {
    let live = live_hold(now);
    let content = owned_content_match(owner);
    format!(
        "EXISTS (SELECT 1 FROM legal_holds h JOIN legal_hold_subjects s ON s.hold_id = h.id \
         WHERE {live} AND ((s.subject_kind = 'user' AND s.subject_id = {owner}) OR {content}))"
    )
}

pub async fn content_hold_expiry<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    now: i64,
) -> Result<i64, DbErr> {
    let live = live_hold(now);
    let content = owned_content_match(&format!("'{user_id}'"));
    let row = conn
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT IFNULL(MAX(CASE WHEN h.auto_release = 0 THEN {NEVER_EXPIRES} \
                 ELSE h.expires_at END), 0) FROM legal_holds h \
                 JOIN legal_hold_subjects s ON s.hold_id = h.id WHERE {live} AND ({content})"
            ),
        ))
        .await?;
    match row {
        Some(row) => row.try_get_by_index::<i64>(0),
        None => Ok(0),
    }
}

pub async fn refuse_if_posts_held<C: ConnectionTrait>(
    conn: &C,
    scope: PostScope,
    staff: bool,
) -> DbResult<()> {
    claim_write_lock(conn).await?;
    if !posts_held(conn, scope, Utc::now().timestamp()).await? {
        return Ok(());
    }
    let refused = ErrorResponse::new(ErrorCode::OperationNotAllowed);
    if !staff {
        return Err(refused.with_message(UNDELETABLE));
    }
    Err(refused
        .with_message(UNDELETABLE_HELD)
        .with_context(json!({ "reason": "legal_hold" })))
}

async fn posts_held<C: ConnectionTrait>(
    conn: &C,
    scope: PostScope,
    now: i64,
) -> Result<bool, DbErr> {
    let (column, id) = match scope {
        PostScope::Post(id) => ("id", id),
        PostScope::Category(id) => ("category_id", id),
    };
    let live = live_hold(now);
    let row = conn
        .query_one(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            format!(
                "WITH doomed AS (SELECT id, author_id FROM posts WHERE {column} = ?), \
                 doomed_comments AS (SELECT c.id, c.user_id FROM post_comments c \
                  JOIN doomed d ON d.id = c.post_id) \
                 SELECT 1 FROM legal_holds h JOIN legal_hold_subjects s ON s.hold_id = h.id \
                 WHERE {live} AND (\
                  (s.subject_kind = 'post' \
                   AND s.subject_id IN (SELECT CAST(id AS TEXT) FROM doomed)) \
                  OR (s.subject_kind = 'comment' \
                   AND s.subject_id IN (SELECT CAST(id AS TEXT) FROM doomed_comments)) \
                  OR (s.subject_kind = 'user' AND s.subject_id IN (\
                   SELECT CAST(author_id AS TEXT) FROM doomed \
                   UNION SELECT CAST(user_id AS TEXT) FROM doomed_comments \
                   UNION SELECT CAST(f.user_id AS TEXT) FROM comment_flags f \
                    JOIN doomed_comments dc ON dc.id = f.comment_id))) \
                 LIMIT 1"
            ),
            [id.into()],
        ))
        .await?;
    Ok(row.is_some())
}

pub async fn refuse_if_held<C: ConnectionTrait>(
    conn: &C,
    subjects: &[(&str, i32)],
) -> DbResult<()> {
    if held_until(conn, subjects, Utc::now().timestamp()).await? != 0 {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed).with_message(UNDELETABLE));
    }
    Ok(())
}

async fn held_until<C: ConnectionTrait>(
    conn: &C,
    subjects: &[(&str, i32)],
    now: i64,
) -> Result<i64, DbErr> {
    let mut until = 0;
    for (kind, id) in subjects {
        until = until.max(subject_hold_expiry(conn, kind, &id.to_string(), now).await?);
    }
    Ok(until)
}

pub async fn media_subjects<C: ConnectionTrait>(
    conn: &C,
    media_id: i32,
) -> Result<Vec<(&'static str, i32)>, DbErr> {
    let rows = conn
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT 'user' AS kind, uploader_id AS id FROM media \
              WHERE id = ? AND uploader_id IS NOT NULL \
             UNION SELECT 'user', id FROM users WHERE avatar_id = ? \
             UNION SELECT 'post', id FROM posts WHERE featured_image_id = ?",
            [media_id.into(), media_id.into(), media_id.into()],
        ))
        .await?;
    let mut subjects = vec![(SUBJECT_MEDIA, media_id)];
    for row in rows {
        let kind = if row.try_get_by_index::<String>(0)? == "post" {
            "post"
        } else {
            "user"
        };
        subjects.push((kind, row.try_get_by_index::<i32>(1)?));
    }
    Ok(subjects)
}

pub async fn media_hold_expiry<C: ConnectionTrait>(
    conn: &C,
    media_id: i32,
    now: i64,
) -> Result<i64, DbErr> {
    let subjects = media_subjects(conn, media_id).await?;
    held_until(conn, &subjects, now).await
}

pub async fn place(db: &DatabaseConnection, actor: Option<i32>, new: NewHold) -> DbResult<Model> {
    let txn = db.begin().await?;
    let hold = legal_hold::actions::place(&txn, new, Utc::now()).await?;
    audit::record(
        &txn,
        AuditEvent {
            actor_id: actor,
            action: AuditAction::LegalHoldPlace,
            resource_id: hold.id.to_string(),
            metadata: json!({ "retention_class": hold.retention_class }),
        },
    )
    .await?;
    txn.commit().await?;
    Ok(hold)
}

pub async fn renew(db: &DatabaseConnection, actor: Option<i32>, hold_id: i64) -> DbResult<Model> {
    let txn = db.begin().await?;
    let hold = legal_hold::actions::renew(&txn, hold_id, Utc::now())
        .await?
        .ok_or_else(|| ErrorResponse::new(ErrorCode::OperationNotAllowed))?;
    audit::record(
        &txn,
        AuditEvent {
            actor_id: actor,
            action: AuditAction::LegalHoldRenew,
            resource_id: hold.id.to_string(),
            metadata: json!({ "renewals": hold.renewals, "preserve_until": hold.preserve_until }),
        },
    )
    .await?;
    txn.commit().await?;
    Ok(hold)
}

pub struct HoldView {
    pub hold: Model,
    pub subjects: Vec<subject::Model>,
}

pub async fn list(db: &DatabaseConnection, limit: u64) -> DbResult<Vec<HoldView>> {
    let holds = legal_hold::model::Entity::find()
        .order_by_desc(legal_hold::model::Column::Id)
        .limit(limit)
        .all(db)
        .await?;
    let mut out = Vec::with_capacity(holds.len());
    for hold in holds {
        let subjects = legal_hold::actions::subjects_for(db, hold.id).await?;
        out.push(HoldView { hold, subjects });
    }
    Ok(out)
}
