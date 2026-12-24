use axum::{
    body::Bytes,
    extract::{Path, RawQuery, State},
    http::HeaderMap,
    Json,
};
use axum_client_ip::ClientIp;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DbErr, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    Set, SqlErr,
};
use serde_json::json;
use std::future::Future;
use std::sync::Arc;

use crate::db::sea_models::discount_code;
use crate::db::sea_models::invoice;
use crate::db::sea_models::payment;
use crate::db::sea_models::plan;
use crate::db::sea_models::post_access;
use crate::db::sea_models::subscription;
use crate::error::codes::ErrorCode;
use crate::error::response::ErrorResponse;
use crate::services::auth::AuthSession;
use crate::services::billing::cancel;
use crate::services::billing::ledger::{self, NewCheckoutIntent};
use crate::services::paywall;
use crate::AppState;

use crate::services::billing::provider::{
    BillingError, BillingProvider, CheckoutSession, PlanCharge, WebhookEvent,
};

use super::validator::*;

async fn remember_checkout(
    state: &AppState,
    provider: &str,
    session: &CheckoutSession,
    intent: NewCheckoutIntent,
) -> Result<(), ErrorResponse> {
    if session.session_id.is_empty() {
        return Err(ErrorResponse::new(ErrorCode::ExternalServiceError)
            .with_message("Checkout failed: the provider returned no session id"));
    }
    ledger::record_checkout_intent(&state.sea_db, provider, &session.session_id, intent)
        .await
        .map_err(|error| {
            tracing::error!(%error, provider, "failed to store the checkout intent");
            ErrorResponse::new(ErrorCode::QueryError)
        })
}

fn checkout_failed(what: &str, error: BillingError) -> ErrorResponse {
    let code = match error {
        BillingError::Config(_) => ErrorCode::OperationNotAllowed,
        _ => ErrorCode::ExternalServiceError,
    };
    ErrorResponse::new(code).with_message(format!("{what}: {error}"))
}

fn is_duplicate(error: &DbErr) -> bool {
    matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
}

pub async fn admin_list_plans(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let query: Vec<plan::model::Model> = plan::Entity::find()
        .order_by_asc(plan::Column::SortOrder)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    let plans: Vec<PlanResponse> = query
        .into_iter()
        .map(|p| PlanResponse {
            id: p.id,
            name: p.name,
            slug: p.slug,
            description: p.description,
            price_cents: p.price_cents,
            currency: p.currency,
            interval: p.interval,
            trial_days: p.trial_days,
            features: p.features,
            is_active: p.is_active,
            sort_order: p.sort_order,
            created_at: p.created_at,
            updated_at: p.updated_at,
        })
        .collect();

    Ok(Json(json!({ "data": plans })))
}

pub async fn admin_create_plan(
    State(state): State<AppState>,
    Json(payload): Json<CreatePlanPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let active_model = plan::ActiveModel {
        name: Set(payload.name),
        slug: Set(payload.slug),
        description: Set(payload.description),
        price_cents: Set(payload.price_cents),
        currency: Set(payload.currency),
        interval: Set(payload.interval),
        trial_days: Set(payload.trial_days.unwrap_or(0)),
        features: Set(payload.features),
        is_active: Set(payload.is_active.unwrap_or(true)),
        sort_order: Set(payload.sort_order.unwrap_or(0)),
        ..Default::default()
    };

    let model = active_model.insert(&state.sea_db).await.map_err(|e| {
        if is_duplicate(&e) {
            ErrorResponse::new(ErrorCode::DuplicateEntry)
                .with_message("A plan with this slug already exists")
        } else {
            ErrorResponse::new(ErrorCode::QueryError)
        }
    })?;

    Ok(Json(json!({
        "data": { "id": model.id, "slug": model.slug },
        "message": "Plan created"
    })))
}

