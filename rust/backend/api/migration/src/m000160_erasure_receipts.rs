use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

const STMTS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS erasure_receipts (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        subject_kind TEXT NOT NULL,
        subject_id TEXT NOT NULL,
        scope TEXT NOT NULL,
        retained TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        retention_class TEXT NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS idx_erasure_receipts_subject ON erasure_receipts (subject_kind, subject_id)",
    "CREATE INDEX IF NOT EXISTS idx_erasure_receipts_expires_at ON erasure_receipts (expires_at)",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        for stmt in STMTS {
            txn.execute_unprepared(stmt).await?;
        }
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE IF EXISTS erasure_receipts")
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Migrator;
    use sea_orm_migration::sea_orm::{Database, DatabaseConnection, DbBackend, Statement};
    use sea_orm_migration::MigratorTrait;

    async fn count(db: &DatabaseConnection, sql: &str) -> i64 {
        let row = db
            .query_one(Statement::from_string(DbBackend::Sqlite, sql.to_string()))
            .await
            .unwrap()
            .unwrap();
        row.try_get_by_index(0).unwrap()
    }

    #[tokio::test]
    async fn up_twice_is_safe_and_receipts_have_no_fk_and_expiry_not_null() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&db, None).await.unwrap();
        let mgr = SchemaManager::new(&db);
        Migration.up(&mgr).await.unwrap();

        let fks = count(
            &db,
            "SELECT COUNT(*) FROM pragma_foreign_key_list('erasure_receipts')",
        )
        .await;
        assert_eq!(fks, 0, "erasure_receipts must not reference any table");
        let not_null = count(
            &db,
            "SELECT COUNT(*) FROM pragma_table_info('erasure_receipts') WHERE name IN ('expires_at', 'retention_class', 'subject_id', 'retained', 'created_at') AND \"notnull\" = 1",
        )
        .await;
        assert_eq!(not_null, 5);
    }
}
