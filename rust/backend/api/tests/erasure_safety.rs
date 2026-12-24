mod reading_common;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::FromRef;
use axum::http::StatusCode;
use axum::Router;
use chrono::Utc;
use reading_common::{harness, seed_user, send, Harness};
use rux_auth::AuthBackend as _;
use ruxlog::db::sea_models::legal_hold::{actions, HoldRule, HoldSubject, NewHold};
use ruxlog::db::sea_models::{passkey_credential, user};
use ruxlog::modules::passkey_v1::controller::complete_passkey_login;
use ruxlog::modules::{category_v1, media_v1, post_comment_v1, post_v1, user_v1};
use ruxlog::services::auth::AuthBackend;
use ruxlog::services::billing::provider::{
    BillingError, BillingProvider, CheckoutSession, ParsedWebhook, PlanCharge, SubscriptionInfo,
    WebhookEvent,
};
use ruxlog::services::billing::router::{BillingRouter, GeoRouter, GeoRulesConfig};
use ruxlog::services::oauth::login::{finish_oauth_login_with_db, OAuthProvider};
use ruxlog::services::{data_request, retention};
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, EntityTrait, Statement};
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

async fn assert_proven_refusals_name_the_pending_deletion(h: &Harness, user_id: i32) {
    let db = &h.state.sea_db;
    let account = user::Entity::find_by_id(user_id)
        .one(db)
        .await
        .unwrap()
        .expect("account");
    let mut auth = rux_auth::AuthSession::new(
        AuthBackend::from_ref(&h.state),
        tower_sessions::Session::new(None, h.state.session_store.clone(), None),
    )
    .await;
    let passkey = passkey_credential::Model {
        id: 1,
        user_id,
        credential_id: "c".into(),
        public_key: Vec::new(),
        counter: 0,
        device_type: None,
        transports: None,
        created_at: Utc::now().fixed_offset(),
        last_used_at: None,
    };

    let oauth = finish_oauth_login_with_db(db, &mut auth, &account, OAuthProvider::Google)
        .await
        .expect_err("oauth refused");
    let keyed = complete_passkey_login(db, &mut auth, &passkey, &account)
        .await
        .map(|_| ())
        .expect_err("passkey refused");

    for refusal in [oauth, keyed] {
        let context = refusal.context.expect("context");
        assert_eq!(context["reasonCode"], "account_deletion_pending");
        assert_eq!(context["appealPath"], "/appeal");
    }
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
    assert_proven_refusals_name_the_pending_deletion(&h, h.uid_a).await;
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
        .nest("/post", post_v1::routes())
        .nest("/category", category_v1::routes())
}