pub async fn admin_update_plan(
    State(state): State<AppState>,
    Path(plan_id): Path<i32>,
    Json(payload): Json<UpdatePlanPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let existing = plan::Entity::find_by_id(plan_id)
        .one(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?
        .ok_or_else(|| {
            ErrorResponse::new(ErrorCode::RecordNotFound).with_message("Plan not found")
        })?;

    let mut active: plan::ActiveModel = existing.into();

    if let Some(name) = payload.name {
        active.name = Set(name);
    }
    if let Some(description) = payload.description {
        active.description = Set(Some(description));
    }
    if let Some(price_cents) = payload.price_cents {
        active.price_cents = Set(price_cents);
    }
    if let Some(currency) = payload.currency {
        active.currency = Set(currency);
    }
    if let Some(interval) = payload.interval {
        active.interval = Set(interval);
    }
    if let Some(trial_days) = payload.trial_days {
        active.trial_days = Set(trial_days);
    }
    if let Some(features) = payload.features {
        active.features = Set(Some(features));
    }
    if let Some(is_active) = payload.is_active {
        active.is_active = Set(is_active);
    }
    if let Some(sort_order) = payload.sort_order {
        active.sort_order = Set(sort_order);
    }
    active.updated_at = Set(chrono::Utc::now().fixed_offset());

    active
        .update(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "message": "Plan updated" })))
}

pub async fn admin_delete_plan(
    State(state): State<AppState>,
    Path(plan_id): Path<i32>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let sub_count = subscription::Entity::find()
        .filter(subscription::Column::PlanId.eq(plan_id))
        .count(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    if sub_count > 0 {
        return Err(ErrorResponse::new(ErrorCode::DependencyExists)
            .with_message("Cannot delete plan with active subscriptions"));
    }

    plan::Entity::delete_by_id(plan_id)
        .exec(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "message": "Plan deleted" })))
}

