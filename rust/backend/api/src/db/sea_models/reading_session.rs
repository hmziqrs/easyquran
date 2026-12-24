use crate::error::{DbResult, DbResultExt};
use chrono::Utc;
use eq_sync_core::{canonical_json, format_stamp, merge_thread, parse_stamp};
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::{Func, OnConflict, Query, SimpleExpr};
use sea_orm::{
    Condition, DatabaseTransaction, FromQueryResult, Order, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::instrument;

use super::{reading_progress, sync_counter};

const LIVE_SESSION_QUOTA: u64 = 10_000;
pub const STALE_AFTER_DAYS: i64 = 30;
pub const SESSIONS_DOMAIN: &str = "sessions";

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "reading_sessions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub user_id: i32,
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub origin: String,
    pub origin_ref: Option<String>,
    pub scope: String,
    pub bound_end: Option<String>,
    pub surah: i32,
    pub ayah: i32,
    pub local_page: Option<i32>,
    pub ratio: Option<f64>,
    pub source_id: Option<String>,
    pub device: String,
    pub started_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub ended_at: Option<DateTimeWithTimeZone>,
    pub end_reason: Option<String>,
    pub deleted_at: Option<DateTimeWithTimeZone>,
    pub identity_stamp: Option<String>,
    pub cursor_stamp: Option<String>,
    pub lifecycle_stamp: Option<String>,
    pub state: String,
    pub device_id: Option<String>,
    pub rev: i64,
    pub scrubbed_at: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::user::Entity",
        from = "Column::UserId",
        to = "super::user::Column::Id"
    )]
    User,
}

impl Related<super::user::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::User.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

#[derive(Clone, Debug, FromQueryResult, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionListItem {
    pub id: String,
    pub origin: String,
    pub origin_ref: Option<String>,
    pub scope: String,
    pub bound_end: Option<String>,
    pub surah: i32,
    pub ayah: i32,
    pub local_page: Option<i32>,
    pub ratio: Option<f64>,
    pub source_id: Option<String>,
    pub device: String,
    pub device_id: Option<String>,
    pub started_at: String,
    pub updated_at: String,
    pub ended_at: Option<String>,
    pub end_reason: Option<String>,
    pub state: String,
    pub identity_stamp: Option<String>,
    pub cursor_stamp: Option<String>,
    pub lifecycle_stamp: Option<String>,
    pub rev: i64,
}

impl SessionListItem {
    pub fn registers(&self) -> Value {
        json!({
            "id": self.id,
            "identity": { "stamp": self.identity_stamp, "value": {
                "origin": self.origin, "originRef": self.origin_ref, "scope": self.scope,
                "boundEnd": self.bound_end, "startedAt": self.started_at,
            }},
            "cursor": { "stamp": self.cursor_stamp, "value": {
                "surah": self.surah, "ayah": self.ayah, "localPage": self.local_page,
                "ratio": self.ratio, "sourceId": self.source_id, "device": self.device,
                "deviceId": self.device_id,
            }},
            "lifecycle": { "stamp": self.lifecycle_stamp, "value": {
                "state": self.state, "endedAt": self.ended_at, "endReason": self.end_reason,
            }},
        })
    }