async fn seed_thread(db: &DatabaseConnection, author: i32, commenter: i32) {
    exec(
        db,
        "INSERT INTO categories (id, name, slug, color, text_color) VALUES (1, 'c', 'c', '#000', '#fff')",
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO posts (id, title, slug, content, status, author_id, category_id, tag_ids, \
             created_at, updated_at) VALUES (1, 't', 's', '{{}}', 'draft', {author}, 1, '[]', \
             '2019-01-01 00:00:00', '2019-01-01 00:00:00')"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO post_comments (id, post_id, user_id, content, created_at, updated_at) \
             VALUES (1, 1, {commenter}, 'kept', '2019-01-01T00:00:00+00:00', \
             '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;
}

#[tokio::test]
async fn held_content_blocks_post_and_category_deletes() {
    let h = harness(guarded_routes()).await;
    as_admin(&h).await;
    let db = &h.state.sea_db;
    let cookie = Some(h.cookie_a.as_str());
    let author = seed_user(&h.state, "writer").await.id;
    seed_thread(db, author, h.uid_b).await;
    let confirm = json!({ "confirmSlug": "c" });
    let deletes = [
        ("/post/delete/1", None),
        ("/category/delete/1", Some(&confirm)),
    ];

    for (kind, id) in [
        ("post", 1),
        ("comment", 1),
        ("user", author),
        ("user", h.uid_b),
    ] {
        let held = hold(db, kind, id).await;
        for (uri, body) in deletes {
            let (status, reply) = send(&h.app, "POST", uri, cookie, body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{kind} {uri}: {reply}");
            assert!(reply.to_string().contains("legal hold"), "{reply}");
        }
        assert_eq!(count(db, "SELECT COUNT(*) FROM posts").await, 1, "{kind}");
        assert_eq!(count(db, "SELECT COUNT(*) FROM post_comments").await, 1);
        assert_eq!(count(db, "SELECT COUNT(*) FROM categories").await, 1);
        lapse(db, held).await;
    }

    let (status, reply) = send(&h.app, "POST", "/category/delete/1", cookie, Some(&confirm)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(count(db, "SELECT COUNT(*) FROM posts").await, 0);
}

#[tokio::test]
async fn held_comment_or_media_keeps_the_request_open_until_release() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let late = now + data_request::RESPONSE_SECS + 10;
    seed_thread(db, seed_user(&h.state, "writer").await.id, h.uid_a).await;
    exec(
        db,
        &format!(
            "INSERT INTO media (id, bucket, object_key, mime_type, size, uploader_id, is_optimized, \
             created_at, updated_at) VALUES (1, 'b', 'media/1.png', 'image/png', 1, {}, 0, \
             '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')",
            h.uid_b
        ),
    )
    .await;
    let comment_hold = hold(db, "comment", 1).await;
    let media_hold = hold(db, "media", 1).await;
    for user in [h.uid_a, h.uid_b] {
        notify(db, user).await;
        let out = data_request::erase_self(&h.state, user, now)
            .await
            .expect("processed");
        assert!(!out.user_row_erased);
        assert_eq!(notifications(db, user).await, 0);
        assert!(!scrubbed(db, user).await);
    }
    let pending = "SELECT COUNT(*) FROM data_requests \
                   WHERE closed_at IS NULL AND deferred_at IS NOT NULL";
    assert_eq!(count(db, pending).await, 2);
    let receipts = "SELECT COUNT(*) FROM erasure_receipts";
    let before = count(db, receipts).await;
    for _ in 0..2 {
        let done = data_request::complete_deferred(&h.state, now)
            .await
            .unwrap();
        assert_eq!((done.completed, done.failed), (0, 0));
    }
    assert!(count(db, receipts).await <= before + 1);
    assert_eq!(count(db, "SELECT COUNT(*) FROM post_comments").await, 1);
    assert_eq!(data_request::overdue(db, late).await.unwrap().count, 0);

    lapse(db, comment_hold).await;
    lapse(db, media_hold).await;
    assert_eq!(data_request::overdue(db, late).await.unwrap().count, 2);
    exec(db, "DELETE FROM media").await;
    let done = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(done.completed, 2);
    assert!(scrubbed(db, h.uid_a).await && scrubbed(db, h.uid_b).await);
    assert_eq!(count(db, "SELECT COUNT(*) FROM post_comments").await, 0);
    assert_eq!(count(db, pending).await, 0);
}

async fn strand(db: &DatabaseConnection, user: i32, erased_at: i64) {
    exec(
        db,
        &format!(
            "UPDATE users SET created_at = '2019-01-01T00:00:00+00:00', \
             updated_at = '2019-01-01T00:00:00+00:00' WHERE id = {user}"
        ),
    )
    .await;
    let report = retention::erase_subject(db, None, user, erased_at)
        .await
        .unwrap();
    exec(
        db,
        &format!(
            "INSERT INTO data_requests (subject_kind, subject_id, origin, received_at, due_at, \
             closed_at, receipt_id, opened_by, expires_at, retention_class) VALUES \
             ('user', '{user}', 'self', {erased_at}, {erased_at}, {erased_at}, {}, NULL, \
             253402300799, 'erasure_24m')",
            report.receipt_id
        ),
    )
    .await;
}

#[tokio::test]
async fn requests_closed_by_the_old_hold_code_are_repaired_but_never_erase_held_accounts() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let idle = seed_user(&h.state, "idle").await.id;
    let back = h.uid_a;
    let holds = [hold(db, "user", idle).await, hold(db, "user", back).await];
    for user in [idle, back] {
        notify(db, user).await;
        strand(db, user, now - 3_600).await;
    }
    exec(
        db,
        &format!("INSERT INTO user_sessions (user_id, last_seen) VALUES ({back}, datetime('now'))"),
    )
    .await;

    assert_eq!(data_request::reopen_stranded(db, now).await.unwrap(), 1);
    assert_eq!(data_request::reopen_stranded(db, now).await.unwrap(), 0);
    let held = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(held.completed, 0);
    assert!(data_request::erasure_pending(db, idle).await.unwrap());
    assert!(!data_request::erasure_pending(db, back).await.unwrap());
    assert_eq!(notifications(db, idle).await, 1);
    assert!(!scrubbed(db, idle).await);

    for id in holds {
        lapse(db, id).await;
    }
    let done = data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(done.completed, 1);
    assert!(scrubbed(db, idle).await);
    assert!(!scrubbed(db, back).await);
    assert_eq!(notifications(db, back).await, 1);
    assert_eq!(data_request::reopen_stranded(db, now).await.unwrap(), 0);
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

async fn buy_everything(db: &DatabaseConnection, user: i32) {
    let at = "'2019-01-01T00:00:00+00:00'";
    let pii = "'{\"email\":\"buyer@example.com\"}'";
    for sql in [
        format!(
            "INSERT INTO subscriptions (id, user_id, plan_id, provider, provider_customer_id, \
             status, cancel_at_period_end, metadata, created_at, updated_at) \
             VALUES ({user}, {user}, 1, 'p', 'cus', 'active', 0, {pii}, {at}, {at})"
        ),
        format!(
            "INSERT INTO payments (user_id, provider, amount_cents, currency, status, metadata, \
             created_at, updated_at) VALUES ({user}, 'p', 5, 'usd', 'completed', {pii}, {at}, {at})"
        ),
        format!(
            "INSERT INTO invoices (user_id, invoice_number, amount_cents, currency, status, \
             pdf_url, metadata, created_at, updated_at) VALUES ({user}, 'n{user}', 5, 'usd', \
             'paid', 'https://example.invalid/{user}', {pii}, {at}, {at})"
        ),
        format!(
            "INSERT INTO post_purchases (user_id, post_id, provider, amount_cents, currency, \
             created_at) VALUES ({user}, 1, 'p', 5, 'usd', {at})"
        ),
        format!(
            "INSERT INTO billing_checkout_intents (provider, session_id, user_id, created_at) \
             VALUES ('p', 's{user}', {user}, 1)"
        ),
    ] {
        exec(db, &sql).await;
    }
}

async fn private_billing_values(db: &DatabaseConnection, user: i32) -> i64 {
    count(
        db,
        &format!(
            "SELECT (SELECT COUNT(metadata) + COUNT(provider_customer_id) FROM subscriptions \
             WHERE user_id = {user}) + (SELECT COUNT(metadata) FROM payments WHERE user_id = {user}) \
             + (SELECT COUNT(metadata) + COUNT(pdf_url) FROM invoices WHERE user_id = {user})"
        ),
    )
    .await
}

async fn billing_rows(db: &DatabaseConnection, user: i32) -> (i64, i64) {
    let kept = count(
        db,
        &format!(
            "SELECT (SELECT COUNT(*) FROM subscriptions WHERE user_id = {user}) \
             + (SELECT COUNT(*) FROM payments WHERE user_id = {user}) \
             + (SELECT COUNT(*) FROM invoices WHERE user_id = {user}) \
             + (SELECT COUNT(*) FROM post_purchases WHERE user_id = {user})"
        ),
    )
    .await;
    let intents = count(
        db,
        &format!("SELECT COUNT(*) FROM billing_checkout_intents WHERE user_id = {user}"),
    )
    .await;
    (kept, intents)
}

#[tokio::test]
async fn erasure_drops_checkout_state_and_keeps_scrubbed_financial_records() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    seed_thread(db, seed_user(&h.state, "writer").await.id, h.uid_a).await;
    exec(
        db,
        "INSERT INTO plans (id, name, slug, price_cents, currency, interval, trial_days, \
         is_active, sort_order, created_at, updated_at) VALUES (1, 'n', 's', 5, 'usd', 'monthly', \
         0, 1, 0, '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')",
    )
    .await;
    buy_everything(db, h.uid_a).await;
    buy_everything(db, h.uid_b).await;
    hold(db, "user", h.uid_b).await;

    data_request::erase_self(&h.state, h.uid_a, now)
        .await
        .expect("erased");
    data_request::erase_self(&h.state, h.uid_b, now)
        .await
        .expect("deferred");

    assert_eq!(billing_rows(db, h.uid_a).await, (4, 0));
    assert_eq!(private_billing_values(db, h.uid_a).await, 0);
    assert_eq!(billing_rows(db, h.uid_b).await, (4, 1));
    assert_eq!(private_billing_values(db, h.uid_b).await, 5);
    let listed = format!(
        "SELECT COUNT(*) FROM erasure_receipts e, json_each(e.retained) l \
         WHERE e.subject_id = '{}' AND json_extract(l.value, '$.basis') = 'financial_record'",
        h.uid_a
    );
    assert_eq!(count(db, &listed).await, 4);

    exec(db, "UPDATE payments SET metadata = '{}'").await;
    retention::replay_erasures(db, now).await.unwrap();
    assert_eq!(private_billing_values(db, h.uid_a).await, 0);
    assert_eq!(billing_rows(db, h.uid_b).await, (4, 1));

    for table in ["invoices", "post_purchases", "payments", "subscriptions"] {
        exec(db, &format!("DROP TABLE {table}")).await;
    }
    let late = seed_user(&h.state, "late").await.id;
    let out = data_request::erase_self(&h.state, late, now)
        .await
        .expect("erasure without billing tables");
    assert!(out.user_row_erased);
}

#[tokio::test]
async fn media_left_by_an_old_hold_closure_is_released_only_when_nothing_holds_it() {
    let h = harness(user_v1::routes()).await;
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let (gone, live) = (h.uid_a, h.uid_b);
    seed_thread(db, live, gone).await;
    for (id, owner) in [
        (1, gone.to_string()),
        (2, "NULL".into()),
        (3, live.to_string()),
    ] {
        exec(
            db,
            &format!(
                "INSERT INTO media (id, bucket, object_key, mime_type, size, uploader_id, \
                 is_optimized, created_at, updated_at) VALUES ({id}, 'b', 'm/{id}', 'image/png', 1, \
                 {owner}, 0, '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')"
            ),
        )
        .await;
    }
    retention::erase_subject(db, None, gone, now).await.unwrap();
    exec(
        db,
        &format!(
            "UPDATE users SET name = 'Erased user', email = 'erased-{gone}@erased.invalid', \
             password = NULL, google_id = NULL WHERE id = {gone}"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "UPDATE erasure_receipts SET retained = \
             '[{{\"table\":\"media\",\"rows\":1,\"id\":2,\"basis\":\"legal_hold\"}}]' \
             WHERE subject_id = '{gone}'"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO post_comments (id, post_id, user_id, content, created_at, updated_at) \
             VALUES (2, 1, {gone}, 'left', '2019-01-01T00:00:00+00:00', \
             '2019-01-01T00:00:00+00:00')"
        ),
    )
    .await;

    let media_hold = hold(db, "media", 1).await;
    let comment_hold = hold(db, "comment", 2).await;
    let other = hold(db, "media", 2).await;
    assert!(data_request::released_media(db, now)
        .await
        .unwrap()
        .is_empty());
    lapse(db, media_hold).await;
    lapse(db, other).await;
    let user_hold = hold(db, "user", gone).await;
    assert!(data_request::released_media(db, now)
        .await
        .unwrap()
        .is_empty());
    lapse(db, user_hold).await;
    exec(db, "UPDATE posts SET featured_image_id = 1 WHERE id = 1").await;
    let post_hold = hold(db, "post", 1).await;
    assert_eq!(
        data_request::released_media(db, now).await.unwrap(),
        vec![(2, gone)]
    );
    lapse(db, post_hold).await;
    let mut released = data_request::released_media(db, now).await.unwrap();
    released.sort_unstable();
    assert_eq!(released, vec![(1, gone), (2, gone)]);

    exec(db, "DELETE FROM media WHERE id IN (1, 2)").await;
    let comments = format!("SELECT COUNT(*) FROM post_comments WHERE user_id = {gone}");
    data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(count(db, &comments).await, 1, "held comment kept");
    lapse(db, comment_hold).await;
    data_request::complete_deferred(&h.state, now)
        .await
        .unwrap();
    assert_eq!(count(db, &comments).await, 0);
}

#[derive(Default)]
struct FakeProvider {
    down: AtomicBool,
    cancelled: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl BillingProvider for FakeProvider {
    fn provider_name(&self) -> &'static str {
        "p"
    }

    async fn create_checkout(
        &self,
        _: &PlanCharge,
        _: &str,
        _: i32,
        _: &str,
        _: &str,
    ) -> Result<CheckoutSession, BillingError> {
        Err(BillingError::Other("unused".into()))
    }

    async fn cancel_subscription(&self, reference: &str, _: bool) -> Result<(), BillingError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(BillingError::ProviderApi("down".into()));
        }
        self.cancelled.lock().unwrap().push(reference.into());
        Ok(())
    }

    async fn get_subscription(&self, _: &str) -> Result<SubscriptionInfo, BillingError> {
        Err(BillingError::ProviderApi("down".into()))
    }

    async fn verify_webhook(&self, _: WebhookEvent) -> Result<ParsedWebhook, BillingError> {
        Err(BillingError::Other("unused".into()))
    }

    async fn create_portal_session(&self, _: &str, _: &str) -> Result<String, BillingError> {
        Err(BillingError::Other("unused".into()))
    }
}

