use chrono::Months;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseBackend,
    DatabaseConnection, DbErr, EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter, Set,
    Statement, TransactionTrait,
};

use ruxlog_types::enums::{PaymentStatus, SubscriptionStatus};

use crate::db::sea_models::{
    billing_checkout_intent as checkout_intent, billing_provider_state as provider_state, payment,
    plan, post_purchase, subscription, user,
};
use crate::services::data_request;

use super::lemon_squeezy;
use super::provider::{
    canonical, canonical_subscription_status, event_time, is_refund_or_dispute_event, ParsedWebhook,
};

const SUBSCRIPTION: &str = "subscription";
const PAYMENT: &str = "payment";
// why: ISO 4217 reserves XXX for "no currency"; a provider that names none gets no guess.
const NO_CURRENCY: &str = "XXX";

// why: SQLite evaluates every right-hand side of DO UPDATE SET against the row as it was before.
const OBSERVE: &str = "INSERT INTO billing_provider_states \
    (provider, kind, reference, status, ended, event_at, period_end, updated_at) \
    VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
    ON CONFLICT (provider, kind, reference) DO UPDATE SET \
    status = CASE WHEN ended = 0 AND (excluded.ended = 1 OR excluded.event_at IS NULL \
        OR event_at IS NULL OR excluded.event_at >= event_at) \
        THEN COALESCE(excluded.status, status) ELSE status END, \
    event_at = CASE WHEN ended = 0 AND (excluded.ended = 1 OR excluded.event_at IS NULL \
        OR event_at IS NULL OR excluded.event_at >= event_at) \
        THEN COALESCE(excluded.event_at, event_at) ELSE event_at END, \
    ended = MAX(ended, excluded.ended), \
    period_end = COALESCE(MAX(period_end, excluded.period_end), period_end, excluded.period_end), \
    updated_at = excluded.updated_at";

pub struct NewCheckoutIntent {
    pub user_id: i32,
    pub post_id: Option<i32>,
    pub plan_id: Option<i32>,
    pub amount_cents: Option<i32>,
    pub currency: Option<String>,
    pub interval: Option<plan::PlanInterval>,
    pub product_ref: Option<String>,
}

#[derive(Default)]
struct Observation {
    status: Option<SubscriptionStatus>,
    ended: bool,
    event_at: Option<i64>,
    period_end: Option<i64>,
}

impl Observation {
    fn paid_checkout(provider: &str, event: &ParsedWebhook) -> Self {
        Self {
            status: Some(SubscriptionStatus::Active),
            ended: false,
            event_at: Some(event_time(provider, &event.data).unwrap_or(0)),
            period_end: event.current_period_end,
        }
    }
}

fn present(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|s| !s.is_empty())
}

fn now() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::Utc::now().fixed_offset()
}

fn to_date(timestamp: i64) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0).map(|d| d.fixed_offset())
}

pub async fn record_checkout_intent(
    db: &DatabaseConnection,
    provider: &str,
    session_id: &str,
    intent: NewCheckoutIntent,
) -> Result<(), DbErr> {
    let row = checkout_intent::ActiveModel {
        provider: Set(provider.to_string()),
        session_id: Set(session_id.to_string()),
        user_id: Set(intent.user_id),
        post_id: Set(intent.post_id),
        plan_id: Set(intent.plan_id),
        amount_cents: Set(intent.amount_cents),
        currency: Set(intent.currency),
        interval: Set(intent.interval),
        product_ref: Set(intent.product_ref),
        provider_subscription_id: Set(None),
        subscription_id: Set(None),
        payment_id: Set(None),
        consumed_at: Set(None),
        created_at: Set(chrono::Utc::now().timestamp()),
    };
    checkout_intent::Entity::insert(row)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

pub async fn apply_event(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    match event.event_type.as_str() {
        canonical::CHECKOUT_COMPLETED => grant_checkout(db, provider, event).await,
        canonical::SUBSCRIPTION_UPDATED | canonical::SUBSCRIPTION_DELETED => {
            apply_lifecycle(db, provider, event).await
        }
        canonical::PAYMENT_SUCCEEDED => record_invoice_payment(db, provider, event).await,
        canonical::PAYMENT_CONFIRMED | canonical::PAYMENT_PENDING => {
            record_one_off_payment(db, provider, event).await
        }
        _ if is_refund_or_dispute_event(event) => revoke(db, provider, event).await,
        _ => {
            tracing::info!(event_type = %event.event_type, "Unhandled billing webhook event");
            Ok(())
        }
    }
}

pub async fn record_admin_cancel(
    db: &DatabaseConnection,
    row: subscription::Model,
    immediately: bool,
) -> Result<(), DbErr> {
    let txn = db.begin().await?;
    if immediately {
        if let Some(reference) = present(&row.provider_subscription_id) {
            let ended = Observation {
                status: Some(SubscriptionStatus::Canceled),
                ended: true,
                event_at: Some(chrono::Utc::now().timestamp()),
                period_end: None,
            };
            observe(&txn, &row.provider, SUBSCRIPTION, reference, ended).await?;
        }
        cancel_row(&txn, row).await?;
    } else {
        let mut active = row.into_active_model();
        active.cancel_at_period_end = Set(true);
        active.updated_at = Set(now());
        active.update(&txn).await?;
    }
    txn.commit().await
}

async fn observe<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    kind: &str,
    reference: &str,
    seen: Observation,
) -> Result<provider_state::Model, DbErr> {
    conn.execute(Statement::from_sql_and_values(
        DatabaseBackend::Sqlite,
        OBSERVE,
        [
            provider.into(),
            kind.into(),
            reference.into(),
            seen.status.map(|s| s.to_value()).into(),
            seen.ended.into(),
            seen.event_at.into(),
            seen.period_end.into(),
            chrono::Utc::now().timestamp().into(),
        ],
    ))
    .await?;
    let key = (
        provider.to_string(),
        kind.to_string(),
        reference.to_string(),
    );
    provider_state::Entity::find_by_id(key)
        .one(conn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound("billing provider state".into()))
}

