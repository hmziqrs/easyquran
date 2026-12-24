use std::collections::HashMap;

use chrono::Utc;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{DatabaseBackend, QuerySelect, QueryTrait, Set, Statement};
use serde_json::Value;

use super::reading_session::SESSIONS_DOMAIN;
use super::{app_constant, sync_clamped_stamp, sync_purged_id, user};
use crate::error::{DbResult, DbResultExt, ErrorCode, ErrorResponse};
use crate::services::{data_request, retention};

const SYNC_EPOCH_KEY: &str = "sync_epoch";

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "sync_counters")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub user_id: i32,
    #[sea_orm(primary_key, auto_increment = false)]
    pub domain: String,
    pub rev: i64,
    pub floor_rev: i64,
    pub floor_ms: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub async fn ensure_account_open<C: ConnectionTrait>(conn: &C, user_id: i32) -> DbResult<()> {
    let row = user::Entity::find()
        .select_only()
        .column(user::Column::Id)
        .filter(user::Column::Id.eq(user_id))
        .filter(user::Column::Email.ne(format!("erased-{user_id}@erased.invalid")))
        .into_tuple::<i32>()
        .one(conn)
        .await
        .map_err_to_response()?;
    let pending = data_request::erasure_pending(conn, user_id)
        .await
        .map_err_to_response()?;
    if row.is_none() || pending {
        return Err(ErrorResponse::new(ErrorCode::Unauthorized));
    }
    Ok(())
}

pub async fn next_rev<C: ConnectionTrait>(conn: &C, user_id: i32, domain: &str) -> DbResult<i64> {
    let mut upsert = Entity::insert(ActiveModel {
        user_id: Set(user_id),
        domain: Set(domain.to_string()),
        rev: Set(1),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::columns([Column::UserId, Column::Domain])
            .value(Column::Rev, Expr::col((Entity, Column::Rev)).add(1))
            .to_owned(),
    )
    .into_query();
    upsert.returning_col(Column::Rev);
    let row = conn
        .query_one(conn.get_database_backend().build(&upsert))
        .await
        .map_err_to_response()?;
    match row {
        Some(r) => r.try_get("", "rev").map_err_to_response(),
        None => Ok(1),
    }
}

async fn read_i64<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    domain: &str,
    column: Column,
) -> DbResult<i64> {
    let value = Entity::find()
        .select_only()
        .column(column)
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Domain.eq(domain))
        .into_tuple::<i64>()
        .one(conn)
        .await
        .map_err_to_response()?;
    Ok(value.unwrap_or(0))
}

pub async fn current_rev<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    domain: &str,
) -> DbResult<i64> {
    read_i64(conn, user_id, domain, Column::Rev).await
}

pub async fn floor_rev<C: ConnectionTrait>(conn: &C, user_id: i32, domain: &str) -> DbResult<i64> {
    read_i64(conn, user_id, domain, Column::FloorRev).await
}

pub async fn floor_ms<C: ConnectionTrait>(conn: &C, user_id: i32, domain: &str) -> DbResult<i64> {
    let stored = read_i64(conn, user_id, domain, Column::FloorMs).await?;
    // why: the retention sweep raises floor_ms for bookmarks only, though it purges sessions too.
    if domain != SESSIONS_DOMAIN || floor_rev(conn, user_id, domain).await? == 0 {
        return Ok(stored);
    }
    let purged_before = (Utc::now().timestamp() - retention::TOMBSTONE_DAYS * 86_400) * 1_000;
    Ok(stored.max(purged_before))
}

pub async fn is_purged<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    domain: &str,
    id: &str,
) -> DbResult<bool> {
    let row = sync_purged_id::Entity::find()
        .filter(sync_purged_id::Column::UserId.eq(user_id))
        .filter(sync_purged_id::Column::Domain.eq(domain))
        .filter(sync_purged_id::Column::RowId.eq(id))
        .one(conn)
        .await
        .map_err_to_response()?;
    Ok(row.is_some())
}

