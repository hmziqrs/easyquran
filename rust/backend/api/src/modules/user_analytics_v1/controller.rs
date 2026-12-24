use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use axum_macros::debug_handler;
use chrono::{DateTime, FixedOffset, Utc};
use sea_orm::sea_query::{Alias, Expr, Func, IntoIden, OnConflict};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection, DatabaseTransaction,
    EntityTrait, QueryFilter, QueryOrder, QuerySelect, Select, Set, Statement, TransactionTrait,
};
use serde_json::{json, Value};
use tracing::instrument;

use rux_request_gate::InMemoryStore;

use crate::{
    db::sea_models::{
        bookmark_folder::lww_timestamp, reading_ayah_total, reading_daily, reading_event,
    },
    error::{DbResult, DbResultExt, ErrorCode, ErrorResponse},
    extractors::ValidatedJson,
    quran::QuranStore,
    services::{
        auth::AuthSession,
        write_ceiling::{ceiling_error, CeilingLedger},
    },
    AppState,
};

use super::validator::{ReadingEventItem, V1EventsPayload};

const RETENTION_DAYS: i64 = 90;
const CLOCK_SKEW_ALLOWANCE_SECS: i64 = 60;

fn clamp_at(at: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
    let ceiling = Utc::now() + chrono::Duration::seconds(CLOCK_SKEW_ALLOWANCE_SECS);
    if at.with_timezone(&Utc) > ceiling {
        ceiling.fixed_offset()
    } else {
        at
    }
}

fn ensure_real_verse(quran: &QuranStore, surah: i32, ayah: i32) -> Result<(), ErrorResponse> {
    let real = quran
        .meta()
        .sura(surah as u16)
        .and_then(|s| s.global_of(ayah as u16))
        .is_some();
    if real {
        Ok(())
    } else {
        Err(ErrorResponse::new(ErrorCode::InvalidInput)
            .with_message("verse is not within its surah's ayah count"))
    }
}

async fn purge_expired(tx: &DatabaseTransaction, user_id: i32) -> DbResult<()> {
    let cutoff =
        lww_timestamp((Utc::now() - chrono::Duration::days(RETENTION_DAYS)).fixed_offset());
    tx.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        r#"DELETE FROM reading_events
           WHERE user_id = ?
             AND (julianday(created_at) IS NULL OR julianday(created_at) < julianday(?))"#,
        [user_id.into(), cutoff.into()],
    ))
    .await
    .map_err_to_response()?;
    Ok(())
}

async fn insert_event(
    tx: &DatabaseTransaction,
    user_id: i32,
    e: &ReadingEventItem,
) -> DbResult<()> {
    let created_at = lww_timestamp(clamp_at(e.at));
    let inserted = reading_event::Entity::insert(reading_event::ActiveModel {
        user_id: Set(user_id),
        id: Set(e.id.clone()),
        session_id: Set(e.session_id.clone()),
        surah: Set(e.surah),
        ayah: Set(e.ayah),
        source_id: Set(e.source_id.clone()),
        ms: Set(e.ms),
        local_day: Set(e.local_day.clone()),
        created_at: Set(created_at.clone()),
    })
    .on_conflict(
        OnConflict::columns([reading_event::Column::UserId, reading_event::Column::Id])
            .do_nothing()
            .to_owned(),
    )
    .exec_without_returning(tx)
    .await
    .map_err_to_response()?;
    if inserted == 0 {
        return Ok(());
    }
    add_to_daily(tx, user_id, e).await?;
    add_to_ayah_totals(tx, user_id, e, created_at).await
}

fn excluded(column: impl IntoIden + 'static) -> Expr {
    Expr::col((Alias::new("excluded"), column))
}

async fn add_to_daily(
    tx: &DatabaseTransaction,
    user_id: i32,
    e: &ReadingEventItem,
) -> DbResult<()> {
    use reading_daily::{ActiveModel, Column, Entity};
    Entity::insert(ActiveModel {
        user_id: Set(user_id),
        local_day: Set(e.local_day.clone()),
        surah: Set(e.surah),
        ayahs_read: Set(1),
        ms: Set(e.ms),
    })
    .on_conflict(
        OnConflict::columns([Column::UserId, Column::LocalDay, Column::Surah])
            .value(
                Column::AyahsRead,
                Expr::col((Entity, Column::AyahsRead)).add(1),
            )
            .value(
                Column::Ms,
                Expr::col((Entity, Column::Ms)).add(excluded(Column::Ms)),
            )
            .to_owned(),
    )
    .exec_without_returning(tx)
    .await
    .map_err_to_response()?;
    Ok(())
}

