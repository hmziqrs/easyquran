use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

const STMTS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS sync_purged_ids (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        domain TEXT NOT NULL,
        row_id TEXT NOT NULL,
        PRIMARY KEY (user_id, domain, row_id)
    ) WITHOUT ROWID",
    "CREATE TABLE IF NOT EXISTS sync_clamped_stamps (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        domain TEXT NOT NULL,
        row_id TEXT NOT NULL,
        register TEXT NOT NULL,
        raw TEXT NOT NULL,
        assigned TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (user_id, domain, row_id, register, raw)
    ) WITHOUT ROWID",
    "CREATE INDEX IF NOT EXISTS idx_sync_clamped_stamps_created ON sync_clamped_stamps (created_at)",
    "CREATE TRIGGER IF NOT EXISTS sync_purged_reading_sessions AFTER DELETE ON reading_sessions
     WHEN OLD.deleted_at IS NOT NULL
     BEGIN
        INSERT OR IGNORE INTO sync_purged_ids (user_id, domain, row_id)
        SELECT id, 'sessions', OLD.id FROM users
        WHERE id = OLD.user_id AND email <> 'erased-' || id || '@erased.invalid';
     END",
    "CREATE TRIGGER IF NOT EXISTS sync_purged_bookmarks AFTER DELETE ON bookmarks
     WHEN OLD.deleted_at IS NOT NULL
     BEGIN
        INSERT OR IGNORE INTO sync_purged_ids (user_id, domain, row_id)
        SELECT id, 'bookmarks', OLD.id FROM users
        WHERE id = OLD.user_id AND email <> 'erased-' || id || '@erased.invalid';
     END",
    "CREATE TRIGGER IF NOT EXISTS sync_purged_bookmark_folders AFTER DELETE ON bookmark_folders
     WHEN OLD.deleted_at IS NOT NULL
     BEGIN
        INSERT OR IGNORE INTO sync_purged_ids (user_id, domain, row_id)
        SELECT id, 'folders', OLD.id FROM users
        WHERE id = OLD.user_id AND email <> 'erased-' || id || '@erased.invalid';
     END",
    "CREATE TRIGGER IF NOT EXISTS sync_records_erased_account AFTER UPDATE OF email ON users
     WHEN NEW.email = 'erased-' || NEW.id || '@erased.invalid'
     BEGIN
        DELETE FROM sync_purged_ids WHERE user_id = NEW.id;
        DELETE FROM sync_clamped_stamps WHERE user_id = NEW.id;
     END",
];

const DOWN: &[&str] = &[
    "DROP TRIGGER IF EXISTS sync_records_erased_account",
    "DROP TRIGGER IF EXISTS sync_purged_bookmark_folders",
    "DROP TRIGGER IF EXISTS sync_purged_bookmarks",
    "DROP TRIGGER IF EXISTS sync_purged_reading_sessions",
    "DROP TABLE IF EXISTS sync_clamped_stamps",
    "DROP TABLE IF EXISTS sync_purged_ids",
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
        let txn = manager.get_connection().begin().await?;
        for stmt in DOWN {
            txn.execute_unprepared(stmt).await?;
        }
        txn.commit().await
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

    async fn run(db: &DatabaseConnection, sql: &str) {
        db.execute_unprepared(sql).await.unwrap();
    }

    #[tokio::test]
    async fn a_purge_is_remembered_and_leaves_with_the_account() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        run(&db, "PRAGMA foreign_keys = ON").await;
        Migrator::up(&db, None).await.unwrap();
        Migration.up(&SchemaManager::new(&db)).await.unwrap();

        for id in [71, 72] {
            run(
                &db,
                &format!(
                    "INSERT INTO users (id, name, email, session_auth_secret) \
                     VALUES ({id}, 'n', 'u{id}@x.test', 's')"
                ),
            )
            .await;
            run(
                &db,
                &format!(
                    "INSERT INTO bookmark_folders (user_id, id, name, created_at, updated_at, deleted_at) \
                     VALUES ({id}, 'f-{id}', 'n', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', \
                             '2026-01-01T00:00:00Z')"
                ),
            )
            .await;
        }
        run(&db, "DELETE FROM bookmark_folders").await;
        assert_eq!(count(&db, "SELECT COUNT(*) FROM sync_purged_ids").await, 2);

        run(
            &db,
            "UPDATE users SET email = 'erased-71@erased.invalid' WHERE id = 71",
        )
        .await;
        assert_eq!(count(&db, "SELECT COUNT(*) FROM sync_purged_ids").await, 1);

        run(&db, "DELETE FROM users WHERE id = 72").await;
        assert_eq!(count(&db, "SELECT COUNT(*) FROM sync_purged_ids").await, 0);
    }
}