pub async fn pin_clamped_stamps<C: ConnectionTrait>(
    conn: &C,
    user_id: i32,
    domain: &str,
    row_id: &str,
    incoming: &mut Value,
    sent: &[(&str, Option<&str>)],
) -> DbResult<Vec<(String, String)>> {
    use sync_clamped_stamp::Column as Pin;
    let rows = sync_clamped_stamp::Entity::find()
        .filter(Pin::UserId.eq(user_id))
        .filter(Pin::Domain.eq(domain))
        .filter(Pin::RowId.eq(row_id))
        .all(conn)
        .await
        .map_err_to_response()?;
    let pinned: HashMap<(String, String), String> = rows
        .into_iter()
        .map(|row| ((row.register, row.raw), row.assigned))
        .collect();
    let now = Utc::now().timestamp();
    let mut clamped = Vec::new();
    for &(register, raw) in sent {
        let Some(raw) = raw else { continue };
        let Some(bounded) = incoming[register]["stamp"].as_str().map(str::to_string) else {
            continue;
        };
        if let Some(assigned) = pinned.get(&(register.to_string(), raw.to_string())) {
            incoming[register]["stamp"] = Value::String(assigned.clone());
            clamped.push((register.to_string(), assigned.clone()));
        } else if bounded != raw {
            clamped.push((register.to_string(), bounded.clone()));
            sync_clamped_stamp::Entity::insert(sync_clamped_stamp::ActiveModel {
                user_id: Set(user_id),
                domain: Set(domain.to_string()),
                row_id: Set(row_id.to_string()),
                register: Set(register.to_string()),
                raw: Set(raw.to_string()),
                assigned: Set(bounded),
                created_at: Set(now),
            })
            .on_conflict(
                OnConflict::columns([
                    Pin::UserId,
                    Pin::Domain,
                    Pin::RowId,
                    Pin::Register,
                    Pin::Raw,
                ])
                .do_nothing()
                .to_owned(),
            )
            .exec_without_returning(conn)
            .await
            .map_err_to_response()?;
        }
    }
    Ok(clamped)
}

pub struct SyncRow<'a> {
    pub user_id: i32,
    pub domain: &'a str,
    pub table: &'a str,
    pub key_column: &'a str,
    pub key: &'a str,
}

pub async fn report_clamped<C: ConnectionTrait>(
    conn: &C,
    row: SyncRow<'_>,
    clamped: &[(&str, &str)],
    verdict: &mut Value,
) -> DbResult<()> {
    let mut hidden = false;
    for &(register, assigned) in clamped {
        let held = &verdict["stamps"][register];
        if held.is_string() && held.as_str() != Some(assigned) {
            verdict["stamps"][register] = Value::String(assigned.to_string());
            hidden = true;
        }
    }
    if !hidden || verdict["status"] != "superseded" {
        return Ok(());
    }
    // why: the client takes the lower stamp onto its own value, so it must be sent the stored row again.
    let rev = next_rev(conn, row.user_id, row.domain).await?;
    let sql = format!(
        "UPDATE {} SET rev = ? WHERE user_id = ? AND {} = ?",
        row.table, row.key_column
    );
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        &sql,
        [rev.into(), row.user_id.into(), row.key.into()],
    ))
    .await
    .map_err_to_response()?;
    Ok(())
}

pub async fn bump_sync_epoch<C: ConnectionTrait>(conn: &C) -> Result<String, sea_orm::DbErr> {
    let epoch = uuid::Uuid::new_v4().to_string();
    let now = Utc::now().fixed_offset();
    app_constant::Entity::insert(app_constant::ActiveModel {
        key: Set(SYNC_EPOCH_KEY.to_string()),
        value: Set(epoch.clone()),
        source: Set("ops".to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::column(app_constant::Column::Key)
            .update_columns([app_constant::Column::Value, app_constant::Column::UpdatedAt])
            .to_owned(),
    )
    .exec_without_returning(conn)
    .await?;
    Ok(epoch)
}

pub async fn sync_epoch<C: ConnectionTrait>(conn: &C) -> DbResult<String> {
    let value = app_constant::Entity::find()
        .select_only()
        .column(app_constant::Column::Value)
        .filter(app_constant::Column::Key.eq(SYNC_EPOCH_KEY))
        .into_tuple::<String>()
        .one(conn)
        .await
        .map_err_to_response()?;
    Ok(value.unwrap_or_else(|| "1".to_string()))
}