async fn has_ended<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    kind: &str,
    reference: &str,
) -> Result<bool, DbErr> {
    let key = (
        provider.to_string(),
        kind.to_string(),
        reference.to_string(),
    );
    let state = provider_state::Entity::find_by_id(key).one(conn).await?;
    Ok(state.is_some_and(|s| s.ended))
}

async fn payment_reversed<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    payment_id: &str,
) -> Result<bool, DbErr> {
    has_ended(conn, provider, PAYMENT, payment_id).await
}

pub async fn ended_at_provider<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    reference: &str,
) -> Result<bool, DbErr> {
    has_ended(conn, provider, SUBSCRIPTION, reference).await
}

async fn account_erased<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<bool, DbErr> {
    let erased_email = format!("erased-{user_id}@erased.invalid");
    let open = user::Entity::find_by_id(user_id)
        .filter(user::Column::Email.ne(erased_email))
        .count(conn)
        .await?;
    Ok(open == 0 || data_request::erasure_pending(conn, user_id).await?)
}

// why: an id with no account row may belong to another deployment, so it cancels nothing.
async fn departed<C: ConnectionTrait>(conn: &C, user_id: i32) -> Result<bool, DbErr> {
    let known = user::Entity::find_by_id(user_id).count(conn).await? > 0;
    Ok(known && account_erased(conn, user_id).await?)
}

fn reports_live_subscription(provider: &str, event: &ParsedWebhook) -> bool {
    match event.event_type.as_str() {
        canonical::CHECKOUT_COMPLETED | canonical::PAYMENT_SUCCEEDED => true,
        canonical::SUBSCRIPTION_UPDATED => {
            let status = canonical_subscription_status(event.subscription_status.as_deref());
            let over = matches!(
                status,
                Some(SubscriptionStatus::Canceled | SubscriptionStatus::Expired)
            );
            !over && scheduled_cancel(provider, &event.data) != Some(true)
        }
        _ => false,
    }
}

pub async fn departed_subscription<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<Option<String>, DbErr> {
    if !reports_live_subscription(provider, event) {
        return Ok(None);
    }
    let intent = match present(&event.checkout_session_id) {
        Some(session_id) => find_intent(conn, provider, session_id).await?,
        None => None,
    };
    let reference = present(&event.subscription_id)
        .map(String::from)
        .or_else(|| intent.as_ref()?.provider_subscription_id.clone());
    let Some(reference) = reference else {
        return Ok(None);
    };
    if ended_at_provider(conn, provider, &reference).await? {
        return Ok(None);
    }
    let row = find_subscription(conn, provider, &reference).await?;
    let owner = row
        .map(|row| row.user_id)
        .or_else(|| intent.map(|intent| intent.user_id))
        .or(event.user_id);
    let Some(user_id) = owner else {
        return Ok(None);
    };
    Ok(departed(conn, user_id).await?.then_some(reference))
}

pub async fn record_provider_cancel(
    db: &DatabaseConnection,
    provider: &str,
    reference: &str,
) -> Result<(), DbErr> {
    let txn = db.begin().await?;
    let ended = Observation {
        status: Some(SubscriptionStatus::Canceled),
        ended: true,
        event_at: Some(chrono::Utc::now().timestamp()),
        period_end: None,
    };
    let state = observe(&txn, provider, SUBSCRIPTION, reference, ended).await?;
    project(&txn, &state).await?;
    txn.commit().await
}

async fn find_subscription<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    reference: &str,
) -> Result<Option<subscription::Model>, DbErr> {
    subscription::Entity::find()
        .filter(subscription::Column::Provider.eq(provider))
        .filter(subscription::Column::ProviderSubscriptionId.eq(reference))
        .one(conn)
        .await
}

