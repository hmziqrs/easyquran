use chrono::Utc;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, Statement, TransactionTrait,
};

use super::retention::{hold_clause, TOMBSTONE_DAYS};
use crate::db::sea_models::sync_clamped_stamp;

const SCRUB_AFTER_HOURS: i64 = 24;

const SCRUBS: [(&str, &str); 3] = [
    (
        "reading_sessions",
        "UPDATE reading_sessions SET origin = 'link', origin_ref = NULL, scope = 'surah:1', \
     bound_end = NULL, surah = 1, ayah = 1, local_page = NULL, ratio = NULL, source_id = NULL, \
     device = 'phone', device_id = NULL, started_at = '1970-01-01T00:00:00.000Z', ended_at = NULL, \
     end_reason = NULL, scrubbed_at = ? \
     WHERE state = 'deleted' AND scrubbed_at IS NULL AND julianday(deleted_at) < julianday(?)",
    ),
    (
        "bookmarks",
        "UPDATE bookmarks SET source_id = NULL, scrubbed_at = ? \
     WHERE deleted_at IS NOT NULL AND scrubbed_at IS NULL AND julianday(deleted_at) < julianday(?)",
    ),
    (
        "bookmark_folders",
        "UPDATE bookmark_folders SET name = 'deleted', position = NULL, scrubbed_at = ? \
     WHERE deleted_at IS NOT NULL AND scrubbed_at IS NULL AND julianday(deleted_at) < julianday(?)",
    ),
];

pub async fn scrub_tombstones(db: &DatabaseConnection) -> Result<u64, DbErr> {
    scrub_older_than(db, Utc::now() - chrono::Duration::hours(SCRUB_AFTER_HOURS)).await
}

pub async fn scrub_older_than(
    db: &DatabaseConnection,
    cutoff: chrono::DateTime<Utc>,
) -> Result<u64, DbErr> {
    let at = Utc::now();
    let now = at.to_rfc3339();
    let cutoff = cutoff.to_rfc3339();
    let txn = db.begin().await?;
    let mut total = 0;
    for (table, scrub) in SCRUBS {
        let held = hold_clause(
            "user",
            &format!("s.subject_id = CAST({table}.user_id AS TEXT)"),
            at.timestamp(),
        );
        let res = txn
            .execute(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                format!("{scrub}{held}"),
                [now.clone().into(), cutoff.clone().into()],
            ))
            .await?;
        total += res.rows_affected();
    }
    let horizon = at.timestamp() - TOMBSTONE_DAYS * 86_400;
    // why: a stamp opens with 13 digits of milliseconds, so text order against them is time order.
    let horizon_stamp = format!("{:013}", horizon * 1_000);
    sync_clamped_stamp::Entity::delete_many()
        .filter(sync_clamped_stamp::Column::CreatedAt.lt(horizon))
        .filter(sync_clamped_stamp::Column::Raw.lt(horizon_stamp))
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(total)
}
