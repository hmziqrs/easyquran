use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use ruxlog_types::enums::SubscriptionStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckoutSession {
    pub session_id: String,
    pub checkout_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionInfo {
    pub provider_subscription_id: String,
    pub status: String,
    pub current_period_end: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub cancel_at_period_end: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRecord {
    pub provider_payment_id: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct PlanCharge {
    pub slug: String,
    pub price_cents: i32,
    pub currency: String,
}

// why: price_cents has no agreed meaning for a currency that does not divide into hundredths.
const NOT_IN_HUNDREDTHS: &[&str] = &[
    "BHD", "BIF", "CLF", "CLP", "DJF", "GNF", "IQD", "ISK", "JOD", "JPY", "KMF", "KRW", "KWD",
    "LYD", "OMR", "PYG", "RWF", "TND", "UGX", "UYI", "UYW", "VND", "VUV", "XAF", "XOF", "XPF",
];

impl PlanCharge {
    pub fn checked_currency(
        &self,
        provider: &str,
        accepted: &[String],
    ) -> Result<String, BillingError> {
        let slug = &self.slug;
        if self.price_cents <= 0 {
            return Err(BillingError::Config(format!("plan '{slug}' has no price")));
        }
        let currency = self.currency.trim().to_ascii_uppercase();
        if !accepted.contains(&currency) || NOT_IN_HUNDREDTHS.contains(&currency.as_str()) {
            return Err(BillingError::Config(format!(
                "{provider} is not configured to charge '{currency}' for plan '{slug}'"
            )));
        }
        Ok(currency)
    }

    pub fn major_units(&self) -> f64 {
        f64::from(self.price_cents) / 100.0
    }
}

pub fn accepted_currencies(variable: &str, default: &str) -> Vec<String> {
    std::env::var(variable)
        .ok()
        .filter(|list| !list.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
        .split(',')
        .map(|code| code.trim().to_ascii_uppercase())
        .filter(|code| !code.is_empty())
        .collect()
}

pub fn major_to_cents(major: f64) -> i64 {
    (major * 100.0).round() as i64
}

pub use rux_provider_core::WebhookEvent;

pub mod canonical {
    pub const CHECKOUT_COMPLETED: &str = "checkout.session.completed";
    pub const SUBSCRIPTION_UPDATED: &str = "customer.subscription.updated";
    pub const SUBSCRIPTION_DELETED: &str = "customer.subscription.deleted";
    pub const PAYMENT_SUCCEEDED: &str = "invoice.payment_succeeded";
    pub const PAYMENT_CONFIRMED: &str = "payment.confirmed";
    pub const PAYMENT_PENDING: &str = "payment.pending";
}

pub fn is_refund_or_dispute_event_type(event_type: &str) -> bool {
    matches!(
        event_type,
        "charge.refunded"
            | "charge.dispute.created"
            | "refund.created"
            | "refund.updated"
            | "order_refunded"
            | "order.refunded"
            | "payment.refunded"
            | "payment.charged_back"
            | "adjustment.created"
            | "adjustment.updated"
            | "PAYMENT.SALE.REFUNDED"
            | "PAYMENT.CAPTURE.REFUNDED"
            | "PAYMENT.SALE.REVERSED"
    )
}

pub fn is_refund_or_dispute_event(event: &ParsedWebhook) -> bool {
    match event.event_type.as_str() {
        "adjustment.created" | "adjustment.updated" => matches!(
            event.data["data"]["action"].as_str(),
            Some("refund") | Some("chargeback")
        ),
        other => is_refund_or_dispute_event_type(other),
    }
}

pub fn canonical_subscription_status(raw: Option<&str>) -> Option<SubscriptionStatus> {
    let s = raw?.trim().to_ascii_lowercase();
    Some(match s.as_str() {
        "active"
        | "activated"
        | "subscription_active"
        | "incomplete_active"
        | "running"
        | "authorized" => SubscriptionStatus::Active,
        "trialing" | "trialling" | "trial" | "in_trial" | "pending_trial" | "on_trial" => {
            SubscriptionStatus::Trialing
        }
        "past_due" | "pastdue" | "unpaid" | "problem" | "suspended" | "paused" | "on_hold"
        | "incomplete" => SubscriptionStatus::PastDue,
        "canceled" | "cancelled" | "subscription_cancelled" | "revoked" => {
            SubscriptionStatus::Canceled
        }
        "expired" | "halted" | "failed" | "completed" | "ended" => SubscriptionStatus::Expired,
        _ => return None,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWebhook {
    pub event_type: String,
    pub customer_id: String,
    pub subscription_id: Option<String>,
    pub payment_id: Option<String>,
    pub current_period_end: Option<i64>,
    pub checkout_session_id: Option<String>,
    pub subscription_status: Option<String>,
    pub user_id: Option<i32>,
    pub amount_cents: Option<i64>,
    pub currency: Option<String>,
    pub data: serde_json::Value,
}

pub fn period_end_to_unix(value: Option<&serde_json::Value>) -> Option<i64> {
    let v = value?;
    if let Some(n) = v.as_i64() {
        return Some(if n > 1_000_000_000_000 { n / 1000 } else { n });
    }
    if let Some(s) = v.as_str() {
        let trimmed = s.trim();
        if let Ok(n) = trimmed.parse::<i64>() {
            return Some(if n > 1_000_000_000_000 { n / 1000 } else { n });
        }
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
            return Some(dt.timestamp());
        }
        // why: Airwallex writes the offset as +0000, which RFC 3339 does not allow.
        if let Ok(dt) = chrono::DateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%.f%z") {
            return Some(dt.timestamp());
        }
    }
    None
}

pub fn event_time(provider: &str, data: &serde_json::Value) -> Option<i64> {
    let paths: &[&str] = match provider {
        "stripe" => &["/created"],
        "lemon_squeezy" => &["/data/attributes/updated_at"],
        "paddle" => &["/occurred_at"],
        "polar" => &["/data/modified_at", "/data/created_at"],
        "paypal" => &["/create_time"],
        "razorpay" | "airwallex" => &["/created_at"],
        "mercado_pago" => &["/data/date_last_updated", "/data/last_modified"],
        _ => &[],
    };
    paths
        .iter()
        .find_map(|path| period_end_to_unix(data.pointer(path)))
}

#[async_trait]
pub trait BillingProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;

    async fn create_checkout(
        &self,
        plan: &PlanCharge,
        customer_email: &str,
        user_id: i32,
        success_url: &str,
        cancel_url: &str,
    ) -> Result<CheckoutSession, BillingError>;

    fn charges_stored_price(&self) -> bool {
        false
    }

    #[allow(clippy::too_many_arguments)]
    async fn create_post_checkout(
        &self,
        _post_id: i32,
        _amount_cents: i32,
        _currency: &str,
        _customer_email: &str,
        _user_id: i32,
        _success_url: &str,
        _cancel_url: &str,
    ) -> Result<CheckoutSession, BillingError> {
        Err(BillingError::Config(format!(
            "per-post checkout not supported by provider '{}'",
            self.provider_name()
        )))
    }

    async fn cancel_subscription(
        &self,
        provider_subscription_id: &str,
        immediately: bool,
    ) -> Result<(), BillingError>;

    async fn get_subscription(
        &self,
        provider_subscription_id: &str,
    ) -> Result<SubscriptionInfo, BillingError>;

    async fn verify_webhook(&self, event: WebhookEvent) -> Result<ParsedWebhook, BillingError>;

    async fn create_portal_session(
        &self,
        provider_customer_id: &str,
        return_url: &str,
    ) -> Result<String, BillingError>;
}

impl rux_provider_core::Provider for dyn BillingProvider {}

#[derive(Debug, thiserror::Error)]
pub enum BillingError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Provider API error: {0}")]
    ProviderApi(String),

    #[error("Webhook verification failed: {0}")]
    WebhookVerification(String),

    #[error("Subscription not found: {0}")]
    SubscriptionNotFound(String),

    #[error("Payment failed: {0}")]
    PaymentFailed(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("{0}")]
    Other(String),
}

impl From<rux_provider_core::FrameworkError> for BillingError {
    fn from(err: rux_provider_core::FrameworkError) -> Self {
        match err {
            rux_provider_core::FrameworkError::ProviderNotRegistered(name) => {
                BillingError::Config(format!("Provider '{}' not initialized", name))
            }
            rux_provider_core::FrameworkError::Config(msg) => BillingError::Config(msg),
            rux_provider_core::FrameworkError::ProviderApi(msg) => BillingError::ProviderApi(msg),
            rux_provider_core::FrameworkError::Other(msg) => BillingError::Other(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        canonical_subscription_status, is_refund_or_dispute_event_type, period_end_to_unix,
        SubscriptionStatus,
    };
    use serde_json::json;

    #[test]
    fn refund_dispute_event_types_are_detected_across_providers() {
        for raw in [
            "charge.refunded",
            "charge.dispute.created",
            "refund.created",
            "refund.updated",
            "order_refunded",
            "order.refunded",
            "payment.refunded",
            "payment.charged_back",
            "adjustment.created",
            "adjustment.updated",
            "PAYMENT.SALE.REFUNDED",
            "PAYMENT.CAPTURE.REFUNDED",
            "PAYMENT.SALE.REVERSED",
        ] {
            assert!(is_refund_or_dispute_event_type(raw), "raw={raw}");
        }
    }

    #[test]
    fn paddle_adjustment_events_revoke_only_for_refund_or_chargeback_action() {
        let adjustment_event = |action: &str| super::ParsedWebhook {
            event_type: "adjustment.created".to_string(),
            customer_id: String::new(),
            subscription_id: None,
            payment_id: None,
            current_period_end: None,
            checkout_session_id: None,
            subscription_status: None,
            user_id: None,
            amount_cents: None,
            currency: None,
            data: serde_json::json!({ "data": { "action": action } }),
        };

        for action in ["refund", "chargeback"] {
            let event = adjustment_event(action);
            assert!(
                super::is_refund_or_dispute_event(&event),
                "action={action} must revoke"
            );
        }

        let credit = adjustment_event("credit");
        assert!(
            !super::is_refund_or_dispute_event(&credit),
            "a credit adjustment must not revoke an entitlement"
        );
    }

    #[test]
    fn mercado_pago_refund_status_event_types_revoke() {
        for raw in ["payment.refunded", "payment.charged_back"] {
            let event = super::ParsedWebhook {
                event_type: raw.to_string(),
                customer_id: String::new(),
                subscription_id: None,
                payment_id: Some("pay_1".to_string()),
                current_period_end: None,
                checkout_session_id: None,
                subscription_status: None,
                user_id: None,
                amount_cents: None,
                currency: None,
                data: serde_json::json!({}),
            };
            assert!(super::is_refund_or_dispute_event(&event), "raw={raw}");
        }
    }

    #[test]
    fn non_refund_event_types_are_not_flagged() {
        for raw in [
            "checkout.session.completed",
            "customer.subscription.deleted",
            "invoice.payment_succeeded",
            "payment.confirmed",
            "PAYMENT.SALE.COMPLETED",
            "order_created",
        ] {
            assert!(!is_refund_or_dispute_event_type(raw), "raw={raw}");
        }
    }

    #[test]
    fn period_end_handles_epoch_seconds_int() {
        assert_eq!(
            period_end_to_unix(Some(&json!(1_700_000_000))),
            Some(1_700_000_000)
        );
    }

    #[test]
    fn period_end_normalizes_milliseconds_int() {
        assert_eq!(
            period_end_to_unix(Some(&json!(1_700_000_000_000i64))),
            Some(1_700_000_000)
        );
    }

    #[test]
    fn period_end_handles_epoch_string() {
        assert_eq!(
            period_end_to_unix(Some(&json!("1700000000"))),
            Some(1_700_000_000)
        );
    }

    #[test]
    fn period_end_handles_rfc3339_string() {
        let v = json!("2023-11-14T22:13:20Z");
        assert_eq!(period_end_to_unix(Some(&v)), Some(1_700_000_000));
    }

    #[test]
    fn period_end_none_for_garbage_or_missing() {
        assert_eq!(period_end_to_unix(None), None);
        assert_eq!(period_end_to_unix(Some(&json!("not-a-date"))), None);
        assert_eq!(period_end_to_unix(Some(&json!(null))), None);
    }

    #[test]
    fn canonical_status_folds_active_vocabulary() {
        for raw in [
            "active",
            "ACTIVE",
            "activated",
            "subscription_active",
            "incomplete_active",
            "running",
            "authorized",
        ] {
            assert_eq!(
                canonical_subscription_status(Some(raw)),
                Some(SubscriptionStatus::Active),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn canonical_status_folds_trialing_vocabulary() {
        for raw in [
            "trialing",
            "trialling",
            "trial",
            "in_trial",
            "pending_trial",
            "on_trial",
        ] {
            assert_eq!(
                canonical_subscription_status(Some(raw)),
                Some(SubscriptionStatus::Trialing),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn canonical_status_folds_past_due_vocabulary() {
        for raw in [
            "past_due",
            "pastdue",
            "unpaid",
            "problem",
            "suspended",
            "paused",
            "on_hold",
            "incomplete",
        ] {
            assert_eq!(
                canonical_subscription_status(Some(raw)),
                Some(SubscriptionStatus::PastDue),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn canonical_status_folds_canceled_vocabulary() {
        for raw in ["canceled", "cancelled", "subscription_cancelled", "revoked"] {
            assert_eq!(
                canonical_subscription_status(Some(raw)),
                Some(SubscriptionStatus::Canceled),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn canonical_status_folds_expired_vocabulary() {
        for raw in ["expired", "halted", "failed", "completed", "ended"] {
            assert_eq!(
                canonical_subscription_status(Some(raw)),
                Some(SubscriptionStatus::Expired),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn canonical_status_none_for_unrecognized_or_missing() {
        assert_eq!(canonical_subscription_status(Some("authenticated")), None);
        assert_eq!(canonical_subscription_status(Some("nonsense")), None);
        assert_eq!(canonical_subscription_status(None), None);
    }
}