async fn cancel_row<C: ConnectionTrait>(conn: &C, row: subscription::Model) -> Result<(), DbErr> {
    let mut active = row.into_active_model();
    active.status = Set(SubscriptionStatus::Canceled);
    active.cancel_at_period_end = Set(false);
    active.updated_at = Set(now());
    active.update(conn).await?;
    Ok(())
}

async fn project<C: ConnectionTrait>(conn: &C, state: &provider_state::Model) -> Result<(), DbErr> {
    let Some(row) = find_subscription(conn, &state.provider, &state.reference).await? else {
        return Ok(());
    };
    let status = if state.ended || account_erased(conn, row.user_id).await? {
        Some(SubscriptionStatus::Canceled)
    } else {
        state.status
    };
    let status = status.filter(|s| *s != row.status);
    let period_end = state
        .period_end
        .and_then(to_date)
        .filter(|new| row.current_period_end != Some(*new));
    if status.is_none() && period_end.is_none() {
        return Ok(());
    }

    let id = row.id;
    let mut active = row.into_active_model();
    if let Some(status) = status {
        active.status = Set(status);
        if status == SubscriptionStatus::Canceled {
            active.cancel_at_period_end = Set(false);
        }
    }
    if let Some(end) = period_end {
        active.current_period_end = Set(Some(end));
    }
    active.updated_at = Set(now());
    active.update(conn).await?;
    tracing::info!(subscription = id, status = ?status, "Subscription updated from webhook");
    Ok(())
}

fn product_matches(provider: &str, intent: &checkout_intent::Model, event: &ParsedWebhook) -> bool {
    if provider != "lemon_squeezy" {
        return true;
    }
    match (
        intent.product_ref.as_deref(),
        lemon_squeezy::purchased_variant(&event.data),
    ) {
        (Some(expected), Some(actual)) => expected == actual,
        _ => true,
    }
}

async fn find_intent<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    session_id: &str,
) -> Result<Option<checkout_intent::Model>, DbErr> {
    checkout_intent::Entity::find_by_id((provider.to_string(), session_id.to_string()))
        .one(conn)
        .await
}

async fn claim_intent<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    session_id: &str,
) -> Result<bool, DbErr> {
    let claimed = checkout_intent::Entity::update_many()
        .col_expr(
            checkout_intent::Column::ConsumedAt,
            Expr::value(chrono::Utc::now().timestamp()),
        )
        .filter(checkout_intent::Column::Provider.eq(provider))
        .filter(checkout_intent::Column::SessionId.eq(session_id))
        .filter(checkout_intent::Column::ConsumedAt.is_null())
        .exec(conn)
        .await?;
    Ok(claimed.rows_affected == 1)
}

async fn link_checkout<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    reference: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    let Some(session_id) = present(&event.checkout_session_id) else {
        return Ok(());
    };
    let Some(intent) = find_intent(conn, provider, session_id).await? else {
        return Ok(());
    };
    if intent.provider_subscription_id.is_some() || !product_matches(provider, &intent, event) {
        return Ok(());
    }
    let row_id = intent.subscription_id;
    let mut active = intent.into_active_model();
    active.provider_subscription_id = Set(Some(reference.to_string()));
    active.update(conn).await?;
    if let Some(row_id) = row_id {
        subscription::Entity::update_many()
            .col_expr(
                subscription::Column::ProviderSubscriptionId,
                Expr::value(reference),
            )
            .filter(subscription::Column::Id.eq(row_id))
            .filter(subscription::Column::ProviderSubscriptionId.is_null())
            .exec(conn)
            .await?;
    }
    Ok(())
}

async fn follow_subscription<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    reference: &str,
    event: &ParsedWebhook,
    seen: Observation,
) -> Result<provider_state::Model, DbErr> {
    let state = observe(conn, provider, SUBSCRIPTION, reference, seen).await?;
    link_checkout(conn, provider, reference, event).await?;
    project(conn, &state).await?;
    Ok(state)
}

fn scheduled_cancel(provider: &str, data: &serde_json::Value) -> Option<bool> {
    let path = match provider {
        "paypal" => {
            let status = data.pointer("/resource/status")?.as_str()?;
            return Some(status.eq_ignore_ascii_case("cancelled"));
        }
        "stripe" => "/data/object/cancel_at_period_end",
        "polar" => "/data/cancel_at_period_end",
        "lemon_squeezy" => "/data/attributes/cancelled",
        _ => return None,
    };
    data.pointer(path)?.as_bool()
}

async fn mark_scheduled_cancel<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    reference: &str,
    cancelling: bool,
) -> Result<(), DbErr> {
    subscription::Entity::update_many()
        .col_expr(
            subscription::Column::CancelAtPeriodEnd,
            Expr::value(cancelling),
        )
        .filter(subscription::Column::Provider.eq(provider))
        .filter(subscription::Column::ProviderSubscriptionId.eq(reference))
        .filter(subscription::Column::Status.ne(SubscriptionStatus::Canceled))
        .exec(conn)
        .await?;
    Ok(())
}