#[tokio::test]
async fn subscriptions_of_deleted_accounts_are_cancelled_and_retried_until_the_provider_answers() {
    let mut h = harness(user_v1::routes()).await;
    let fake = Arc::new(FakeProvider::default());
    let provider: Arc<dyn BillingProvider> = fake.clone();
    h.state.billing_router = Arc::new(BillingRouter::new(
        HashMap::from([("p".to_string(), provider)]),
        GeoRouter::new(GeoRulesConfig {
            default_provider: "p".into(),
            rules: vec![],
        }),
    ));
    let db = &h.state.sea_db;
    let now = Utc::now().timestamp();
    let stays = seed_user(&h.state, "stays").await.id;
    exec(
        db,
        "INSERT INTO plans (id, name, slug, price_cents, currency, interval, trial_days, \
         is_active, sort_order, created_at, updated_at) VALUES (1, 'n', 's', 5, 'usd', 'monthly', \
         0, 1, 0, '2019-01-01T00:00:00+00:00', '2019-01-01T00:00:00+00:00')",
    )
    .await;
    for user in [h.uid_a, h.uid_b, stays] {
        exec(
            db,
            &format!(
                "INSERT INTO subscriptions (user_id, plan_id, provider, provider_subscription_id, \
                 status, cancel_at_period_end, created_at, updated_at) VALUES ({user}, 1, 'p', \
                 'sub{user}', 'active', 0, '2019-01-01T00:00:00+00:00', \
                 '2019-01-01T00:00:00+00:00')"
            ),
        )
        .await;
    }
    hold(db, "user", h.uid_b).await;
    data_request::erase_self(&h.state, h.uid_a, now)
        .await
        .expect("erased");
    data_request::erase_self(&h.state, h.uid_b, now)
        .await
        .expect("deferred");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(
        fake.cancelled.lock().unwrap().is_empty(),
        "billing is unmounted"
    );

    let live = "SELECT COUNT(*) FROM subscriptions WHERE status = 'active'";
    let router = h.state.billing_router.clone();
    fake.down.store(true, Ordering::SeqCst);
    assert_eq!(
        data_request::cancel_departed_subscriptions(db, &router)
            .await
            .unwrap(),
        2
    );
    assert_eq!(count(db, live).await, 3);

    fake.down.store(false, Ordering::SeqCst);
    for _ in 0..2 {
        assert_eq!(
            data_request::cancel_departed_subscriptions(db, &router)
                .await
                .unwrap(),
            0
        );
    }
    let mut cancelled = fake.cancelled.lock().unwrap().clone();
    cancelled.sort();
    let mut departed = [h.uid_a, h.uid_b].map(|user| format!("sub{user}"));
    departed.sort();
    assert_eq!(cancelled, departed);
    assert_eq!(count(db, live).await, 1);
}
