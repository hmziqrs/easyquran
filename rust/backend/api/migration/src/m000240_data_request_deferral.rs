use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

async fn has_deferred_at<C: ConnectionTrait>(conn: &C) -> Result<bool, DbErr> {
    let row = conn
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT 1 FROM pragma_table_info('data_requests') WHERE name = 'deferred_at'"
                .to_string(),
        ))
        .await?;
    Ok(row.is_some())
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        if !has_deferred_at(&txn).await? {
            txn.execute_unprepared("ALTER TABLE data_requests ADD COLUMN deferred_at INTEGER")
                .await?;
        }
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        if has_deferred_at(&txn).await? {
            txn.execute_unprepared("ALTER TABLE data_requests DROP COLUMN deferred_at")
                .await?;
        }
        txn.commit().await
    }
}
