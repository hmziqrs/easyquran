mod reading_common;

use std::time::Duration;

use axum::http::StatusCode;
use chrono::{DateTime, Duration as ChronoDuration, FixedOffset, Utc};
use migration::{Migrator, MigratorTrait};
use reading_common::{harness, seed_user, send, state};
use ruxlog::db::sea_models::user::{self, UserRole};
use ruxlog::db::sea_models::{category, post, scheduled_post};
use ruxlog::modules::post_v1;
use ruxlog::services::scheduler;
use ruxlog::AppState;
use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, Set};
use serde_json::json;

async fn seed_draft(
    state: &AppState,
    author_id: i32,
    category_id: i32,
    slug: &str,
    published_at: Option<DateTime<FixedOffset>>,
    updated_at: DateTime<FixedOffset>,
) -> i32 {
    post::ActiveModel {
        title: Set(slug.into()),
        slug: Set(slug.into()),
        content: Set(json!({"time": 0, "blocks": [], "version": "2.30.7"})),
        author_id: Set(author_id),
        category_id: Set(category_id),
        status: Set(post::PostStatus::Draft),
        published_at: Set(published_at),
        view_count: Set(0),
        likes_count: Set(0),
        tag_ids: Set(post::TagIds(vec![])),
        created_at: Set(updated_at),
        updated_at: Set(updated_at),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("post seeded")
    .id
}

async fn status_of(state: &AppState, id: i32) -> post::PostStatus {
    post::Entity::find_by_id(id)
        .one(&state.sea_db)
        .await
        .unwrap()
        .unwrap()
        .status
}

#[tokio::test]
async fn the_scheduler_publishes_a_due_schedule_but_not_an_unpublished_post() {
    let state = state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    let reader = seed_user(&state, "author").await;
    let author = user::ActiveModel {
        id: Set(reader.id),
        role: Set(UserRole::Author),
        session_auth_secret: Set(reader.session_auth_secret),
        ..Default::default()
    }
    .update(&state.sea_db)
    .await
    .expect("promote to author");
    let now = Utc::now().fixed_offset();
    let cat = category::ActiveModel {
        name: Set("Schedule".into()),
        slug: Set("schedule".into()),
        color: Set("#ffffff".into()),
        text_color: Set("#000000".into()),
        is_active: Set(true),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("category seeded");

    let hour = ChronoDuration::hours(1);
    let scheduled = seed_draft(
        &state,
        author.id,
        cat.id,
        "scheduled",
        Some(now - hour),
        now - hour * 2,
    )
    .await;
    let unpublished = seed_draft(
        &state,
        author.id,
        cat.id,
        "unpublished",
        Some(now - hour * 2),
        now - hour,
    )
    .await;

    scheduler::start_scheduler(state.clone());
    tokio::time::sleep(Duration::from_millis(400)).await;

    assert_eq!(
        status_of(&state, scheduled).await,
        post::PostStatus::Published
    );
    assert_eq!(
        status_of(&state, unpublished).await,
        post::PostStatus::Draft
    );
}

#[tokio::test]
async fn scheduling_publishes_at_its_time_and_unpublishing_cancels() {
    let h = harness(post_v1::routes()).await;
    let state = &h.state;
    let cookie = Some(h.cookie_a.as_str());
    state
        .sea_db
        .execute_unprepared(&format!(
            "UPDATE users SET role = 'author' WHERE id = {}",
            h.uid_a
        ))
        .await
        .expect("promote to author");
    let now = Utc::now().fixed_offset();
    let cat = category::ActiveModel {
        name: Set("Schedule".into()),
        slug: Set("schedule".into()),
        color: Set("#ffffff".into()),
        text_color: Set("#000000".into()),
        is_active: Set(true),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("category seeded")
    .id;
    let draft = |slug: &'static str, published_at| {
        seed_draft(
            state,
            h.uid_a,
            cat,
            slug,
            published_at,
            now - ChronoDuration::hours(1),
        )
    };
    let due = draft("due", None).await;
    let edited = draft("edited", None).await;
    let cancelled = draft("cancelled", None).await;
    let skewed = draft("skewed", None).await;
    let legacy = draft("legacy", None).await;
    let west = FixedOffset::west_opt(5 * 3_600).unwrap();
    let offset = draft(
        "offset",
        Some((now + ChronoDuration::hours(1)).with_timezone(&west)),
    )
    .await;
    scheduled_post::Entity::upsert(&state.sea_db, legacy, now - ChronoDuration::hours(1))
        .await
        .expect("legacy row");

    let soon = (Utc::now() + ChronoDuration::seconds(2)).to_rfc3339();
    for id in [due, edited, cancelled, skewed] {
        let body = json!({ "post_id": id, "publish_at": soon });
        let (status, reply) = send(&h.app, "POST", "/schedule", cookie, Some(&body)).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
    }
    let (status, reply) = send(
        &h.app,
        "POST",
        &format!("/update/{cancelled}"),
        cookie,
        Some(&json!({ "status": "Draft" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let autosave = json!({
        "post_id": skewed,
        "content": {
            "time": 0,
            "blocks": [{"type": "paragraph", "data": {"text": "kept"}}],
            "version": "2.30.7",
        },
        "updated_at": "2100-01-01T00:00:00Z",
    });
    let (status, reply) = send(&h.app, "POST", "/autosave", cookie, Some(&autosave)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let past = json!({ "post_id": due, "publish_at": "2019-01-01T00:00:00Z" });
    let (status, reply) = send(&h.app, "POST", "/schedule", cookie, Some(&past)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{reply}");

    tokio::time::sleep(Duration::from_millis(2_200)).await;
    let late_edit = json!({ "title": "edited after its time" });
    let (status, reply) = send(
        &h.app,
        "POST",
        &format!("/update/{edited}"),
        cookie,
        Some(&late_edit),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    scheduler::start_scheduler(state.clone());
    tokio::time::sleep(Duration::from_millis(400)).await;

    for (id, expected) in [
        (due, post::PostStatus::Published),
        (edited, post::PostStatus::Published),
        (skewed, post::PostStatus::Published),
        (cancelled, post::PostStatus::Draft),
        (legacy, post::PostStatus::Draft),
        (offset, post::PostStatus::Draft),
    ] {
        assert_eq!(status_of(state, id).await, expected, "post {id}");
    }
    let unpublish = json!({ "status": "Draft" });
    let (status, reply) = send(
        &h.app,
        "POST",
        &format!("/update/{edited}"),
        cookie,
        Some(&unpublish),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let retitle = json!({ "title": "still a draft" });
    let (status, reply) = send(
        &h.app,
        "POST",
        &format!("/update/{edited}"),
        cookie,
        Some(&retitle),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    scheduler::start_scheduler(state.clone());
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(status_of(state, edited).await, post::PostStatus::Draft);
    let again = json!({ "post_id": due, "publish_at": "2099-01-01T00:00:00Z" });
    let (status, reply) = send(&h.app, "POST", "/schedule", cookie, Some(&again)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{reply}");
}
