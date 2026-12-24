mod reading_common;

use axum::extract::FromRef;
use axum::http::StatusCode;
use axum::Router;
use chrono::Utc;
use reading_common::{harness, seed_user, send, Harness};
use rux_auth::AuthBackend as _;
use ruxlog::db::sea_models::legal_hold::{actions, HoldRule, HoldSubject, NewHold};
use ruxlog::modules::{media_v1, post_comment_v1, user_v1};
use ruxlog::services::auth::AuthBackend;
use ruxlog::services::{data_request, retention};
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement};
use serde_json::json;

async fn exec(db: &DatabaseConnection, sql: &str) {
    db.execute(Statement::from_string(
        DatabaseBackend::Sqlite,
        sql.to_string(),
    ))
    .await
    .expect("sql");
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

async fn hold(db: &DatabaseConnection, kind: &str, id: i32) -> i64 {
    actions::place(
        db,
        NewHold {
            rule: HoldRule::Enforcement12m,
            authority: "test".into(),
            reason: "test".into(),
            owner: "test".into(),
            case_ref: None,
            subjects: vec![HoldSubject {
                kind: kind.into(),
                id: id.to_string(),
                user_id: None,
            }],
        },
        Utc::now(),
    )
    .await
    .expect("hold placed")
    .id
}

async fn lapse(db: &DatabaseConnection, hold_id: i64) {
    exec(
        db,
        &format!("UPDATE legal_holds SET expires_at = 1 WHERE id = {hold_id}"),
    )
    .await;
}

async fn notify(db: &DatabaseConnection, user: i32) {
    exec(
        db,
        &format!(
            "INSERT INTO notifications (user_id, kind, title, body, created_at) \
             VALUES ({user}, 'k', 't', 'b', '2019-01-01 00:00:00')"
        ),
    )
    .await;
}

async fn notifications(db: &DatabaseConnection, user: i32) -> i64 {
    count(
        db,
        &format!("SELECT COUNT(*) FROM notifications WHERE user_id = {user}"),
    )
    .await
}

async fn scrubbed(db: &DatabaseConnection, user: i32) -> bool {
    count(
        db,
        &format!(
            "SELECT COUNT(*) FROM users WHERE id = {user} AND name = 'Erased user' \
             AND password IS NULL"
        ),
    )
    .await
        == 1
}

#[tokio::test]
async fn held_erasure_stays_pending_blocks_sign_in_and_completes_when_the_hold_ends() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let lapsing = hold(db, "user", h.uid_a).await;
    let released = hold(db, "user", h.uid_b).await;
    for user in [h.uid_a, h.uid_b] {
        notify(db, user).await;
        let out = data_request::erase_self(&h.state, user, now)
            .await
            .expect("processed");
        assert!(!out.user_row_erased);
    }

    let backend = AuthBackend::from_ref(&h.state);
    assert!(backend.get_user(&h.uid_a).await.unwrap().is_none());
    assert!(backend.check_ban(&h.uid_a).await.unwrap().is_banned());
    let held = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(held.completed, 0);
    assert_eq!(notifications(db, h.uid_a).await, 1);
    let late = now + data_request::RESPONSE_SECS + 10;
    assert_eq!(data_request::overdue(db, late).await.unwrap().count, 0);

    lapse(db, lapsing).await;
    exec(
        db,
        &format!("UPDATE legal_holds SET released_at = {now} WHERE id = {released}"),
    )
    .await;

    let done = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!((done.completed, done.failed), (2, 0));
    for user in [h.uid_a, h.uid_b] {
        assert_eq!(notifications(db, user).await, 0);
        assert!(scrubbed(db, user).await);
    }
    let again = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(again, data_request::Completion::default());
}

#[tokio::test]
async fn boot_replay_keeps_data_written_after_a_partial_receipt() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let id = hold(db, "user", h.uid_a).await;
    retention::erase_subject(db, None, h.uid_a, now)
        .await
        .unwrap();
    lapse(db, id).await;
    notify(db, h.uid_a).await;

    assert_eq!(retention::replay_erasures(db, now).await.unwrap(), 0);

    assert_eq!(notifications(db, h.uid_a).await, 1);
    assert!(!scrubbed(db, h.uid_a).await);
}

#[tokio::test]
async fn restore_replay_scrubs_the_erased_account_and_spares_a_reused_id() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    retention::erase_subject(db, None, h.uid_a, now)
        .await
        .unwrap();
    retention::erase_subject(db, None, h.uid_b, now - 86_400)
        .await
        .unwrap();
    notify(db, h.uid_a).await;
    notify(db, h.uid_b).await;

    assert_eq!(retention::replay_erasures(db, now).await.unwrap(), 1);

    assert_eq!(notifications(db, h.uid_a).await, 0);
    assert!(scrubbed(db, h.uid_a).await);
    assert_eq!(notifications(db, h.uid_b).await, 1);
    assert!(!scrubbed(db, h.uid_b).await);
    assert_eq!(retention::replay_erasures(db, now).await.unwrap(), 0);
}

