mod reading_common;

use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, FixedOffset, Utc};
use migration::{Migrator, MigratorTrait};
use reading_common::{seed_user, state};
use ruxlog::db::sea_models::user::{self, UserRole};
use ruxlog::db::sea_models::{category, post};
use ruxlog::services::scheduler;
use ruxlog::AppState;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use serde_json::json;

async fn seed_draft(
    state: &AppState,
    author_id: i32,
    category_id: i32,
    slug: &str,
    published_at: DateTime<FixedOffset>,
    updated_at: DateTime<FixedOffset>,
) -> i32 {
    post::ActiveModel {
        title: Set(slug.into()),
        slug: Set(slug.into()),
        content: Set(json!({"time": 0, "blocks": [], "version": "2.30.7"})),
        author_id: Set(author_id),
        category_id: Set(category_id),
        status: Set(post::PostStatus::Draft),
        published_at: Set(Some(published_at)),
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
        now - hour,
        now - hour * 2,
    )
    .await;
    let unpublished = seed_draft(
        &state,
        author.id,
        cat.id,
        "unpublished",
        now - hour * 2,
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