pub async fn admin_list_subscriptions(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let subs: Vec<subscription::model::Model> = subscription::Entity::find()
        .order_by_desc(subscription::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": subs })))
}

pub async fn admin_cancel_subscription(
    State(state): State<AppState>,
    Path(subscription_id): Path<i32>,
    Json(payload): Json<CancelSubscriptionPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let sub = subscription::Entity::find_by_id(subscription_id)
        .one(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?
        .ok_or_else(|| {
            ErrorResponse::new(ErrorCode::RecordNotFound).with_message("Subscription not found")
        })?;

    let mut immediately = payload.immediately.unwrap_or(false);
    if let Some(provider_sub_id) = &sub.provider_subscription_id {
        immediately = cancel::cancel_at_provider(
            &state.billing_router,
            &sub.provider,
            provider_sub_id,
            immediately,
        )
        .await
        .map_err(|_| {
            ErrorResponse::new(ErrorCode::ExternalServiceError)
                .with_message("The provider did not cancel the subscription; nothing was changed")
        })?;
    }

    ledger::record_admin_cancel(&state.sea_db, sub, immediately)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    let message = if immediately {
        "Subscription canceled"
    } else {
        "Subscription will cancel at the end of the period"
    };
    Ok(Json(json!({ "message": message })))
}

pub async fn admin_list_payments(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let payments_list: Vec<payment::model::Model> = payment::Entity::find()
        .order_by_desc(payment::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": payments_list })))
}

pub async fn admin_list_invoices(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let invoices_list: Vec<invoice::model::Model> = invoice::Entity::find()
        .order_by_desc(invoice::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": invoices_list })))
}

pub async fn admin_list_discount_codes(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let codes: Vec<discount_code::model::Model> = discount_code::Entity::find()
        .order_by_desc(discount_code::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": codes })))
}

pub async fn admin_create_discount_code(
    State(state): State<AppState>,
    Json(payload): Json<CreateDiscountCodePayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let active_model = discount_code::ActiveModel {
        code: Set(payload.code.to_uppercase()),
        description: Set(payload.description),
        discount_type: Set(match payload.discount_type {
            DiscountTypeValue::Percentage => discount_code::model::DiscountType::Percentage,
            DiscountTypeValue::FixedAmount => discount_code::model::DiscountType::FixedAmount,
        }),
        discount_value: Set(payload.discount_value),
        currency: Set(payload.currency),
        max_redemptions: Set(payload.max_redemptions),
        redeemed_count: Set(0),
        valid_from: Set(payload.valid_from),
        valid_until: Set(payload.valid_until),
        plan_id: Set(payload.plan_id),
        is_active: Set(payload.is_active.unwrap_or(true)),
        ..Default::default()
    };

    let model = active_model.insert(&state.sea_db).await.map_err(|e| {
        if is_duplicate(&e) {
            ErrorResponse::new(ErrorCode::DuplicateEntry)
                .with_message("A discount code with this code already exists")
        } else {
            ErrorResponse::new(ErrorCode::QueryError)
        }
    })?;

    Ok(Json(json!({
        "data": { "id": model.id, "code": model.code },
        "message": "Discount code created"
    })))
}

pub async fn admin_delete_discount_code(
    State(state): State<AppState>,
    Path(code_id): Path<i32>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    discount_code::Entity::delete_by_id(code_id)
        .exec(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "message": "Discount code deleted" })))
}

pub async fn public_list_plans(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let plans: Vec<plan::model::Model> = plan::Entity::find()
        .filter(plan::Column::IsActive.eq(true))
        .order_by_asc(plan::Column::SortOrder)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": plans })))
}

pub async fn create_checkout(
    State(state): State<AppState>,
    auth: AuthSession,
    ClientIp(client_ip): ClientIp,
    Json(payload): Json<CreateCheckoutPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let user = auth.user.ok_or_else(|| {
        ErrorResponse::new(ErrorCode::Unauthorized).with_message("Not authenticated")
    })?;
    let user_id = user.id;
    let user_email = user.email.clone();
    let plan = plan::Entity::find()
        .filter(plan::Column::Slug.eq(&payload.plan_slug))
        .filter(plan::Column::IsActive.eq(true))
        .one(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?
        .ok_or_else(|| {
            ErrorResponse::new(ErrorCode::RecordNotFound).with_message("Plan not found")
        })?;

    let success_url = payload
        .success_url
        .unwrap_or_else(|| "/billing/success".to_string());
    let cancel_url = payload
        .cancel_url
        .unwrap_or_else(|| "/billing/cancel".to_string());

    {
        let charge = PlanCharge {
            slug: plan.slug.clone(),
            price_cents: plan.price_cents,
            currency: plan.currency.clone(),
        };
        let (provider, session) = state
            .billing_router
            .create_checkout_for_ip(
                client_ip,
                &charge,
                &user_email,
                user_id,
                &success_url,
                &cancel_url,
            )
            .await
            .map_err(|e| checkout_failed("Checkout failed", e))?;

        let quoted = state.billing_router.charges_stored_price(&provider);
        let intent = NewCheckoutIntent {
            user_id,
            post_id: None,
            amount_cents: quoted.then_some(plan.price_cents),
            currency: quoted.then(|| plan.currency.trim().to_ascii_uppercase()),
            interval: Some(plan.interval),
            plan_id: Some(plan.id),
            product_ref: Some(plan.slug.clone()),
        };
        remember_checkout(&state, &provider, &session, intent).await?;

        Ok(Json(json!({
            "data": {
                "session_id": session.session_id,
                "checkout_url": session.checkout_url,
            }
        })))
    }
}

pub async fn create_post_checkout(
    State(state): State<AppState>,
    auth: AuthSession,
    ClientIp(client_ip): ClientIp,
    Json(payload): Json<CreatePostCheckoutPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let user = auth.user.ok_or_else(|| {
        ErrorResponse::new(ErrorCode::Unauthorized).with_message("Not authenticated")
    })?;
    let user_id = user.id;
    let user_email = user.email.clone();

    let policy = paywall::load_post_access_policy(&state.sea_db, payload.post_id).await?;
    let amount_cents = match (policy.access_type, policy.price_cents) {
        (paywall::PostAccessType::Paid, Some(cents)) if cents > 0 => cents,
        _ => {
            return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
                .with_message("This post is not available for one-time purchase"));
        }
    };
    let currency = policy
        .currency
        .filter(|currency| !currency.trim().is_empty())
        .ok_or_else(|| {
            ErrorResponse::new(ErrorCode::OperationNotAllowed)
                .with_message("This post has a price but no currency")
        })?;

    let success_url = payload
        .success_url
        .unwrap_or_else(|| "/billing/success".to_string());
    let cancel_url = payload
        .cancel_url
        .unwrap_or_else(|| "/billing/cancel".to_string());

    {
        let (provider, session) = state
            .billing_router
            .create_post_checkout_for_ip(
                client_ip,
                payload.post_id,
                amount_cents,
                &currency,
                &user_email,
                user_id,
                &success_url,
                &cancel_url,
            )
            .await
            .map_err(|e| checkout_failed("Post checkout failed", e))?;

        let intent = NewCheckoutIntent {
            user_id,
            post_id: Some(payload.post_id),
            amount_cents: Some(amount_cents),
            currency: Some(currency),
            interval: None,
            plan_id: None,
            product_ref: None,
        };
        remember_checkout(&state, &provider, &session, intent).await?;

        Ok(Json(json!({
            "data": {
                "session_id": session.session_id,
                "checkout_url": session.checkout_url,
            }
        })))
    }
}

pub async fn my_subscriptions(
    State(state): State<AppState>,
    auth: AuthSession,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let user = auth.user.ok_or_else(|| {
        ErrorResponse::new(ErrorCode::Unauthorized).with_message("Not authenticated")
    })?;
    let user_id = user.id;
    let subs: Vec<subscription::model::Model> = subscription::Entity::find()
        .filter(subscription::Column::UserId.eq(user_id))
        .order_by_desc(subscription::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": subs })))
}

pub async fn my_payments(
    State(state): State<AppState>,
    auth: AuthSession,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let user = auth.user.ok_or_else(|| {
        ErrorResponse::new(ErrorCode::Unauthorized).with_message("Not authenticated")
    })?;
    let user_id = user.id;
    let payments_list: Vec<payment::model::Model> = payment::Entity::find()
        .filter(payment::Column::UserId.eq(user_id))
        .order_by_desc(payment::Column::CreatedAt)
        .all(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "data": payments_list })))
}