#[tokio::test]
async fn holds_keep_every_evidence_kind_captured_for_their_subject() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let old = now - 400 * 86_400;
    for (comment, author) in [(7, h.uid_a), (8, h.uid_b), (9, h.uid_b)] {
        let rows = [
            (
                "comment",
                format!(r#"{{"id":{comment},"user_id":{author}}}"#),
            ),
            ("comment_flags", "[]".to_string()),
            ("user", format!(r#"{{"id":{author}}}"#)),
            ("sessions", "[]".to_string()),
            ("views", "[]".to_string()),
            ("media", r#"{"avatar":null}"#.to_string()),
            ("audit", "[]".to_string()),
        ];
        for (kind, snapshot) in rows {
            exec(
                db,
                &format!(
                    "INSERT INTO case_evidence (case_ref, kind, subject_id, snapshot, captured_at, \
                     expires_at, retention_class) VALUES \
                     ('comment-{comment}', '{kind}', '{comment}', '{snapshot}', {old}, {now}, 'x')"
                ),
            )
            .await;
        }
    }
    hold(db, "user", h.uid_a).await;
    hold(db, "comment", 8).await;

    retention::run_once(db, true, now).await;

    for (comment, kept) in [(7, 7), (8, 7), (9, 0)] {
        let sql = format!("SELECT COUNT(*) FROM case_evidence WHERE subject_id = '{comment}'");
        assert_eq!(count(db, &sql).await, kept, "comment {comment}");
    }
}

async fn as_admin(h: &Harness) {
    exec(
        &h.state.sea_db,
        &format!("UPDATE users SET role = 'admin' WHERE id = {}", h.uid_a),
    )
    .await;
}

fn guarded_routes() -> Router<ruxlog::AppState> {
    Router::new()
        .nest("/user", user_v1::routes())
        .nest("/media", media_v1::routes())
        .nest("/comment", post_comment_v1::routes())
}

#[tokio::test]
async fn holds_refuse_deletes_and_admin_delete_keeps_other_peoples_comments() {
    let h = harness(guarded_routes()).await;
    as_admin(&h).await;
    let db = &h.state.sea_db;
    let cookie = Some(h.cookie_a.as_str());
    let victim = seed_user(&h.state, "victim").await;
    let v = victim.id;
    let a = h.uid_a;
    let b = h.uid_b;
    exec(
        db,
        "INSERT INTO categories (id, name, slug, color, text_color) VALUES (1, 'c', 'c', '#000', '#fff')",
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO posts (id, title, slug, content, status, author_id, category_id, tag_ids, \
             created_at, updated_at) VALUES (1, 't', 's', '{{}}', 'draft', {v}, 1, '[]', \
             '2019-01-01 00:00:00', '2019-01-01 00:00:00')"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO post_comments (id, post_id, user_id, content, created_at, updated_at) \
             VALUES (1, 1, {v}, 'victim', '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00'), \
             (2, 1, {a}, 'own', '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00'), \
             (3, 1, {b}, 'other', '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO media (id, bucket, object_key, mime_type, size, uploader_id, is_optimized, \
             created_at, updated_at) VALUES (1, 'b', 'media/1.png', 'image/png', 1, {a}, 0, \
             '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;

    let media_hold = hold(db, "media", 1).await;
    let comment_hold = hold(db, "comment", 2).await;
    for uri in ["/media/delete/1", "/comment/delete/2"] {
        let (status, body) = send(&h.app, "POST", uri, cookie, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}: {body}");
    }
    assert_eq!(count(db, "SELECT COUNT(*) FROM media").await, 1);
    assert_eq!(count(db, "SELECT COUNT(*) FROM post_comments").await, 3);
    lapse(db, media_hold).await;
    lapse(db, comment_hold).await;
    let (status, body) = send(&h.app, "POST", "/comment/delete/2", cookie, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let uri = format!("/user/admin/delete/{v}");
    let confirm = json!({ "confirmEmail": victim.email });
    let user_hold = hold(db, "user", v).await;
    let (status, body) = send(&h.app, "POST", &uri, cookie, Some(&confirm)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(!scrubbed(db, v).await);
    lapse(db, user_hold).await;

    let now = Utc::now().timestamp();
    data_request::open(db, Some(a), data_request::ORIGIN_ADMIN, v, now)
        .await
        .unwrap();
    let (status, body) = send(&h.app, "POST", &uri, cookie, Some(&confirm)).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(scrubbed(db, v).await);
    assert_eq!(count(db, "SELECT id FROM post_comments").await, 3);
    assert_eq!(
        count(
            db,
            "SELECT COUNT(*) FROM posts WHERE id = 1 AND author_id = -1"
        )
        .await,
        1
    );
    let open = "SELECT COUNT(*) FROM data_requests WHERE closed_at IS NULL";
    assert_eq!(count(db, open).await, 0);
    assert_eq!(count(db, "SELECT COUNT(*) FROM erasure_receipts").await, 1);
}
