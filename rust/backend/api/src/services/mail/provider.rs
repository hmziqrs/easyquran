use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct OutboundEmail {
    pub to: String,
    pub subject: String,
    pub html: Option<String>,
    pub text: Option<String>,
    pub template: Option<&'static str>,
    pub list_unsubscribe: Option<String>,
}

pub const TEMPLATE_VERIFICATION: &str = "verification";
pub const TEMPLATE_PASSWORD_RESET: &str = "password_reset";
pub const TEMPLATE_NEWSLETTER: &str = "newsletter";
pub const TEMPLATE_NEWSLETTER_CONFIRMATION: &str = "newsletter_confirmation";
pub const LIST_UNSUBSCRIBE_POST: &str = "List-Unsubscribe=One-Click";
pub const TEMPLATE_ENFORCEMENT_NOTICE: &str = "enforcement_notice";
pub const TEMPLATE_OPERATOR_P0: &str = "operator_p0";
pub const TEMPLATE_OPERATOR_HASH_MATCH: &str = "operator_hash_match";
pub const TEMPLATE_OPERATOR_RETENTION: &str = "operator_retention";
pub const TEMPLATE_OPERATOR_OVERDUE: &str = "operator_overdue";
pub const TEMPLATE_OPERATOR_DIGEST: &str = "operator_digest";

pub fn is_operator_alert(template: Option<&str>) -> bool {
    matches!(
        template,
        Some(TEMPLATE_OPERATOR_P0)
            | Some(TEMPLATE_OPERATOR_HASH_MATCH)
            | Some(TEMPLATE_OPERATOR_RETENTION)
            | Some(TEMPLATE_OPERATOR_OVERDUE)
            | Some(TEMPLATE_OPERATOR_DIGEST)
    )
}

pub fn is_transactional(template: Option<&str>) -> bool {
    matches!(
        template,
        Some(TEMPLATE_VERIFICATION)
            | Some(TEMPLATE_PASSWORD_RESET)
            | Some(TEMPLATE_ENFORCEMENT_NOTICE)
    ) || is_operator_alert(template)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SendReceipt {
    #[serde(default)]
    pub delivered: u32,
    #[serde(default)]
    pub queued: u32,
    #[serde(default)]
    pub permanent_bounces: Vec<String>,
    #[serde(default)]
    pub suppressed: bool,
}

impl SendReceipt {
    pub fn accepted_by_provider(&self) -> bool {
        !self.suppressed && self.delivered + self.queued > 0
    }
}

pub use rux_provider_core::WebhookEvent;

pub mod canonical {
    pub const BOUNCED: &str = "email.bounced";
    pub const COMPLAINED: &str = "email.complained";
    pub const DELIVERED: &str = "email.delivered";
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedMailEvent {
    pub event_type: String,
    pub recipient: String,
    pub message_id: Option<String>,
    pub diagnostic: Option<String>,
    pub permanent: bool,
    pub ts: Option<i64>,
    pub data: serde_json::Value,
}

#[async_trait]
pub trait MailProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;

    async fn send(&self, msg: OutboundEmail) -> Result<SendReceipt, MailError>;

    async fn verify_webhook(&self, event: WebhookEvent) -> Result<ParsedMailEvent, MailError> {
        let _ = event;
        Err(MailError::WebhookVerification(format!(
            "provider '{}' has no inbound webhook",
            self.provider_name()
        )))
    }
}

impl rux_provider_core::Provider for dyn MailProvider {}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error("mail configuration error: {0}")]
    Config(String),

    #[error("mail provider API error: {0}")]
    ProviderApi(String),

    #[error("mail HTTP request failed: {0}")]
    Request(#[from] reqwest::Error),

    #[error("rate limited; retry in {retry_after_secs}s")]
    Throttled { retry_after_secs: u64 },

    #[error("mail rate limiter unavailable")]
    LimiterUnavailable,

    #[error("recipient suppressed")]
    Suppressed,

    #[error("invalid recipient: {0}")]
    InvalidRecipient(String),

    #[error("webhook verification failed: {0}")]
    WebhookVerification(String),

    #[error("{0}")]
    Other(String),
}

impl From<rux_provider_core::FrameworkError> for MailError {
    fn from(err: rux_provider_core::FrameworkError) -> Self {
        match err {
            rux_provider_core::FrameworkError::ProviderNotRegistered(name) => {
                MailError::Config(format!("mail provider '{name}' not initialized"))
            }
            rux_provider_core::FrameworkError::Config(msg) => MailError::Config(msg),
            rux_provider_core::FrameworkError::ProviderApi(msg) => MailError::ProviderApi(msg),
            rux_provider_core::FrameworkError::Other(msg) => MailError::Other(msg),
        }
    }
}
