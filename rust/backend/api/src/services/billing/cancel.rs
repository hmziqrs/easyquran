use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter};

use ruxlog_types::enums::SubscriptionStatus;

use crate::db::sea_models::subscription;

use super::ledger;
use super::provider::{canonical_subscription_status, BillingError, ParsedWebhook};
use super::router::BillingRouter;

#[derive(Debug)]
pub struct CancelFailure {
    pub subscription_id: i32,
    pub provider: String,
    pub provider_subscription_id: String,
    pub error: String,
}

enum AtProvider {
    Ended,
    Ending,
    Live,
}

async fn state_at_provider(router: &BillingRouter, provider: &str, reference: &str) -> AtProvider {
    let Ok(info) = router
        .get_subscription_for_provider(provider, reference)
        .await
    else {
        return AtProvider::Live;
    };
    match canonical_subscription_status(Some(&info.status)) {
        Some(SubscriptionStatus::Canceled | SubscriptionStatus::Expired) => AtProvider::Ended,
        _ if info.cancel_at_period_end => AtProvider::Ending,
        _ => AtProvider::Live,
    }
}

pub async fn cancel_at_provider(
    router: &BillingRouter,
    provider: &str,
    reference: &str,
    immediately: bool,
) -> Result<bool, BillingError> {
    let Err(error) = router
        .cancel_subscription_for_provider(provider, reference, immediately)
        .await
    else {
        return Ok(immediately);
    };
    tracing::warn!(provider, "Failed to cancel subscription at provider");
    match state_at_provider(router, provider, reference).await {
        AtProvider::Ended => Ok(true),
        AtProvider::Ending => Ok(immediately),
        AtProvider::Live => Err(error),
    }
}

// why: false makes the webhook fail so the provider delivers it again.
pub async fn cancel_for_departed_account(
    db: &DatabaseConnection,
    router: &BillingRouter,
    provider: &str,
    event: &ParsedWebhook,
) -> Result<bool, DbErr> {
    let Some(reference) = ledger::departed_subscription(db, provider, event).await? else {
        return Ok(true);
    };
    if cancel_at_provider(router, provider, &reference, true)
        .await
        .is_err()
    {
        tracing::error!(
            provider,
            subscription = %reference,
            "a subscription of an erased account is still live at the provider and will be \
             retried; a refund may be due"
        );
        return Ok(false);
    }
    ledger::record_provider_cancel(db, provider, &reference).await?;
    tracing::error!(
        provider,
        subscription = %reference,
        "cancelled a subscription of an erased account; a refund may be due, none was made"
    );
    Ok(true)
}

pub async fn cancel_live_subscriptions(
    db: &DatabaseConnection,
    router: &BillingRouter,
    user_id: i32,
) -> Result<Vec<CancelFailure>, DbErr> {
    let rows = subscription::Entity::find()
        .filter(subscription::Column::UserId.eq(user_id))
        .filter(subscription::Column::ProviderSubscriptionId.is_not_null())
        .all(db)
        .await?;

    let mut failed = Vec::new();
    for row in rows {
        let reference = row.provider_subscription_id.clone().unwrap_or_default();
        if reference.is_empty() || ledger::ended_at_provider(db, &row.provider, &reference).await? {
            continue;
        }
        match cancel_at_provider(router, &row.provider, &reference, true).await {
            Ok(immediately) => ledger::record_admin_cancel(db, row, immediately).await?,
            Err(error) => failed.push(CancelFailure {
                subscription_id: row.id,
                provider: row.provider,
                provider_subscription_id: reference,
                error: error.to_string(),
            }),
        }
    }
    Ok(failed)
}
