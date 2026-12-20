use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const STMTS: &[&str] = &[
    "DROP TABLE IF EXISTS bookmarks",
    "DROP TABLE IF EXISTS bookmark_folders",
    "CREATE TABLE bookmark_folders (
        user_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        name TEXT NOT NULL,
        is_default INTEGER NOT NULL DEFAULT 0,
        position INTEGER,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        deleted_at TEXT,
        PRIMARY KEY (user_id, id),
        FOREIGN KEY (user_id) REFERENCES users (id)
            ON UPDATE CASCADE ON DELETE CASCADE
    )",
    "CREATE TABLE bookmarks (
        user_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        folder_id TEXT NOT NULL,
        source_id TEXT,
        surah INTEGER NOT NULL,
        ayah INTEGER NOT NULL,
        end_surah INTEGER NOT NULL,
        end_ayah INTEGER NOT NULL,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        deleted_at TEXT,
        PRIMARY KEY (user_id, id),
        FOREIGN KEY (user_id) REFERENCES users (id)
            ON UPDATE CASCADE ON DELETE CASCADE,
        FOREIGN KEY (user_id, folder_id) REFERENCES bookmark_folders (user_id, id)
            ON UPDATE CASCADE ON DELETE CASCADE
    )",
    "CREATE UNIQUE INDEX idx_bookmarks_live_key \
     ON bookmarks (user_id, folder_id, surah, ayah, end_surah, end_ayah) \
     WHERE deleted_at IS NULL",
    "CREATE INDEX idx_bookmarks_user_updated ON bookmarks (user_id, updated_at)",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        for stmt in STMTS {
            conn.execute_unprepared(stmt).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        for stmt in [
            "DROP TABLE IF EXISTS bookmarks",
            "DROP TABLE IF EXISTS bookmark_folders",
        ] {
            conn.execute_unprepared(stmt).await?;
        }
        Ok(())
    }
}
