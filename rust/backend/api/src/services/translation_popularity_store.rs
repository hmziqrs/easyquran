use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use sea_orm::{
    ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, Statement, TransactionError,
    TransactionTrait, Value,
};
use tracing::warn;

const HALF_LIFE_SECS: f64 = 7.0 * 24.0 * 60.0 * 60.0;

const HEALTH_TOP_N: usize = 10;

fn epoch_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn decay_score(score: f64, elapsed_secs: f64) -> f64 {
    let elapsed = elapsed_secs.max(0.0);
    score * 0.5f64.powf(elapsed / HALF_LIFE_SECS)
}

pub async fn load_ranked(db: &DatabaseConnection) -> Vec<(String, f64)> {
    let now = epoch_now();
    match db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "SELECT id, score, updated_at FROM translation_popularity",
            Vec::<Value>::new(),
        ))
        .await
    {
        Ok(rows) => {
            let mut ranked: Vec<(String, f64)> = rows
                .into_iter()
                .filter_map(|row| {
                    let id: String = row.try_get_by_index(0).ok()?;
                    let score: f64 = row.try_get_by_index(1).unwrap_or(0.0);
                    let updated_at: i64 = row.try_get_by_index(2).unwrap_or(now);
                    let elapsed = (now - updated_at).max(0) as f64;
                    Some((id, decay_score(score, elapsed)))
                })
                .collect();
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            ranked
        }
        Err(e) => {
            warn!(
                error = %e,
                "failed to load translation_popularity (starting with no prewarm candidates)"
            );
            Vec::new()
        }
    }
}

