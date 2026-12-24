use std::path::{Path, PathBuf};

use chrono::Utc;
use migration::{Migrator, MigratorTrait};
use ruxlog::db::sea_models::legal_hold::{actions, HoldRule, HoldSubject, NewHold};
use ruxlog::services::data_request::{self, MediaPass};
use ruxlog::services::retention;
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseBackend, DatabaseConnection, Statement,
};

const RUNBOOK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../deploy/README.md");

fn carry_sql(current: &Path) -> String {
    std::fs::read_to_string(RUNBOOK)
        .expect("runbook")
        .split("<!-- restore-carry-sql -->")
        .nth(1)
        .and_then(|rest| rest.split("```sql").nth(1))
        .and_then(|rest| rest.split("```").next())
        .expect("carry script in the runbook")
        .replace("'current.db'", &format!("'{}'", current.display()))
}

async fn open(path: &Path) -> DatabaseConnection {
    let mut options = ConnectOptions::new(format!("sqlite://{}?mode=rwc", path.display()));
    options.max_connections(1);
    let db = Database::connect(options).await.expect("database");
    Migrator::up(&db, None).await.expect("migrations");
    db
}

async fn exec(db: &DatabaseConnection, sql: &str) {
    db.execute_unprepared(sql).await.expect("sql");
}

async fn count(db: &DatabaseConnection, sql: &str) -> i64 {
    db.query_one(Statement::from_string(
        DatabaseBackend::Sqlite,
        sql.to_string(),
    ))
    .await
    .expect("sql")
    .expect("row")
    .try_get_by_index(0)
    .expect("integer")
}

async fn add_user(db: &DatabaseConnection, id: i32) {
    exec(
        db,
        &format!(
            "INSERT INTO users (id, name, email, role, session_auth_secret, created_at, updated_at) \
             VALUES ({id}, 'person', 'p{id}@example.com', 'user', 's{id}', \
             '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO notifications (user_id, kind, title, body, created_at) \
             VALUES ({id}, 'k', 't', 'b', '2019-01-01 00:00:00')"
        ),
    )
    .await;
}

async fn erase(db: &DatabaseConnection, user_id: i32) {
    let now = Utc::now().timestamp();
    let id = data_request::open(db, None, data_request::ORIGIN_ADMIN, user_id, now)
        .await
        .expect("request opened");
    data_request::commit_erasure(db, None, id, &MediaPass::default(), now)
        .await
        .expect("erased");
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn the_documented_restore_keeps_erasures_holds_and_pending_requests() {
    let dir = Scratch(std::env::temp_dir().join(format!("restore-{}", uuid::Uuid::new_v4())));
    std::fs::create_dir_all(&dir.0).expect("scratch");
    let current_path = dir.0.join("current.db");
    let restored_path = dir.0.join("restored.db");
    let (gone, held, late) = (10, 11, 12);

    let current = open(&current_path).await;
    add_user(&current, gone).await;
    add_user(&current, held).await;
    exec(
        &current,
        &format!(
            "INSERT INTO media (id, bucket, object_key, mime_type, size, uploader_id, is_optimized, \
             created_at, updated_at) VALUES (1, 'b', 'media/1.png', 'image/png', 1, {gone}, 0, \
             '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;
    exec(
        &current,
        &format!("VACUUM INTO '{}'", restored_path.display()),
    )
    .await;

    add_user(&current, late).await;
    actions::place(
        &current,
        NewHold {
            rule: HoldRule::Enforcement12m,
            authority: "test".into(),
            reason: "test".into(),
            owner: "test".into(),
            case_ref: None,
            subjects: vec![HoldSubject {
                kind: "user".into(),
                id: held.to_string(),
                user_id: None,
            }],
        },
        Utc::now(),
    )
    .await
    .expect("hold placed");
    exec(&current, "DELETE FROM media WHERE id = 1").await;
    exec(
        &current,
        "INSERT INTO media_deletions (media_id, object_keys, deleted_at, expires_at, \
         retention_class) VALUES (1, '[]', 1, 253402300799, 'x')",
    )
    .await;
    erase(&current, gone).await;
    erase(&current, held).await;
    current.close().await.expect("closed");

    let restored = open(&restored_path).await;
    exec(&restored, &carry_sql(&current_path)).await;
    let now = Utc::now().timestamp();
    retention::replay_erasures(&restored, now)
        .await
        .expect("replay");

    let notes = |id: i32| format!("SELECT COUNT(*) FROM notifications WHERE user_id = {id}");
    assert_eq!(count(&restored, &notes(gone)).await, 0);
    assert_eq!(
        count(
            &restored,
            &format!("SELECT COUNT(*) FROM users WHERE id = {gone} AND name = 'Erased user'")
        )
        .await,
        1
    );
    assert_eq!(count(&restored, &notes(held)).await, 1);
    assert!(data_request::erasure_pending(&restored, held)
        .await
        .unwrap());
    assert_eq!(
        count(&restored, "SELECT COUNT(*) FROM legal_holds").await,
        1
    );
    assert_eq!(count(&restored, "SELECT COUNT(*) FROM media").await, 0);
    exec(
        &restored,
        "INSERT INTO users (name, email, role, session_auth_secret) \
         VALUES ('next', 'next@example.com', 'user', 's')",
    )
    .await;
    assert!(count(&restored, "SELECT MAX(id) FROM users").await > i64::from(late));
}