async fn add_to_ayah_totals(
    tx: &DatabaseTransaction,
    user_id: i32,
    e: &ReadingEventItem,
    read_at: String,
) -> DbResult<()> {
    use reading_ayah_total::{ActiveModel, Column, Entity};
    Entity::insert(ActiveModel {
        user_id: Set(user_id),
        surah: Set(e.surah),
        ayah: Set(e.ayah),
        reads: Set(1),
        ms: Set(e.ms),
        last_read_at: Set(read_at),
    })
    .on_conflict(
        OnConflict::columns([Column::UserId, Column::Surah, Column::Ayah])
            .value(Column::Reads, Expr::col((Entity, Column::Reads)).add(1))
            .value(
                Column::Ms,
                Expr::col((Entity, Column::Ms)).add(excluded(Column::Ms)),
            )
            .value(
                Column::LastReadAt,
                Func::greatest([
                    Expr::col((Entity, Column::LastReadAt)).into(),
                    excluded(Column::LastReadAt).into(),
                ]),
            )
            .to_owned(),
    )
    .exec_without_returning(tx)
    .await
    .map_err_to_response()?;
    Ok(())
}

pub async fn ingest_events(
    db: &DatabaseConnection,
    quran: &QuranStore,
    store: &InMemoryStore,
    user_id: i32,
    payload: &V1EventsPayload,
) -> Result<u64, ErrorResponse> {
    let events = payload.events.as_deref().unwrap_or(&[]);
    for e in events {
        ensure_real_verse(quran, e.surah, e.ayah)?;
    }
    if !events.is_empty() {
        let now = Utc::now();
        let mut ledger = CeilingLedger::default();
        let mut refused = None;
        for _ in events {
            let charge = ledger.charge(store, user_id, now).await?;
            if !charge.accepted {
                refused = Some(charge.retry_after);
                break;
            }
        }
        ledger.settle(db, user_id, now).await;
        if let Some(retry_after) = refused {
            return Err(ceiling_error(retry_after));
        }
    }
    let tx = db.begin().await.map_err_to_response()?;
    let round = async {
        purge_expired(&tx, user_id).await?;
        for e in events {
            insert_event(&tx, user_id, e).await?;
        }
        Ok(events.len() as u64)
    }
    .await;
    match round {
        Ok(accepted) => {
            tx.commit().await.map_err_to_response()?;
            Ok(accepted)
        }
        Err(err) => {
            tx.rollback().await.map_err_to_response()?;
            Err(err)
        }
    }
}

fn days_read(user_id: i32) -> Select<reading_daily::Entity> {
    use reading_daily::{Column, Entity};
    Entity::find()
        .select_only()
        .column(Column::LocalDay)
        .column_as(Column::AyahsRead.sum(), "ayahs_read")
        .column_as(Column::Ms.sum(), "ms")
        .filter(Column::UserId.eq(user_id))
        .group_by(Column::LocalDay)
}

fn days_json(rows: Vec<(String, i64, i64)>) -> Vec<Value> {
    rows.into_iter()
        .map(|(local_day, ayahs_read, ms)| {
            json!({ "localDay": local_day, "ayahsRead": ayahs_read, "ms": ms })
        })
        .collect()
}

