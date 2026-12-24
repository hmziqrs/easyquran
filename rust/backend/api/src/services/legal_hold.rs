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
use super::retention::subject_hold_expiry;

const UNDELETABLE: &str = "This item cannot be deleted";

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