async fn apply_lifecycle(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    let Some(reference) = present(&event.subscription_id) else {
        return Ok(());
    };
    let ended = event.event_type == canonical::SUBSCRIPTION_DELETED;
    let status = if ended {
        Some(SubscriptionStatus::Canceled)
    } else {
        canonical_subscription_status(event.subscription_status.as_deref())
    };
    let seen = Observation {
        status,
        ended,
        event_at: event_time(provider, &event.data),
        period_end: event.current_period_end,
    };
    let event_at = seen.event_at;
    let txn = db.begin().await?;
    let state = follow_subscription(&txn, provider, reference, event, seen).await?;
    if let Some(cancelling) = scheduled_cancel(provider, &event.data) {
        if state.event_at == event_at {
            mark_scheduled_cancel(&txn, provider, reference, cancelling).await?;
        }
    }
    txn.commit().await
}

async fn grant_checkout(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    let Some(session_id) = present(&event.checkout_session_id)
        .or_else(|| present(&event.subscription_id))
        .or_else(|| present(&event.payment_id))
    else {
        tracing::warn!(
            provider,
            "completed checkout carries no id; refusing to grant"
        );
        return Ok(());
    };

    let txn = db.begin().await?;
    let first = claim_intent(&txn, provider, session_id).await?;
    let Some(intent) = find_intent(&txn, provider, session_id).await? else {
        tracing::warn!(
            session_id,
            provider,
            "paid checkout with no server-bound intent; nothing granted, review it at the \
             provider, a refund may be due (audit F#2/F#10)"
        );
        return Ok(());
    };
    if !product_matches(provider, &intent, event) {
        tracing::warn!(
            session_id,
            provider,
            "completed checkout is for another product; refusing to grant"
        );
        return Ok(());
    }

    if !first {
        if let Some(reference) = present(&event.subscription_id) {
            let known = intent.provider_subscription_id.as_deref();
            if intent.post_id.is_none() && known.is_none_or(|k| k == reference) {
                let mut seen = Observation::paid_checkout(provider, event);
                if let Some(payment_id) = intent.payment_id.as_deref() {
                    if payment_reversed(&txn, provider, payment_id).await? {
                        seen.status = Some(SubscriptionStatus::Canceled);
                    }
                }
                follow_subscription(&txn, provider, reference, event, seen).await?;
            }
        }
        return txn.commit().await;
    }

    if !paid_as_quoted(&intent, event) {
        txn.rollback().await?;
        return record_mispriced_payment(db, provider, event, &intent).await;
    }

    match intent.post_id {
        Some(post_id) => grant_post(&txn, provider, event, intent, post_id).await?,
        None => {
            if !grant_subscription(&txn, provider, event, intent).await? {
                return Ok(());
            }
        }
    }
    txn.commit().await
}

fn paid_as_quoted(intent: &checkout_intent::Model, event: &ParsedWebhook) -> bool {
    let Some(quoted) = intent.amount_cents else {
        return true;
    };
    let same_currency = intent
        .currency
        .as_deref()
        .zip(event.currency.as_deref())
        .is_some_and(|(asked, paid)| asked.eq_ignore_ascii_case(paid));
    event.amount_cents == Some(i64::from(quoted)) && same_currency
}

async fn record_mispriced_payment(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
    intent: &checkout_intent::Model,
) -> Result<(), DbErr> {
    tracing::error!(
        provider,
        user_id = intent.user_id,
        session_id = %intent.session_id,
        quoted = ?intent.amount_cents,
        quoted_currency = ?intent.currency,
        paid = ?event.amount_cents,
        paid_currency = ?event.currency,
        "payment does not match the quoted price; nothing granted, review it at the provider"
    );
    let Some(payment_id) = present(&event.payment_id) else {
        return Ok(());
    };
    let txn = db.begin().await?;
    if find_payment(&txn, provider, payment_id).await?.is_none() {
        let received = Received {
            user_id: intent.user_id,
            plan_id: intent.plan_id,
            amount_cents: event.amount_cents.unwrap_or(0) as i32,
            currency: event.currency.clone(),
            status: PaymentStatus::Completed,
            description: "Paid amount differs from the quoted price; nothing granted".into(),
        };
        insert_payment(&txn, provider, event, received).await?;
    }
    txn.commit().await
}

struct Received {
    user_id: i32,
    plan_id: Option<i32>,
    amount_cents: i32,
    currency: Option<String>,
    status: PaymentStatus,
    description: String,
}