pub async fn summary_for_user(
    db: &DatabaseConnection,
    user_id: i32,
) -> Result<Value, ErrorResponse> {
    let totals = reading_daily::Entity::find()
        .select_only()
        .column_as(
            Expr::expr(reading_daily::Column::AyahsRead.sum()).if_null(0),
            "ayahs",
        )
        .column_as(Expr::expr(reading_daily::Column::Ms.sum()).if_null(0), "ms")
        .column_as(
            Expr::col(reading_daily::Column::LocalDay).count_distinct(),
            "days",
        )
        .filter(reading_daily::Column::UserId.eq(user_id))
        .into_tuple::<(i64, i64, i64)>()
        .one(db)
        .await
        .map_err_to_response()?
        .unwrap_or((0, 0, 0));
    let top_surahs = reading_daily::Entity::find()
        .select_only()
        .column(reading_daily::Column::Surah)
        .column_as(reading_daily::Column::AyahsRead.sum(), "reads")
        .column_as(reading_daily::Column::Ms.sum(), "ms")
        .filter(reading_daily::Column::UserId.eq(user_id))
        .group_by(reading_daily::Column::Surah)
        .order_by_desc(reading_daily::Column::AyahsRead.sum())
        .order_by_asc(reading_daily::Column::Surah)
        .limit(5)
        .into_tuple::<(i64, i64, i64)>()
        .all(db)
        .await
        .map_err_to_response()?;
    let top_ayahs = reading_ayah_total::Entity::find()
        .filter(reading_ayah_total::Column::UserId.eq(user_id))
        .order_by_desc(reading_ayah_total::Column::Reads)
        .order_by_asc(reading_ayah_total::Column::Surah)
        .order_by_asc(reading_ayah_total::Column::Ayah)
        .limit(5)
        .all(db)
        .await
        .map_err_to_response()?;
    let days = days_read(user_id)
        .order_by_desc(reading_daily::Column::LocalDay)
        .limit(30)
        .into_tuple::<(String, i64, i64)>()
        .all(db)
        .await
        .map_err_to_response()?;
    Ok(json!({
        "totals": { "ayahs": totals.0, "ms": totals.1, "days": totals.2 },
        "topSurahs": top_surahs.into_iter().map(|(surah, reads, ms)| json!({
            "surah": surah, "reads": reads, "ms": ms
        })).collect::<Vec<_>>(),
        "topAyahs": top_ayahs.into_iter().map(|r| json!({
            "surah": r.surah, "ayah": r.ayah, "reads": r.reads, "ms": r.ms
        })).collect::<Vec<_>>(),
        "days": days_json(days),
    }))
}

#[debug_handler]
#[instrument(skip(state, auth, payload), fields(user_id = auth.user.as_ref().map(|u| u.id)))]
pub async fn events(
    state: State<AppState>,
    auth: AuthSession,
    payload: ValidatedJson<V1EventsPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    if payload.expected_user_id != user.id {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("Reading analytics account changed"));
    }
    if user.is_minor {
        return Ok((StatusCode::OK, Json(json!({ "accepted": 0 }))));
    }
    let accepted = ingest_events(
        &state.sea_db,
        &state.quran,
        &state.gate_store,
        user.id,
        &payload,
    )
    .await?;
    Ok((StatusCode::OK, Json(json!({ "accepted": accepted }))))
}

const DAYS_QUERY_MAX_SPAN: i64 = 400;

pub async fn days_for_user(
    db: &DatabaseConnection,
    user_id: i32,
    from: &str,
    to: &str,
) -> Result<Value, ErrorResponse> {
    let rows = days_read(user_id)
        .filter(reading_daily::Column::LocalDay.gte(from))
        .filter(reading_daily::Column::LocalDay.lte(to))
        .order_by_asc(reading_daily::Column::LocalDay)
        .into_tuple::<(String, i64, i64)>()
        .all(db)
        .await
        .map_err_to_response()?;
    Ok(json!({ "days": days_json(rows) }))
}

fn ensure_day_span(from: &str, to: &str) -> Result<(), ErrorResponse> {
    let parse = |day: &str| chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok();
    let (Some(start), Some(end)) = (parse(from), parse(to)) else {
        return Err(ErrorResponse::new(ErrorCode::InvalidInput)
            .with_message("from and to must be valid YYYY-MM-DD days"));
    };
    let span = (end - start).num_days();
    if !(0..=DAYS_QUERY_MAX_SPAN).contains(&span) {
        return Err(ErrorResponse::new(ErrorCode::InvalidInput)
            .with_message("from must not be after to, and the range is at most 400 days"));
    }
    Ok(())
}

#[debug_handler]
#[instrument(skip(state, auth, query), fields(user_id = auth.user.as_ref().map(|u| u.id)))]
pub async fn days(
    state: State<AppState>,
    auth: AuthSession,
    query: crate::extractors::ValidatedQuery<super::validator::V1DaysQuery>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    ensure_day_span(&query.0.from, &query.0.to)?;
    let body = days_for_user(&state.sea_db, user.id, &query.0.from, &query.0.to).await?;
    Ok((StatusCode::OK, Json(body)))
}

#[debug_handler]
#[instrument(skip(state, auth), fields(user_id = auth.user.as_ref().map(|u| u.id)))]
pub async fn summary(
    state: State<AppState>,
    auth: AuthSession,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    let body = summary_for_user(&state.sea_db, user.id).await?;
    Ok((StatusCode::OK, Json(body)))
}
