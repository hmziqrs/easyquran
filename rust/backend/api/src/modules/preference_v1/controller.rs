use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use axum_macros::debug_handler;
use chrono::Utc;
use eq_sync_core::{canonical_json, format_stamp, merge_settings, parse_stamp};
use sea_orm::sea_query::OnConflict;
use sea_orm::{
    ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use serde_json::{json, Value};
use tracing::instrument;

use crate::{
    db::sea_models::{
        sync_counter::{self, SyncRow},
        user_preference,
    },
    error::{DbResult, DbResultExt, ErrorCode, ErrorResponse},
    extractors::ValidatedJson,
    services::{
        auth::AuthSession,
        write_ceiling::{ceiling_error, CeilingLedger},
    },
    AppState,
};

use super::validator::{valid_key, V1PreferenceSyncPayload, VALUE_MAX_BYTES};

const DOMAIN: &str = "preferences";
const CLOCK_SKEW_ALLOWANCE_MS: i64 = 60_000;
const PULL_PAGE: u64 = 200;
pub const MIN_PROTOCOL: u32 = 1;

fn bounded_stamp(stamp: &str, server_ms: i64) -> Option<String> {
    let parsed = parse_stamp(stamp)?;
    let ceiling = server_ms + CLOCK_SKEW_ALLOWANCE_MS;
    if parsed.ms as i64 > ceiling {
        return Some(format_stamp(ceiling as u64, parsed.counter, &parsed.device));
    }
    Some(stamp.to_string())
}

fn rejected(key: &str, reason: &str) -> Value {
    json!({ "id": key, "status": "rejected", "reason": reason })
}

struct Accepted {
    key: String,
    stamp: String,
    raw_stamp: String,
    value: Value,
}

fn precheck(raw: &Value, server_ms: i64) -> Result<Accepted, Value> {
    let key = raw.get("key").and_then(Value::as_str).unwrap_or_default();
    let shown: String = key.chars().take(64).collect();
    if !valid_key(key) {
        return Err(rejected(&shown, "unknown preference key"));
    }
    let sent = raw.get("stamp").and_then(Value::as_str).unwrap_or_default();
    let Some(stamp) = bounded_stamp(sent, server_ms) else {
        return Err(rejected(&shown, "stamp fails the format"));
    };
    let value = raw.get("value").cloned().unwrap_or(Value::Null);
    if canonical_json(&value).len() > VALUE_MAX_BYTES {
        return Err(rejected(&shown, "value too large"));
    }
    Ok(Accepted {
        key: key.to_string(),
        raw_stamp: sent.to_string(),
        stamp,
        value,
    })
}

async fn load(tx: &DatabaseTransaction, user_id: i32, key: &str) -> DbResult<Option<Value>> {
    let row = user_preference::Entity::find()
        .filter(user_preference::Column::UserId.eq(user_id))
        .filter(user_preference::Column::Key.eq(key))
        .one(tx)
        .await
        .map_err_to_response()?;
    let Some(row) = row else {
        return Ok(None);
    };
    let value: Value = serde_json::from_str(&row.value).unwrap_or(Value::Null);
    Ok(Some(json!({ "stamp": row.stamp, "value": value })))
}

async fn apply(tx: &DatabaseTransaction, user_id: i32, row: &Accepted) -> DbResult<Value> {
    let Accepted {
        key,
        stamp,
        raw_stamp,
        value,
    } = row;
    let mut incoming = json!({ key: { "stamp": stamp, "value": value } });
    let clamped = sync_counter::pin_clamped_stamps(
        tx,
        user_id,
        DOMAIN,
        key,
        &mut incoming,
        &[(key.as_str(), Some(raw_stamp.as_str()))],
    )
    .await?;
    let current = load(tx, user_id, key).await?;
    let current_row = current.map(|register| json!({ key: register }));
    let merged = match &current_row {
        Some(row) => merge_settings(row, &incoming),
        None => incoming,
    };
    let register = &merged[key];
    let held = register["stamp"].as_str().unwrap_or_default().to_string();
    let unchanged = current_row
        .as_ref()
        .is_some_and(|row| canonical_json(row) == canonical_json(&merged));
    if unchanged {
        let mut verdict = json!({ "id": key, "status": "superseded", "stamps": { "row": held } });
        let clamped: Vec<(&str, &str)> = clamped
            .iter()
            .map(|(_, assigned)| ("row", assigned.as_str()))
            .collect();
        let row = SyncRow {
            user_id,
            domain: DOMAIN,
            table: "user_preferences",
            key_column: "key",
            key,
        };
        sync_counter::report_clamped(tx, row, &clamped, &mut verdict).await?;
        return Ok(verdict);
    }
    let rev = sync_counter::next_rev(tx, user_id, DOMAIN).await?;
    user_preference::Entity::insert(user_preference::ActiveModel {
        user_id: Set(user_id),
        key: Set(key.to_string()),
        value: Set(register["value"].to_string()),
        stamp: Set(held.clone()),
        rev: Set(rev),
        updated_at: Set(Utc::now().to_rfc3339()),
    })
    .on_conflict(
        OnConflict::columns([
            user_preference::Column::UserId,
            user_preference::Column::Key,
        ])
        .update_columns([
            user_preference::Column::Value,
            user_preference::Column::Stamp,
            user_preference::Column::Rev,
            user_preference::Column::UpdatedAt,
        ])
        .to_owned(),
    )
    .exec_without_returning(tx)
    .await
    .map_err_to_response()?;
    Ok(json!({ "id": key, "status": "applied", "stamps": { "row": held }, "rev": rev }))
}

async fn pull(tx: &DatabaseTransaction, user_id: i32, since: i64) -> DbResult<(Vec<Value>, bool)> {
    let rows = user_preference::Entity::find()
        .filter(user_preference::Column::UserId.eq(user_id))
        .filter(user_preference::Column::Rev.gt(since))
        .order_by_asc(user_preference::Column::Rev)
        .limit(PULL_PAGE + 1)
        .all(tx)
        .await
        .map_err_to_response()?;
    let more = rows.len() as u64 > PULL_PAGE;
    let out = rows
        .into_iter()
        .take(PULL_PAGE as usize)
        .map(|row| {
            let value: Value = serde_json::from_str(&row.value).unwrap_or(Value::Null);
            json!({ "key": row.key, "value": value, "stamp": row.stamp, "rev": row.rev })
        })
        .collect();
    Ok((out, more))
}

#[debug_handler]
#[instrument(skip(state, auth, payload), fields(user_id = auth.user.as_ref().map(|u| u.id)))]
pub async fn sync(
    state: State<AppState>,
    auth: AuthSession,
    payload: ValidatedJson<V1PreferenceSyncPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let user = auth.user_required()?;
    if payload.expected_user_id != user.id {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("Preference sync account changed")
            .with_context(json!({ "reason": "account_changed" })));
    }
    if payload.client.as_ref().map_or(MIN_PROTOCOL, |c| c.protocol) < MIN_PROTOCOL {
        return Ok((
            StatusCode::UPGRADE_REQUIRED,
            Json(json!({ "error": "protocol_too_old", "minProtocol": MIN_PROTOCOL })),
        ));
    }
    let mutations = payload.mutations.as_deref().unwrap_or(&[]);
    let since = payload.since.unwrap_or(0);
    let now = Utc::now();
    let server_ms = now.timestamp_millis();

    let mut ledger = CeilingLedger::default();
    let mut verdicts: Vec<Result<Accepted, Value>> = Vec::new();
    let mut refused_after = None;
    for raw in mutations {
        match precheck(raw, server_ms) {
            Err(verdict) => verdicts.push(Err(verdict)),
            Ok(row) => {
                let charge = ledger.charge(&state.gate_store, user.id, now).await?;
                if charge.accepted {
                    verdicts.push(Ok(row));
                } else {
                    refused_after = Some(charge.retry_after);
                    verdicts.push(Err(json!({ "id": row.key, "status": "capped" })));
                }
            }
        }
    }
    let every_row_refused = !verdicts.is_empty()
        && verdicts.iter().all(|v| match v {
            Err(verdict) => verdict["status"] == "capped",
            Ok(_) => false,
        });
    if let (true, Some(retry_after)) = (every_row_refused, refused_after) {
        ledger.settle(&state.sea_db, user.id, now).await;
        return Err(ceiling_error(retry_after));
    }

    let tx = state.sea_db.begin().await.map_err_to_response()?;
    let round = async {
        sync_counter::ensure_account_open(&tx, user.id).await?;
        let mut results = Vec::with_capacity(verdicts.len());
        for verdict in &verdicts {
            results.push(match verdict {
                Ok(row) => apply(&tx, user.id, row).await?,
                Err(refused) => refused.clone(),
            });
        }
        let (rows, more) = pull(&tx, user.id, since).await?;
        let latest = sync_counter::current_rev(&tx, user.id, DOMAIN).await?;
        let epoch = sync_counter::sync_epoch(&tx).await?;
        DbResult::Ok((results, rows, more, latest, epoch))
    }
    .await;
    let (results, rows, more, latest, epoch) = match round {
        Ok(round) => round,
        Err(err) => {
            tx.rollback().await.map_err_to_response()?;
            return Err(err);
        }
    };
    tx.commit().await.map_err_to_response()?;
    ledger.settle(&state.sea_db, user.id, now).await;

    let rev = rows
        .last()
        .and_then(|row| row["rev"].as_i64())
        .unwrap_or(since);
    Ok((
        StatusCode::OK,
        Json(json!({
            "serverTime": server_ms,
            "syncEpoch": epoch,
            "results": results,
            "preferences": rows,
            "rev": rev,
            "latestRev": latest,
            "more": more,
        })),
    ))
}