async fn insert_payment<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
    received: Received,
) -> Result<i32, DbErr> {
    let erased = account_erased(conn, received.user_id).await?;
    let row = payment::ActiveModel {
        user_id: Set(received.user_id),
        subscription_id: Set(None),
        plan_id: Set(received.plan_id),
        provider: Set(provider.to_string()),
        provider_payment_id: Set(event.payment_id.clone()),
        amount_cents: Set(received.amount_cents),
        currency: Set(received.currency.unwrap_or_else(|| NO_CURRENCY.to_string())),
        status: Set(received.status),
        description: Set(Some(received.description)),
        metadata: Set((!erased).then(|| event.data.clone())),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(conn)
    .await?;
    Ok(row.id)
}

async fn checkout_payment<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
    intent: &checkout_intent::Model,
    reversed: bool,
) -> Result<i32, DbErr> {
    if let Some(payment_id) = present(&event.payment_id) {
        if let Some(row) = find_payment(conn, provider, payment_id).await? {
            return Ok(row.id);
        }
    }
    let status = if reversed {
        PaymentStatus::Refunded
    } else {
        PaymentStatus::Completed
    };
    let received = Received {
        user_id: intent.user_id,
        plan_id: intent.plan_id,
        amount_cents: intent
            .amount_cents
            .or_else(|| event.amount_cents.map(|c| c as i32))
            .unwrap_or(0),
        currency: intent.currency.clone().or_else(|| event.currency.clone()),
        status,
        description: format!("Checkout payment via {provider}"),
    };
    insert_payment(conn, provider, event, received).await
}

async fn grant_post<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
    intent: checkout_intent::Model,
    post_id: i32,
) -> Result<(), DbErr> {
    let user_id = intent.user_id;
    let payment_id = present(&event.payment_id);
    let reversed = match payment_id {
        Some(payment_id) => payment_reversed(conn, provider, payment_id).await?,
        None => false,
    };
    let paid = checkout_payment(conn, provider, event, &intent, reversed).await?;

    if account_erased(conn, user_id).await? {
        tracing::error!(
            provider,
            "post paid for an erased account; nothing granted, a refund may be due"
        );
    } else if !reversed {
        grant_purchase(conn, provider, &intent, post_id, paid).await?;
    }

    let mut active = intent.into_active_model();
    active.payment_id = Set(payment_id.map(String::from));
    active.update(conn).await?;
    Ok(())
}

async fn grant_purchase<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    intent: &checkout_intent::Model,
    post_id: i32,
    paid: i32,
) -> Result<(), DbErr> {
    let user_id = intent.user_id;
    let rows = post_purchase::Entity::find()
        .filter(post_purchase::Column::UserId.eq(user_id))
        .filter(post_purchase::Column::PostId.eq(post_id))
        .all(conn)
        .await?;
    if rows.iter().any(|row| row.refunded_at.is_none()) {
        tracing::warn!(
            user_id,
            post_id,
            provider,
            "post already owned was paid again; a refund may be due"
        );
        return Ok(());
    }
    let mut active: post_purchase::model::ActiveModel = match rows.into_iter().next() {
        Some(refunded) => refunded.into_active_model(),
        None => Default::default(),
    };
    active.user_id = Set(user_id);
    active.post_id = Set(post_id);
    active.payment_id = Set(Some(paid));
    active.provider = Set(provider.to_string());
    active.amount_cents = Set(intent.amount_cents.unwrap_or(0));
    active.currency = Set(intent
        .currency
        .clone()
        .unwrap_or_else(|| NO_CURRENCY.to_string()));
    active.created_at = Set(now());
    active.refunded_at = Set(None);
    active.save(conn).await?;
    tracing::info!(
        user_id,
        post_id,
        "Post purchase granted from verified webhook"
    );
    Ok(())
}

async fn one_off_time_left<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    user_id: i32,
    plan_id: i32,
) -> Result<Option<chrono::DateTime<chrono::FixedOffset>>, DbErr> {
    let rows = subscription::Entity::find()
        .filter(subscription::Column::UserId.eq(user_id))
        .filter(subscription::Column::PlanId.eq(plan_id))
        .filter(subscription::Column::Provider.eq(provider))
        .filter(subscription::Column::ProviderSubscriptionId.is_null())
        .filter(subscription::Column::Status.eq(SubscriptionStatus::Active))
        .all(conn)
        .await?;
    Ok(rows.iter().filter_map(|row| row.current_period_end).max())
}

// why: one-off checkouts carry no period end and the paywall denies a row without one.
async fn plan_period_end<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
    user_id: i32,
    plan_id: i32,
    quoted: Option<plan::PlanInterval>,
    one_off: bool,
) -> Result<Option<chrono::DateTime<chrono::FixedOffset>>, DbErr> {
    let Some(plan) = plan::Entity::find_by_id(plan_id).one(conn).await? else {
        return Ok(None);
    };
    let months = match quoted.unwrap_or(plan.interval) {
        plan::PlanInterval::Monthly => 1,
        plan::PlanInterval::Yearly => 12,
    };
    let paid_at = event_time(provider, &event.data)
        .and_then(to_date)
        .map_or_else(now, |at| at.min(now()));
    let mut start = paid_at;
    if one_off {
        if let Some(end) = one_off_time_left(conn, provider, user_id, plan_id).await? {
            start = start.max(end);
        }
    }
    Ok(start.checked_add_months(Months::new(months)))
}