pub async fn webhook_receiver(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    RawQuery(raw_query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    {
        let webhook_event = WebhookEvent {
            provider: provider.clone(),
            payload: body.to_vec(),
            headers,
            query: raw_query,
        };

        let parsed = state
            .billing_router
            .verify_webhook(webhook_event)
            .await
            .map_err(|e| {
                ErrorResponse::new(ErrorCode::ExternalServiceError)
                    .with_message(format!("Webhook verification failed: {}", e))
            })?;

        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(body.as_ref());
        let body_hash = hex::encode(hasher.finalize());
        let dedup_key = format!("webhook:{provider}:{body_hash}");
        let db = state.sea_db.clone();
        let router = state.billing_router.clone();
        let name = provider.clone();
        let apply = async move {
            let failed = |error: sea_orm::DbErr| {
                tracing::error!(%error, provider = %name, "billing webhook was not applied");
                ErrorResponse::new(ErrorCode::QueryError)
            };
            ledger::apply_event(&db, &name, &parsed)
                .await
                .map_err(failed)?;
            let settled = cancel::cancel_for_departed_account(&db, &router, &name, &parsed)
                .await
                .map_err(failed)?;
            if !settled {
                return Err(ErrorResponse::new(ErrorCode::ServiceUnavailable));
            }
            Ok(())
        };
        match dedup_process_commit(state.gate_store.clone(), dedup_key, apply).await? {
            WebhookDedup::Duplicate => tracing::info!(
                provider = %provider,
                "Replay webhook (already processed within 24h); acknowledging"
            ),
            WebhookDedup::Processed => {}
        }

        Ok(Json(json!({ "received": true })))
    }
}

const WEBHOOK_DEDUP_TTL_SECS: usize = 86_400;
const WEBHOOK_BUSY_TTL_SECS: usize = 60;

#[derive(Debug, Clone, Copy)]
enum WebhookDedup {
    Processed,
    Duplicate,
}

fn task_failed(error: tokio::task::JoinError) -> ErrorResponse {
    tracing::error!(%error, "billing webhook task failed");
    ErrorResponse::new(ErrorCode::InternalServerError)
}

async fn dedup_process_commit<Fut>(
    gate_store: Arc<rux_request_gate::InMemoryStore>,
    dedup_key: String,
    process: Fut,
) -> Result<WebhookDedup, ErrorResponse>
where
    Fut: Future<Output = Result<(), ErrorResponse>> + Send + 'static,
{
    tokio::spawn(apply_once(gate_store, dedup_key, process))
        .await
        .map_err(task_failed)?
}

async fn apply_once<Fut>(
    gate_store: Arc<rux_request_gate::InMemoryStore>,
    dedup_key: String,
    process: Fut,
) -> Result<WebhookDedup, ErrorResponse>
where
    Fut: Future<Output = Result<(), ErrorResponse>> + Send + 'static,
{
    let gate = gate_store.as_ref();
    let busy_key = format!("{dedup_key}:busy");
    if !rux_request_gate::dedup_nx(gate, &busy_key, WEBHOOK_BUSY_TTL_SECS).await {
        return Err(ErrorResponse::new(ErrorCode::ServiceUnavailable));
    }

    let mut outcome = Ok(WebhookDedup::Duplicate);
    if rux_request_gate::dedup_nx(gate, &dedup_key, WEBHOOK_DEDUP_TTL_SECS).await {
        outcome = match tokio::spawn(process).await {
            Ok(applied) => applied.map(|()| WebhookDedup::Processed),
            Err(error) => Err(task_failed(error)),
        };
        if outcome.is_err() {
            rux_request_gate::release_dedup(gate, &dedup_key).await;
        }
    }
    rux_request_gate::release_dedup(gate, &busy_key).await;
    outcome
}

pub async fn check_post_access(
    State(state): State<AppState>,
    Path(post_id): Path<i32>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    let access = post_access::Entity::find()
        .filter(post_access::Column::PostId.eq(post_id))
        .one(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    match access {
        Some(a) => Ok(Json(json!({
            "post_id": post_id,
            "access_type": a.access_type,
            "price_cents": a.price_cents,
            "currency": a.currency,
            "requires_subscription": true,
        }))),
        None => Ok(Json(json!({
            "post_id": post_id,
            "access_type": "free",
            "requires_subscription": false,
        }))),
    }
}

pub async fn admin_set_post_access(
    State(state): State<AppState>,
    Path(post_id): Path<i32>,
    Json(payload): Json<SetPostAccessPayload>,
) -> Result<Json<serde_json::Value>, ErrorResponse> {
    post_access::Entity::delete_many()
        .filter(post_access::Column::PostId.eq(post_id))
        .exec(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    let active_model = post_access::model::ActiveModel {
        post_id: Set(post_id),
        access_type: Set(payload.access_type),
        price_cents: Set(payload.price_cents),
        currency: Set(payload.currency),
        ..Default::default()
    };

    active_model
        .insert(&state.sea_db)
        .await
        .map_err(|_| ErrorResponse::new(ErrorCode::QueryError))?;

    Ok(Json(json!({ "message": "Post access updated" })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::billing::revolut::RevolutProvider;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tokio::sync::Notify;

    #[tokio::test]
    async fn per_post_checkout_defaults_to_not_supported_for_non_overriding_provider() {
        let provider = RevolutProvider::new("k".into(), "s".into());
        let result = provider
            .create_post_checkout(1, 499, "usd", "buyer@example.com", 7, "s", "c")
            .await;
        assert!(result.is_err());
        match result.unwrap_err() {
            crate::services::billing::provider::BillingError::Config(msg) => {
                assert!(
                    msg.contains("not supported"),
                    "expected not-supported message, got: {msg}"
                );
            }
            other => panic!("expected Config error, got {other:?}"),
        }
    }

    async fn deliver(
        gate: &Arc<rux_request_gate::InMemoryStore>,
        attempts: &Arc<AtomicUsize>,
        result: Result<(), ErrorCode>,
    ) -> Result<WebhookDedup, ErrorResponse> {
        let attempts = attempts.clone();
        dedup_process_commit(gate.clone(), "webhook:stripe:body".into(), async move {
            attempts.fetch_add(1, Ordering::SeqCst);
            result.map_err(ErrorResponse::new)
        })
        .await
    }

    #[tokio::test]
    async fn a_failed_delivery_is_processed_again_and_a_successful_one_is_not() {
        let gate = Arc::new(rux_request_gate::InMemoryStore::default());
        let attempts = Arc::new(AtomicUsize::new(0));

        assert!(deliver(&gate, &attempts, Err(ErrorCode::QueryError))
            .await
            .is_err());
        let retry = deliver(&gate, &attempts, Ok(())).await;
        assert!(matches!(retry, Ok(WebhookDedup::Processed)));
        let replay = deliver(&gate, &attempts, Ok(())).await;
        assert!(matches!(replay, Ok(WebhookDedup::Duplicate)));
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_dropped_handler_does_not_swallow_the_retry() {
        let gate = Arc::new(rux_request_gate::InMemoryStore::default());
        let attempts = Arc::new(AtomicUsize::new(0));
        let finish = Arc::new(Notify::new());

        let release = finish.clone();
        let handler =
            dedup_process_commit(gate.clone(), "webhook:stripe:body".into(), async move {
                release.notified().await;
                Err(ErrorResponse::new(ErrorCode::QueryError))
            });
        assert!(tokio::time::timeout(Duration::from_millis(50), handler)
            .await
            .is_err());

        assert!(
            deliver(&gate, &attempts, Ok(())).await.is_err(),
            "a retry during processing must not be acknowledged"
        );
        finish.notify_one();
        tokio::time::sleep(Duration::from_millis(50)).await;

        let retry = deliver(&gate, &attempts, Ok(())).await;
        assert!(matches!(retry, Ok(WebhookDedup::Processed)));
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }
}