    pub fn to_wire(&self) -> Value {
        if self.state == "deleted" {
            return json!({
                "id": self.id, "state": self.state, "rev": self.rev,
                "identityStamp": self.identity_stamp, "cursorStamp": self.cursor_stamp,
                "lifecycleStamp": self.lifecycle_stamp,
            });
        }
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn stamps(&self) -> Value {
        json!({
            "identity": self.identity_stamp, "cursor": self.cursor_stamp,
            "lifecycle": self.lifecycle_stamp,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressListItem {
    pub surah: i32,
    pub furthest_ayah: i32,
    pub updated_at: String,
    pub rev: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullScope {
    Changes,
    Open,
    Kept,
}

pub enum ThreadOutcome {
    Applied(Box<SessionListItem>),
    Superseded(Box<SessionListItem>),
    Capped,
    SupersededUnstamped,
    Incomplete,
}

const LIST_COLUMNS: [Column; 21] = [
    Column::Id,
    Column::Origin,
    Column::OriginRef,
    Column::Scope,
    Column::BoundEnd,
    Column::Surah,
    Column::Ayah,
    Column::LocalPage,
    Column::Ratio,
    Column::SourceId,
    Column::Device,
    Column::DeviceId,
    Column::StartedAt,
    Column::UpdatedAt,
    Column::EndedAt,
    Column::EndReason,
    Column::State,
    Column::IdentityStamp,
    Column::CursorStamp,
    Column::LifecycleStamp,
    Column::Rev,
];

fn cursor_or_blank() -> SimpleExpr {
    Func::coalesce([Expr::col(Column::CursorStamp).into(), Expr::val("").into()]).into()
}

fn list_query() -> Select<Entity> {
    Entity::find().select_only().columns(LIST_COLUMNS)
}

fn stale_cutoff_stamp() -> String {
    let cutoff = Utc::now() - chrono::Duration::days(STALE_AFTER_DAYS);
    format_stamp(cutoff.timestamp_millis().max(0) as u64, 0, "")
}

fn text(register: &Value, field: &str) -> Option<String> {
    register["value"][field].as_str().map(str::to_string)
}

fn stamp(register: &Value) -> Option<String> {
    register["stamp"].as_str().map(str::to_string)
}

fn stamp_ms(register: &Value) -> i64 {
    stamp(register)
        .and_then(|s| parse_stamp(&s))
        .map_or(0, |p| p.ms as i64)
}

fn stamp_above(floor: &str, mine: &str) -> Option<String> {
    let floor = parse_stamp(floor)?;
    let mine = parse_stamp(mine)?;
    let (ms, counter) = match floor.counter {
        0xffff => (floor.ms + 1, 0),
        counter => (floor.ms, counter + 1),
    };
    Some(format_stamp(ms, counter, &mine.device))
}

fn finishes_a_deleted_thread(current: &Value, incoming: &Value) -> bool {
    text(current, "state").as_deref() == Some("deleted")
        && text(incoming, "state").as_deref() == Some("ended")
        && text(incoming, "endedAt") != text(current, "endedAt")
}

fn outrank_unseen_end(current: &Value, incoming: &mut Value) {
    let deletes_unseen_end = text(current, "state").as_deref() == Some("ended")
        && text(incoming, "state").as_deref() == Some("deleted")
        && text(incoming, "endedAt") != text(current, "endedAt");
    if !deletes_unseen_end {
        return;
    }
    let (Some(end), Some(delete)) = (stamp(current), stamp(incoming)) else {
        return;
    };
    if delete < end {
        if let Some(above) = stamp_above(&end, &delete) {
            incoming["stamp"] = Value::String(above);
        }
    }
}

impl Entity {
    async fn load<C: ConnectionTrait>(
        conn: &C,
        user_id: i32,
        id: &str,
    ) -> DbResult<Option<SessionListItem>> {
        list_query()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Id.eq(id))
            .into_model::<SessionListItem>()
            .one(conn)
            .await
            .map_err_to_response()
    }

    async fn is_scrubbed<C: ConnectionTrait>(conn: &C, user_id: i32, id: &str) -> DbResult<bool> {
        let at = Self::find()
            .select_only()
            .column(Column::ScrubbedAt)
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Id.eq(id))
            .into_tuple::<Option<String>>()
            .one(conn)
            .await
            .map_err_to_response()?;
        Ok(at.flatten().is_some())
    }

    #[instrument(skip(conn, incoming, updated_at), fields(user_id = user_id, session_id = id))]
    pub async fn merge_write(
        conn: &DatabaseTransaction,
        user_id: i32,
        id: &str,
        incoming: &Value,
        updated_at: &str,
    ) -> DbResult<ThreadOutcome> {
        let existing = Self::load(conn, user_id, id).await?;
        let merged = match &existing {
            Some(row) => {
                if Self::is_scrubbed(conn, user_id, id).await? {
                    return Ok(ThreadOutcome::SupersededUnstamped);
                }
                let current = row.registers();
                let mut incoming = incoming.clone();
                if incoming.get("lifecycle").is_some() {
                    let lifecycle = &current["lifecycle"];
                    if finishes_a_deleted_thread(lifecycle, &incoming["lifecycle"]) {
                        return Ok(ThreadOutcome::SupersededUnstamped);
                    }
                    outrank_unseen_end(lifecycle, &mut incoming["lifecycle"]);
                }
                let merged = merge_thread(&current, &incoming);
                if canonical_json(&merged) == canonical_json(&current) {
                    return Ok(ThreadOutcome::Superseded(Box::new(row.clone())));
                }
                merged
            }
            None => {
                if sync_counter::is_purged(conn, user_id, SESSIONS_DOMAIN, id).await? {
                    return Ok(ThreadOutcome::SupersededUnstamped);
                }
                if incoming.get("identity").is_none() || incoming.get("cursor").is_none() {
                    return Ok(ThreadOutcome::Incomplete);
                }
                let floor = sync_counter::floor_ms(conn, user_id, SESSIONS_DOMAIN).await?;
                if floor > 0 && stamp_ms(&incoming["cursor"]) < floor {
                    return Ok(ThreadOutcome::SupersededUnstamped);
                }
                if Self::count_live_for_user(conn, user_id).await? >= LIVE_SESSION_QUOTA {
                    return Ok(ThreadOutcome::Capped);
                }
                let mut fresh = incoming.clone();
                if fresh.get("lifecycle").is_none() {
                    fresh["lifecycle"] = json!({ "stamp": null, "value": {
                        "state": "open", "endedAt": null, "endReason": null,
                    }});
                }
                fresh
            }
        };

        let rev = sync_counter::next_rev(conn, user_id, SESSIONS_DOMAIN).await?;
        let (identity, cursor, lifecycle) =
            (&merged["identity"], &merged["cursor"], &merged["lifecycle"]);
        let state = text(lifecycle, "state").unwrap_or_else(|| "open".to_string());
        let deleted_at = (state == "deleted").then(|| Utc::now().to_rfc3339());
        let (columns, values): (Vec<Column>, Vec<SimpleExpr>) = [
            (Column::UserId, user_id.into()),
            (Column::Id, id.into()),
            (Column::Origin, text(identity, "origin").into()),
            (Column::OriginRef, text(identity, "originRef").into()),
            (Column::Scope, text(identity, "scope").into()),
            (Column::BoundEnd, text(identity, "boundEnd").into()),
            (
                Column::Surah,
                cursor["value"]["surah"].as_i64().unwrap_or(1).into(),
            ),
            (
                Column::Ayah,
                cursor["value"]["ayah"].as_i64().unwrap_or(1).into(),
            ),
            (
                Column::LocalPage,
                cursor["value"]["localPage"].as_i64().into(),
            ),
            (Column::Ratio, cursor["value"]["ratio"].as_f64().into()),
            (Column::SourceId, text(cursor, "sourceId").into()),
            (Column::Device, text(cursor, "device").into()),
            (Column::DeviceId, text(cursor, "deviceId").into()),
            (Column::StartedAt, text(identity, "startedAt").into()),
            (Column::UpdatedAt, updated_at.into()),
            (Column::EndedAt, text(lifecycle, "endedAt").into()),
            (Column::EndReason, text(lifecycle, "endReason").into()),
            (Column::DeletedAt, deleted_at.into()),
            (Column::State, state.into()),
            (Column::IdentityStamp, stamp(identity).into()),
            (Column::CursorStamp, stamp(cursor).into()),
            (Column::LifecycleStamp, stamp(lifecycle).into()),
            (Column::Rev, rev.into()),
        ]
        .into_iter()
        .unzip();
        // why: an ActiveModel would re-encode the client's timestamp strings, which are compared as text.
        let upsert = Query::insert()
            .into_table(Entity)
            .columns(columns.clone())
            .values_panic(values)
            .on_conflict(
                OnConflict::columns([Column::UserId, Column::Id])
                    .update_columns(columns.into_iter().skip(2))
                    .to_owned(),
            )
            .to_owned();
        conn.execute(conn.get_database_backend().build(&upsert))
            .await
            .map_err_to_response()?;
        let stored = Self::load(conn, user_id, id).await?;
        stored
            .map(|row| ThreadOutcome::Applied(Box::new(row)))
            .ok_or_else(|| crate::error::ErrorResponse::new(crate::error::ErrorCode::QueryError))
    }

    pub async fn page_since<C: ConnectionTrait>(
        conn: &C,
        user_id: i32,
        after: i64,
        scope: PullScope,
        limit: u64,
    ) -> DbResult<Vec<SessionListItem>> {
        let query = list_query()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Rev.gt(after));
        let query = match scope {
            PullScope::Changes => query,
            PullScope::Open => query
                .filter(Column::State.eq("open"))
                .filter(Expr::expr(cursor_or_blank()).gte(stale_cutoff_stamp())),
            PullScope::Kept => query.filter(Column::State.ne("deleted")),
        };
        query
            .order_by_asc(Column::Rev)
            .limit(limit)
            .into_model::<SessionListItem>()
            .all(conn)
            .await
            .map_err_to_response()
    }

    pub async fn list_archive<C: ConnectionTrait>(
        conn: &C,
        user_id: i32,
        before: Option<(&str, &str)>,
        limit: u64,
    ) -> DbResult<Vec<SessionListItem>> {
        let mut query = list_query()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::State.ne("deleted"))
            .filter(
                Condition::any()
                    .add(Column::State.eq("ended"))
                    .add(Expr::expr(cursor_or_blank()).lt(stale_cutoff_stamp())),
            );
        if let Some((ts, id)) = before {
            let same_time = Condition::all()
                .add(Expr::expr(cursor_or_blank()).eq(ts))
                .add(Column::Id.lt(id));
            query = query.filter(
                Condition::any()
                    .add(Expr::expr(cursor_or_blank()).lt(ts))
                    .add(same_time),
            );
        }
        query
            .order_by(cursor_or_blank(), Order::Desc)
            .order_by_desc(Column::Id)
            .limit(limit)
            .into_model::<SessionListItem>()
            .all(conn)
            .await
            .map_err_to_response()
    }

    pub async fn upsert_progress(
        conn: &DatabaseTransaction,
        user_id: i32,
        surah: i32,
        furthest_ayah: i32,
        updated_at: &str,
    ) -> DbResult<bool> {
        let stored = reading_progress::Entity::find()
            .select_only()
            .column(reading_progress::Column::FurthestAyah)
            .filter(reading_progress::Column::UserId.eq(user_id))
            .filter(reading_progress::Column::Surah.eq(surah))
            .into_tuple::<i32>()
            .one(conn)
            .await
            .map_err_to_response()?;
        if stored.is_some_and(|ayah| ayah >= furthest_ayah) {
            return Ok(false);
        }
        let rev = sync_counter::next_rev(conn, user_id, SESSIONS_DOMAIN).await?;
        reading_progress::Entity::insert(reading_progress::ActiveModel {
            user_id: Set(user_id),
            surah: Set(surah),
            furthest_ayah: Set(furthest_ayah),
            updated_at: Set(updated_at.to_string()),
            rev: Set(rev),
        })
        .on_conflict(
            OnConflict::columns([
                reading_progress::Column::UserId,
                reading_progress::Column::Surah,
            ])
            .update_columns([
                reading_progress::Column::FurthestAyah,
                reading_progress::Column::UpdatedAt,
                reading_progress::Column::Rev,
            ])
            .to_owned(),
        )
        .exec_without_returning(conn)
        .await
        .map_err_to_response()?;
        Ok(true)
    }

    pub async fn progress_since<C: ConnectionTrait>(
        conn: &C,
        user_id: i32,
        after: i64,
        limit: u64,
    ) -> DbResult<Vec<ProgressListItem>> {
        let rows = reading_progress::Entity::find()
            .filter(reading_progress::Column::UserId.eq(user_id))
            .filter(reading_progress::Column::Rev.gt(after))
            .order_by_asc(reading_progress::Column::Rev)
            .limit(limit)
            .all(conn)
            .await
            .map_err_to_response()?;
        Ok(rows
            .into_iter()
            .map(|row| ProgressListItem {
                surah: row.surah,
                furthest_ayah: row.furthest_ayah,
                updated_at: row.updated_at,
                rev: row.rev,
            })
            .collect())
    }

    async fn count_live_for_user(conn: &DatabaseTransaction, user_id: i32) -> DbResult<u64> {
        Self::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::State.ne("deleted"))
            .count(conn)
            .await
            .map_err_to_response()
    }
}