async fn grant_subscription<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    event: &ParsedWebhook,
    intent: checkout_intent::Model,
) -> Result<bool, DbErr> {
    let user_id = intent.user_id;
    let Some(plan_id) = intent.plan_id else {
        tracing::error!(
            user_id,
            "completed subscription checkout with no server-bound plan_id; \
             refusing to grant a guessed plan (audit F#3)"
        );
        return Ok(false);
    };
    let payment_id = present(&event.payment_id);
    let reference = present(&event.subscription_id)
        .map(String::from)
        .or_else(|| intent.provider_subscription_id.clone());

    let mut status = SubscriptionStatus::Active;
    let mut period_end = event.current_period_end;
    let mut row_id = None;
    if let Some(reference) = reference.as_deref() {
        let seen = Observation::paid_checkout(provider, event);
        let state = observe(conn, provider, SUBSCRIPTION, reference, seen).await?;
        status = if state.ended {
            SubscriptionStatus::Canceled
        } else {
            state.status.unwrap_or(SubscriptionStatus::Active)
        };
        period_end = state.period_end;
        if let Some(row) = find_subscription(conn, provider, reference).await? {
            row_id = Some(row.id);
            project(conn, &state).await?;
        }
    }
    let mut reversed = false;
    if let Some(payment_id) = payment_id {
        reversed = payment_reversed(conn, provider, payment_id).await?;
    }
    let erased = account_erased(conn, user_id).await?;
    if erased {
        tracing::error!(
            provider,
            "plan paid for an erased account; nothing granted, a refund may be due"
        );
    }
    if reversed || erased {
        status = SubscriptionStatus::Canceled;
    }

    if row_id.is_none() {
        let one_off = reference.is_none();
        let ends = match period_end.and_then(to_date) {
            Some(end) => Some(end),
            None => {
                let quoted = intent.interval;
                plan_period_end(conn, provider, event, user_id, plan_id, quoted, one_off).await?
            }
        };
        let renews = !one_off || !matches!(provider, "revolut" | "airwallex" | "mercado_pago");
        if !renews && reference.is_none() {
            checkout_payment(conn, provider, event, &intent, reversed).await?;
        }
        let customer_id = Some(event.customer_id.clone()).filter(|c| !c.is_empty() && !erased);
        let row = subscription::ActiveModel {
            user_id: Set(user_id),
            plan_id: Set(plan_id),
            provider: Set(provider.to_string()),
            provider_customer_id: Set(customer_id),
            provider_subscription_id: Set(reference.clone()),
            status: Set(status),
            current_period_start: Set(Some(now())),
            current_period_end: Set(ends),
            cancel_at_period_end: Set(!renews),
            trial_ends_at: Set(None),
            metadata: Set((!erased).then(|| event.data.clone())),
            created_at: Set(now()),
            updated_at: Set(now()),
            ..Default::default()
        }
        .insert(conn)
        .await?;
        row_id = Some(row.id);
        tracing::info!(user_id, status = ?status, "Subscription created from checkout");
    }

    let mut active = intent.into_active_model();
    active.subscription_id = Set(row_id);
    active.provider_subscription_id = Set(reference);
    active.payment_id = Set(payment_id.map(String::from));
    active.update(conn).await?;
    Ok(true)
}

async fn find_payment<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    payment_id: &str,
) -> Result<Option<payment::Model>, DbErr> {
    payment::Entity::find()
        .filter(payment::Column::Provider.eq(provider))
        .filter(payment::Column::ProviderPaymentId.eq(payment_id))
        .one(conn)
        .await
}

async fn record_invoice_payment(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    let reference = present(&event.subscription_id);
    let txn = db.begin().await?;
    let state = match reference {
        Some(reference) => {
            let seen = Observation {
                period_end: event.current_period_end,
                ..Observation::default()
            };
            Some(observe(&txn, provider, SUBSCRIPTION, reference, seen).await?)
        }
        None => None,
    };

    let recorded = match present(&event.payment_id) {
        Some(payment_id) => find_payment(&txn, provider, payment_id).await?.is_some(),
        None => false,
    };
    if !recorded {
        let mut user_id = event.user_id.unwrap_or(0);
        if let (0, Some(reference)) = (user_id, reference) {
            if let Some(owner) = find_subscription(&txn, provider, reference).await? {
                user_id = owner.user_id;
            }
        }
        let amount = event.amount_cents.unwrap_or(0) as i32;
        let received = Received {
            user_id,
            plan_id: None,
            amount_cents: amount,
            currency: event.currency.clone(),
            status: PaymentStatus::Completed,
            description: format!("Invoice payment: {}", event.event_type),
        };
        insert_payment(&txn, provider, event, received).await?;
        tracing::info!(user_id, amount, "Payment recorded from invoice webhook");
    }

    if let Some(state) = &state {
        project(&txn, state).await?;
    }
    txn.commit().await
}