pub async fn flush(
    db: &DatabaseConnection,
    snapshot: &[(String, u64)],
    catalogue_ids: &HashSet<String>,
    now: i64,
) -> Result<Vec<(String, f64)>, DbErr> {
    let snapshot_owned: Vec<(String, u64)> = snapshot.to_vec();
    let catalogue_owned: HashSet<String> = catalogue_ids.clone();
    db.transaction::<_, Vec<(String, f64)>, DbErr>(|txn| {
        Box::pin(async move {
            let rows = txn
                .query_all(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    "SELECT id, score, hits_total, updated_at FROM translation_popularity",
                    Vec::<Value>::new(),
                ))
                .await?;
            let mut stored: HashMap<String, (f64, i64, i64)> = HashMap::new();
            let mut stale: Vec<String> = Vec::new();
            for row in rows {
                let id: String = row.try_get_by_index(0).unwrap_or_default();
                if id.is_empty() {
                    continue;
                }
                let score: f64 = row.try_get_by_index(1).unwrap_or(0.0);
                let hits_total: i64 = row.try_get_by_index(2).unwrap_or(0);
                let updated_at: i64 = row.try_get_by_index(3).unwrap_or(now);
                if !catalogue_owned.contains(&id) {
                    stale.push(id);
                } else {
                    stored.insert(id, (score, hits_total, updated_at));
                }
            }
            for id in &stale {
                txn.execute(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    "DELETE FROM translation_popularity WHERE id = ?",
                    vec![Value::from(id.clone())],
                ))
                .await?;
            }
            for (id, committed_hits) in snapshot_owned.iter().filter(|(_, h)| *h > 0) {
                if !catalogue_owned.contains(id) {
                    continue;
                }
                let (prev_score, prev_hits_total, prev_updated_at) =
                    stored.get(id).copied().unwrap_or((0.0, 0, now));
                let elapsed = (now - prev_updated_at).max(0) as f64;
                let score_now = decay_score(prev_score, elapsed) + *committed_hits as f64;
                let hits_inc = *committed_hits as i64;
                txn.execute(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    "INSERT INTO translation_popularity \
                     (id, score, hits_total, last_hit_at, updated_at) \
                     VALUES (?, ?, ?, ?, ?) \
                     ON CONFLICT(id) DO UPDATE SET \
                     score=excluded.score, \
                     hits_total=translation_popularity.hits_total + excluded.hits_total, \
                     last_hit_at=excluded.last_hit_at, \
                     updated_at=excluded.updated_at",
                    vec![
                        Value::from(id.clone()),
                        Value::from(score_now),
                        Value::from(hits_inc),
                        Value::from(now),
                        Value::from(now),
                    ],
                ))
                .await?;
                stored.insert(id.clone(), (score_now, prev_hits_total + hits_inc, now));
            }
            let mut ranked: Vec<(String, f64)> = stored
                .iter()
                .map(|(id, (score, _, updated_at))| {
                    let elapsed = (now - *updated_at).max(0) as f64;
                    (id.clone(), decay_score(*score, elapsed))
                })
                .collect();
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            ranked.truncate(HEALTH_TOP_N);
            Ok(ranked)
        })
    })
    .await
    .map_err(|e| match e {
        TransactionError::Connection(e) => e,
        TransactionError::Transaction(e) => e,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quran::{load_catalogue, TranslationPool};
    use sea_orm::{ConnectOptions, Database};
    use std::path::PathBuf;
    use std::time::Duration;

    const CREATE_TABLE: &str = "CREATE TABLE IF NOT EXISTS translation_popularity (
        id TEXT PRIMARY KEY,
        score REAL NOT NULL DEFAULT 0,
        hits_total INTEGER NOT NULL DEFAULT 0,
        last_hit_at INTEGER,
        updated_at INTEGER NOT NULL
    )";

    async fn mem_db() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        db.execute_unprepared(CREATE_TABLE).await.unwrap();
        db
    }

    async fn insert_row(db: &DatabaseConnection, id: &str, score: f64, updated_at: i64) {
        db.execute_unprepared(&format!(
            "INSERT INTO translation_popularity (id, score, hits_total, last_hit_at, updated_at) \
             VALUES ('{id}', {score}, 0, NULL, {updated_at})"
        ))
        .await
        .unwrap();
    }

    async fn read_row(db: &DatabaseConnection, id: &str) -> (f64, i64, Option<i64>, i64) {
        let row = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                format!(
                    "SELECT score, hits_total, last_hit_at, updated_at \
                     FROM translation_popularity WHERE id = '{id}'"
                ),
                Vec::<Value>::new(),
            ))
            .await
            .unwrap()
            .unwrap();
        (
            row.try_get_by_index(0).unwrap(),
            row.try_get_by_index(1).unwrap(),
            row.try_get_by_index(2).unwrap(),
            row.try_get_by_index(3).unwrap(),
        )
    }

    fn cat(id: &str) -> HashSet<String> {
        let mut s = HashSet::new();
        s.insert(id.to_string());
        s
    }

    #[test]
    fn decay_halves_across_one_half_life() {
        let half = HALF_LIFE_SECS;
        let decayed = decay_score(1.0, half);
        assert!(
            (decayed - 0.5).abs() < 1e-9,
            "one half-life halves the score: got {decayed}"
        );
        let decayed = decay_score(1.0, half * 2.0);
        assert!(
            (decayed - 0.25).abs() < 1e-9,
            "two half-lives quarter: {decayed}"
        );
    }

    #[test]
    fn decay_clamps_negative_elapsed_to_zero() {
        let decayed = decay_score(1.0, -1000.0);
        assert!(
            (decayed - 1.0).abs() < 1e-9,
            "negative elapsed is a no-op: {decayed}"
        );
    }

    #[test]
    fn thirty_day_old_score_plus_one_hit_is_not_fresh_undiminished() {
        let thirty_days = 30.0 * 24.0 * 60.0 * 60.0;
        let score_now = decay_score(10.0, thirty_days) + 1.0;
        assert!(
            score_now < 2.0,
            "old score must decay before the new hit: got {score_now}"
        );
        assert!(
            score_now > 1.0,
            "the new hit is preserved on top of the decayed remnant: got {score_now}"
        );
    }

    #[test]
    fn ranking_prefers_recent_lower_score_over_old_high_score() {
        let now = epoch_now();
        let thirty_days = 30.0 * 24.0 * 60.0 * 60.0;
        let a = ("old.high".to_string(), decay_score(100.0, thirty_days));
        let b = ("recent.low".to_string(), decay_score(10.0, 0.0));
        let mut ranked = [a, b];
        ranked.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        assert_eq!(ranked[0].0, "recent.low", "recent lower outranks old high");
        let _ = now;
    }

    #[tokio::test]
    async fn flush_writes_decayed_score_and_increments_hits_total() {
        let db = mem_db().await;
        let now = epoch_now();
        let one_week_ago = now - (HALF_LIFE_SECS as i64);
        insert_row(&db, "en.sahih", 4.0, one_week_ago).await;
        let snapshot = vec![("en.sahih".to_string(), 2u64)];
        let ranked = flush(&db, &snapshot, &cat("en.sahih"), now).await.unwrap();
        let (score, hits_total, last_hit_at, updated_at) = read_row(&db, "en.sahih").await;
        assert!(
            (score - 4.0).abs() < 1e-9,
            "score_now = decayed + hits: {score}"
        );
        assert_eq!(hits_total, 2, "hits_total increments by committed_hits");
        assert_eq!(last_hit_at, Some(now));
        assert_eq!(updated_at, now);
        assert_eq!(ranked[0].0, "en.sahih");
        assert!((ranked[0].1 - 4.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn flush_skips_zero_hit_ids() {
        let db = mem_db().await;
        let now = epoch_now();
        insert_row(&db, "en.sahih", 5.0, now).await;
        let snapshot = vec![("en.sahih".to_string(), 0u64)];
        flush(&db, &snapshot, &cat("en.sahih"), now).await.unwrap();
        let (score, _, _, updated_at) = read_row(&db, "en.sahih").await;
        assert!((score - 5.0).abs() < 1e-9, "untouched row not rewritten");
        assert_eq!(updated_at, now, "updated_at unchanged");
    }

    #[tokio::test]
    async fn flush_drops_non_catalogue_rows() {
        let db = mem_db().await;
        let now = epoch_now();
        insert_row(&db, "en.sahih", 5.0, now).await;
        insert_row(&db, "removed.id", 9.0, now).await;
        let snapshot = vec![("en.sahih".to_string(), 1u64)];
        flush(&db, &snapshot, &cat("en.sahih"), now).await.unwrap();
        let count: i64 = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                "SELECT COUNT(*) FROM translation_popularity WHERE id = 'removed.id'",
                Vec::<Value>::new(),
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get_by_index(0)
            .unwrap();
        assert_eq!(count, 0, "non-catalogue row dropped by flush");
        let (score, _, _, _) = read_row(&db, "en.sahih").await;
        assert!((score - 6.0).abs() < 1e-9, "catalogue row updated");
    }

    async fn demand_pool() -> TranslationPool {
        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../db/quran");
        let translations_dir = format!("{base}/translations");
        let cat = load_catalogue(&format!("{translations_dir}/index.min.json"))
            .await
            .expect("catalogue loads");
        TranslationPool::new(
            &cat,
            PathBuf::from(&translations_dir),
            8,
            48 * 1024 * 1024,
            Duration::from_secs(1800),
            true,
            0,
        )
    }

    fn demand_for(snap: &[(String, u64)], id: &str) -> u64 {
        snap.iter()
            .find(|(s, _)| s == id)
            .map(|(_, c)| *c)
            .unwrap_or(0)
    }

    fn demand_total(snap: &[(String, u64)]) -> u64 {
        snap.iter().map(|(_, c)| *c).sum()
    }

    #[tokio::test]
    async fn failed_flush_leaves_demand_intact_and_next_tick_commits() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        let now = epoch_now();

        let pool = demand_pool().await;
        let id_str = pool
            .catalogue()
            .keys()
            .next()
            .expect("catalogue is non-empty")
            .clone();
        let id = pool.parse_id(&id_str).expect("catalogue id parses");
        let catalogue: HashSet<String> = pool.catalogue_ids().clone();

        let _ = pool.get_or_build(&id).await.unwrap();
        let _ = pool.get_or_build(&id).await.unwrap();

        let before = pool.demand_snapshot();
        let accrued = demand_for(&before, &id_str);
        assert_eq!(accrued, 2, "two successful lookups accrue two demand hits");
        let total_before = demand_total(&before);

        let res = flush(&db, &before, &catalogue, now).await;
        assert!(res.is_err(), "missing table must surface as an error");

        let after = pool.demand_snapshot();
        assert_eq!(
            demand_total(&after),
            total_before,
            "a failed flush must not mutate any demand counter (subtract runs only on Ok)"
        );
        assert_eq!(
            demand_for(&after, &id_str),
            accrued,
            "the accrued count for the hit id is intact for the next tick to retry"
        );

        db.execute_unprepared(CREATE_TABLE).await.unwrap();
        let snapshot = pool.demand_snapshot();
        let ranked = flush(&db, &snapshot, &catalogue, now)
            .await
            .expect("flush succeeds once the table exists");

        let (score, hits_total, _, _) = read_row(&db, &id_str).await;
        assert_eq!(
            hits_total, accrued as i64,
            "accrued hits committed to the row"
        );
        assert!(
            (score - accrued as f64).abs() < 1e-9,
            "score_now reflects the committed hits: {score}"
        );
        assert!(
            ranked.iter().any(|(s, _)| s == &id_str),
            "the committed id appears in the ranked health snapshot"
        );

        pool.demand_subtract(&snapshot);
        let drained = pool.demand_snapshot();
        assert_eq!(
            demand_for(&drained, &id_str),
            0,
            "demand_subtract after Ok drains the committed count"
        );
    }
}
