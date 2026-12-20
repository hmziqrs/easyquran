use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement, Value};
use tracing::warn;

pub const JOB_RUNS_RETENTION_SECS: i64 = 90 * 86_400;
pub const JOB_RUNS_RETENTION_CLASS: &str = "job_log_90d";

pub const OUTCOME_OK: &str = "ok";
pub const OUTCOME_ERROR: &str = "error";

pub fn epoch_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub async fn record(
    db: &DatabaseConnection,
    job: &str,
    started_at: i64,
    finished_at: i64,
    outcome: &str,
    detail: Option<&str>,
) {
    let result = db
        .execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "INSERT INTO job_runs \
             (job, started_at, finished_at, outcome, detail, expires_at, retention_class) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            vec![
                Value::from(job),
                Value::from(started_at),
                Value::from(finished_at),
                Value::from(outcome),
                Value::from(detail.map(str::to_string)),
                Value::from(finished_at + JOB_RUNS_RETENTION_SECS),
                Value::from(JOB_RUNS_RETENTION_CLASS),
            ],
        ))
        .await;
    if let Err(e) = result {
        warn!(job, error = %e, "failed to record job run (non-fatal)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration::{Migrator, MigratorTrait};
    use sea_orm::{ConnectOptions, Database};

    #[tokio::test]
    async fn record_writes_row_with_retention_fields() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        Migrator::up(&db, None).await.unwrap();

        record(&db, "job_under_test", 100, 105, OUTCOME_OK, Some("due=0")).await;
        let row = db
            .query_one(Statement::from_string(
                DatabaseBackend::Sqlite,
                "SELECT job, outcome, detail, expires_at, retention_class FROM job_runs"
                    .to_string(),
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.try_get_by_index::<String>(0).unwrap(), "job_under_test");
        assert_eq!(row.try_get_by_index::<String>(1).unwrap(), "ok");
        assert_eq!(row.try_get_by_index::<String>(2).unwrap(), "due=0");
        assert_eq!(
            row.try_get_by_index::<i64>(3).unwrap(),
            105 + JOB_RUNS_RETENTION_SECS
        );
        assert_eq!(row.try_get_by_index::<String>(4).unwrap(), "job_log_90d");
    }

    #[tokio::test]
    async fn record_never_panics_when_table_is_missing() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        record(&db, "orphan", 1, 2, OUTCOME_ERROR, None).await;
    }
}