fn intent_session_id(event: &ParsedWebhook) -> Option<&str> {
    present(&event.checkout_session_id)
        .or_else(|| present(&event.payment_id))
        .or_else(|| present(&event.subscription_id))
}

async fn record_one_off_payment(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    if provider == "mercado_pago" && event.event_type == canonical::PAYMENT_PENDING {
        return Ok(());
    }
    let Some(session_id) = intent_session_id(event) else {
        tracing::warn!(
            provider,
            "payment event carries no id; refusing to record it"
        );
        return Ok(());
    };

    let txn = db.begin().await?;
    let first = claim_intent(&txn, provider, session_id).await?;
    let intent = find_intent(&txn, provider, session_id).await?;
    let Some(intent) = intent.filter(|_| first) else {
        tracing::warn!(
            session_id,
            provider,
            "{} with no resolvable server-bound intent; refusing to record payment \
             (audit V-MED-12)",
            event.event_type,
        );
        return Ok(());
    };

    let recorded = match present(&event.payment_id) {
        Some(payment_id) => find_payment(&txn, provider, payment_id).await?.is_some(),
        None => false,
    };
    if !recorded {
        let status = if event.event_type == canonical::PAYMENT_CONFIRMED {
            PaymentStatus::Completed
        } else {
            PaymentStatus::Pending
        };
        let amount_cents = intent
            .amount_cents
            .or_else(|| event.amount_cents.map(|c| c as i32))
            .unwrap_or(0);
        let currency = intent
            .currency
            .clone()
            .or_else(|| event.currency.clone())
            .unwrap_or_else(|| NO_CURRENCY.to_string());
        let received = Received {
            user_id: intent.user_id,
            plan_id: intent.plan_id,
            amount_cents,
            currency: Some(currency.clone()),
            status,
            description: format!("Payment via {provider}: {amount_cents} {currency}"),
        };
        insert_payment(&txn, provider, event, received).await?;
        tracing::info!(
            user_id = intent.user_id,
            amount_cents,
            provider,
            status = %event.event_type,
            "Payment recorded from webhook (server-bound intent)"
        );
    }
    txn.commit().await
}

fn refund_post_target(event: &ParsedWebhook) -> Option<(i32, i32)> {
    let user_id = event.user_id?;
    let post_id = event.data["data"]["object"]["metadata"]["post_id"]
        .as_str()
        .and_then(|s| s.parse().ok())?;
    Some((user_id, post_id))
}

async fn revoke_post<C: ConnectionTrait>(
    conn: &C,
    provider: &str,
    user_id: i32,
    post_id: i32,
    payment_id: Option<&str>,
) -> Result<(), DbErr> {
    let Some(purchase) = post_purchase::Entity::find()
        .filter(post_purchase::Column::UserId.eq(user_id))
        .filter(post_purchase::Column::PostId.eq(post_id))
        .filter(post_purchase::Column::Provider.eq(provider))
        .filter(post_purchase::Column::RefundedAt.is_null())
        .one(conn)
        .await?
    else {
        return Ok(());
    };
    if let Some(refunded) = payment_id {
        let paid = find_payment(conn, provider, refunded).await?;
        // why: a replayed refund of an earlier payment must not take away a later purchase.
        if paid.is_some_and(|row| Some(row.id) != purchase.payment_id) {
            return Ok(());
        }
    }
    let removed = post_purchase::Entity::update_many()
        .col_expr(post_purchase::Column::RefundedAt, Expr::value(now()))
        .filter(post_purchase::Column::Id.eq(purchase.id))
        .filter(post_purchase::Column::RefundedAt.is_null())
        .exec(conn)
        .await?;
    if removed.rows_affected > 0 {
        tracing::warn!(
            user_id,
            post_id,
            provider,
            "Refund/dispute revoked a post purchase"
        );
    }
    Ok(())
}

