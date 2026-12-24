use crate::error::{DbResult, DbResultExt};
use chrono::Utc;
use eq_sync_core::{canonical_json, merge_folder, parse_stamp};
use sea_orm::sea_query::{OnConflict, Query, SimpleExpr};
use sea_orm::{entity::prelude::*, DatabaseTransaction, Order, QueryOrder};
use serde_json::{json, Value};
use tracing::instrument;
use uuid::Uuid;

use super::super::{bookmark, sync_counter};
use super::{Column, Entity, Model};

pub(crate) fn lww_timestamp(ts: DateTimeWithTimeZone) -> String {
    ts.with_timezone(&chrono::Utc)
        .to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

const DEFAULT_FOLDER_NAMESPACE: Uuid = Uuid::from_u128(0x6f0e4c1a_2b7d_4e59_9a83_5c1d2e3f4a5b);

pub const DEFAULT_FOLDER_NAME: &str = "Bookmarks";

const SEED_TS: &str = "1970-01-01T00:00:00.000000Z";

pub const LIVE_FOLDER_QUOTA: u64 = 200;
pub const FOLDERS_PURGE_DOMAIN: &str = "folders";

pub fn default_folder_id(user_id: i32) -> String {
    Uuid::new_v5(
        &DEFAULT_FOLDER_NAMESPACE,
        format!("user:{user_id}").as_bytes(),
    )
    .to_string()
}

pub enum FolderOutcome {
    Applied(Box<Model>),
    Superseded(Box<Model>),
    Capped,
    SupersededUnstamped,
    Incomplete,
}

pub fn registers_of(row: &Model) -> Value {
    json!({
        "id": row.id,
        "isDefault": row.is_default,
        "name": { "stamp": row.name_stamp, "value": row.name },
        "position": { "stamp": row.position_stamp, "value": row.position },
        "deleted": { "stamp": row.deleted_stamp, "value": row.deleted_at.is_some() },
    })
}

impl Entity {
    pub async fn ensure_default(conn: &DatabaseTransaction, user_id: i32) -> DbResult<()> {
        let id = default_folder_id(user_id);
        if Self::load(conn, user_id, &id).await?.is_some() {
            return Ok(());
        }
        let rev = sync_counter::next_rev(conn, user_id, bookmark::BOOKMARKS_DOMAIN).await?;
        let (columns, values): (Vec<Column>, Vec<SimpleExpr>) = [
            (Column::UserId, user_id.into()),
            (Column::Id, id.into()),
            (Column::Name, DEFAULT_FOLDER_NAME.into()),
            (Column::IsDefault, true.into()),
            (Column::CreatedAt, SEED_TS.into()),
            (Column::UpdatedAt, SEED_TS.into()),
            (Column::Rev, rev.into()),
        ]
        .into_iter()
        .unzip();
        let insert = Query::insert()
            .into_table(Entity)
            .columns(columns)
            .values_panic(values)
            .to_owned();
        conn.execute(conn.get_database_backend().build(&insert))
            .await
            .map_err_to_response()?;
        Ok(())
    }

    pub async fn load(
        conn: &DatabaseTransaction,
        user_id: i32,
        id: &str,
    ) -> DbResult<Option<Model>> {
        Self::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Id.eq(id))
            .one(conn)
            .await
            .map_err_to_response()
    }

    #[instrument(skip(conn, incoming), fields(user_id = user_id, folder_id = id))]
    pub async fn merge_write(
        conn: &DatabaseTransaction,
        user_id: i32,
        id: &str,
        incoming: &Value,
        updated_at: &str,
    ) -> DbResult<FolderOutcome> {
        let is_default = id == default_folder_id(user_id);
        let mut write = incoming.clone();
        write["isDefault"] = json!(is_default);
        let existing = Self::load(conn, user_id, id).await?;
        let was_deleted = existing
            .as_ref()
            .is_some_and(|row| row.deleted_at.is_some());
        let merged = match &existing {
            Some(row) => {
                if row.scrubbed_at.is_some() {
                    return Ok(FolderOutcome::SupersededUnstamped);
                }
                let current = registers_of(row);
                let merged = merge_folder(&current, &write);
                if canonical_json(&merged) == canonical_json(&current) {
                    return Ok(FolderOutcome::Superseded(Box::new(row.clone())));
                }
                merged
            }
            None => {
                if sync_counter::is_purged(conn, user_id, FOLDERS_PURGE_DOMAIN, id).await? {
                    return Ok(FolderOutcome::SupersededUnstamped);
                }
                if write.get("name").is_none() {
                    return Ok(FolderOutcome::Incomplete);
                }
                let stamp = write["name"]["stamp"].as_str().unwrap_or_default();
                let ms = parse_stamp(stamp).map_or(0, |p| p.ms as i64);
                let floor =
                    sync_counter::floor_ms(conn, user_id, bookmark::BOOKMARKS_DOMAIN).await?;
                if floor > 0 && ms < floor {
                    return Ok(FolderOutcome::SupersededUnstamped);
                }
                if Self::count_live_for_user(conn, user_id).await? >= LIVE_FOLDER_QUOTA {
                    return Ok(FolderOutcome::Capped);
                }
                write
            }
        };

        let deleted = merged["deleted"]["value"].as_bool().unwrap_or(false);
        let deleted_stamp = merged["deleted"]["stamp"].as_str().map(str::to_string);
        let rev = sync_counter::next_rev(conn, user_id, bookmark::BOOKMARKS_DOMAIN).await?;
        let (columns, values): (Vec<Column>, Vec<SimpleExpr>) = [
            (Column::UserId, user_id.into()),
            (Column::Id, id.into()),
            (
                Column::Name,
                merged["name"]["value"].as_str().unwrap_or_default().into(),
            ),
            (Column::IsDefault, is_default.into()),
            (
                Column::Position,
                merged["position"]["value"].as_i64().into(),
            ),
            (Column::CreatedAt, updated_at.into()),
            (Column::UpdatedAt, updated_at.into()),
            (
                Column::DeletedAt,
                deleted.then(|| Utc::now().to_rfc3339()).into(),
            ),
            (Column::NameStamp, merged["name"]["stamp"].as_str().into()),
            (
                Column::PositionStamp,
                merged["position"]["stamp"].as_str().into(),
            ),
            (Column::DeletedStamp, deleted_stamp.clone().into()),
            (Column::Rev, rev.into()),
        ]
        .into_iter()
        .unzip();
        // why: an ActiveModel would re-encode the client's timestamp strings.
        let upsert = Query::insert()
            .into_table(Entity)
            .columns(columns)
            .values_panic(values)
            .on_conflict(
                OnConflict::columns([Column::UserId, Column::Id])
                    .update_columns([
                        Column::Name,
                        Column::Position,
                        Column::UpdatedAt,
                        Column::DeletedAt,
                        Column::NameStamp,
                        Column::PositionStamp,
                        Column::DeletedStamp,
                        Column::Rev,
                    ])
                    .to_owned(),
            )
            .to_owned();
        conn.execute(conn.get_database_backend().build(&upsert))
            .await
            .map_err_to_response()?;
        if deleted && !was_deleted {
            bookmark::Entity::apply_folder_delete(conn, user_id, id, deleted_stamp.as_deref())
                .await?;
        }
        let stored = Self::load(conn, user_id, id).await?;
        stored
            .map(|row| FolderOutcome::Applied(Box::new(row)))
            .ok_or_else(|| crate::error::ErrorResponse::new(crate::error::ErrorCode::QueryError))
    }

    pub async fn page_since(
        conn: &DatabaseTransaction,
        user_id: i32,
        after: i64,
        full: bool,
        limit: u64,
    ) -> DbResult<Vec<Model>> {
        let mut query = Self::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Rev.gt(after));
        if full {
            query = query.filter(Column::DeletedAt.is_null());
        }
        sea_orm::QuerySelect::limit(query.order_by(Column::Rev, Order::Asc), limit)
            .all(conn)
            .await
            .map_err_to_response()
    }

    pub async fn count_live_for_user(conn: &DatabaseTransaction, user_id: i32) -> DbResult<u64> {
        Self::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::DeletedAt.is_null())
            .count(conn)
            .await
            .map_err_to_response()
    }
}