async fn revoke(
    db: &DatabaseConnection,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<(), DbErr> {
    let payment_id = present(&event.payment_id);
    let reference = present(&event.subscription_id);
    let canceled = || Observation {
        status: Some(SubscriptionStatus::Canceled),
        event_at: event_time(provider, &event.data),
        ..Observation::default()
    };

    let txn = db.begin().await?;
    if let Some(payment_id) = payment_id {
        let reversed = Observation {
            ended: true,
            ..Observation::default()
        };
        observe(&txn, provider, PAYMENT, payment_id, reversed).await?;
    }
    if let Some(reference) = reference {
        let state = observe(&txn, provider, SUBSCRIPTION, reference, canceled()).await?;
        project(&txn, &state).await?;
    }
    if let Some((user_id, post_id)) = refund_post_target(event) {
        revoke_post(&txn, provider, user_id, post_id, payment_id).await?;
    }

    if let Some(payment_id) = payment_id {
        if let Some(row) = find_payment(&txn, provider, payment_id).await? {
            let mut active = row.into_active_model();
            active.status = Set(PaymentStatus::Refunded);
            active.updated_at = Set(now());
            active.update(&txn).await?;
            tracing::warn!(
                payment_id,
                provider,
                "Payment flagged refunded from webhook"
            );
        }

        let granted = checkout_intent::Entity::find()
            .filter(checkout_intent::Column::Provider.eq(provider))
            .filter(checkout_intent::Column::PaymentId.eq(payment_id))
            .all(&txn)
            .await?;
        for intent in granted {
            if let Some(post_id) = intent.post_id {
                revoke_post(&txn, provider, intent.user_id, post_id, Some(payment_id)).await?;
            } else if let Some(reference) = intent.provider_subscription_id.as_deref() {
                let state = observe(&txn, provider, SUBSCRIPTION, reference, canceled()).await?;
                project(&txn, &state).await?;
            } else if let Some(row_id) = intent.subscription_id {
                if let Some(row) = subscription::Entity::find_by_id(row_id).one(&txn).await? {
                    cancel_row(&txn, row).await?;
                }
            }
        }
    }
    txn.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::billing::provider::{BillingProvider, WebhookEvent};
    use crate::services::billing::stripe::StripeProvider;

    fn event(event_type: &str) -> ParsedWebhook {
        ParsedWebhook {
            event_type: event_type.to_string(),
            customer_id: String::new(),
            subscription_id: None,
            payment_id: None,
            current_period_end: None,
            checkout_session_id: None,
            subscription_status: None,
            user_id: None,
            amount_cents: None,
            currency: None,
            data: serde_json::json!({}),
        }
    }

    #[test]
    fn payment_confirmed_with_memo_but_no_intent_is_refused() {
        let mut confirmed = event(canonical::PAYMENT_CONFIRMED);
        confirmed.data = serde_json::json!({ "memo": "rux-1337-deadbeef-uuid" });
        assert_eq!(
            intent_session_id(&confirmed),
            None,
            "a memo-only event must not resolve to an intent key"
        );
    }

    #[test]
    fn payment_confirmed_with_intent_key_resolves_to_it() {
        let mut confirmed = event(canonical::PAYMENT_CONFIRMED);
        confirmed.checkout_session_id = Some("cs_live_abc123".to_string());
        confirmed.payment_id = Some("pay_456".to_string());
        confirmed.subscription_id = Some("sub_789".to_string());
        assert_eq!(intent_session_id(&confirmed), Some("cs_live_abc123"));

        confirmed.checkout_session_id = Some(String::new());
        assert_eq!(intent_session_id(&confirmed), Some("pay_456"));

        confirmed.payment_id = None;
        assert_eq!(intent_session_id(&confirmed), Some("sub_789"));
    }

    #[tokio::test]
    async fn stripe_refund_webhook_is_detected_and_yields_revocation_targets() {
        let secret = "whsec_refund".to_string();
        let provider = StripeProvider::new("sk_test".into(), secret.clone());
        let body = br#"{"type":"charge.refunded","data":{"object":{"id":"ch_1","payment_intent":"pi_r1","metadata":{"user_id":"42","post_id":"7"}}}}"#;
        let now = chrono::Utc::now().timestamp();
        let ts_str = now.to_string();
        let mut signed = Vec::with_capacity(ts_str.len() + 1 + body.len());
        signed.extend_from_slice(ts_str.as_bytes());
        signed.push(b'.');
        signed.extend_from_slice(body);
        let v1 =
            crate::services::billing::webhook_util::hmac_sha256_hex(secret.as_bytes(), &signed);

        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "Stripe-Signature",
            format!("t={now},v1={v1}").parse().unwrap(),
        );
        let parsed = provider
            .verify_webhook(WebhookEvent {
                provider: "stripe".into(),
                payload: body.to_vec(),
                headers,
                query: None,
            })
            .await
            .expect("genuine refund webhook must verify");

        assert!(is_refund_or_dispute_event(&parsed));
        assert_eq!(parsed.payment_id.as_deref(), Some("pi_r1"));
        assert_eq!(refund_post_target(&parsed), Some((42, 7)));
    }

    #[test]
    fn refund_without_metadata_targets_no_post_entitlement() {
        let mut refunded = event("PAYMENT.SALE.REFUNDED");
        refunded.data = serde_json::json!({ "resource": { "billing_agreement_id": "I-SUB1" } });
        assert!(is_refund_or_dispute_event(&refunded));
        assert_eq!(refund_post_target(&refunded), None);
    }

    #[test]
    fn paddle_refund_adjustment_dispatches_to_revocation() {
        let mut adjustment = event("adjustment.created");
        adjustment.data = serde_json::json!({ "data": { "action": "refund" } });
        assert!(is_refund_or_dispute_event(&adjustment));

        adjustment.data = serde_json::json!({ "data": { "action": "credit" } });
        assert!(!is_refund_or_dispute_event(&adjustment));
    }
}
