use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    Spam,
    Harassment,
    CredentialAbuse,
    PolicyViolation,
    Other,
}

impl ReasonCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spam => "spam",
            Self::Harassment => "harassment",
            Self::CredentialAbuse => "credential_abuse",
            Self::PolicyViolation => "policy_violation",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corroborator {
    CredentialReuse,
    ContentMatch,
    Ip,
    #[serde(rename = "none")]
    NoCorroborator,
}

impl Corroborator {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CredentialReuse => "credential_reuse",
            Self::ContentMatch => "content_match",
            Self::Ip => "ip",
            Self::NoCorroborator => "none",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBanPayload {
    pub user_id: i32,
    pub reason_code: ReasonCode,
    #[serde(default)]
    pub reason_text: Option<String>,
    pub corroborator: Corroborator,
    #[serde(default)]
    pub shared_device_checked: Option<bool>,
    pub expires_at: DateTime<FixedOffset>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewBanPayload {
    pub expires_at: DateTime<FixedOffset>,
    pub single_operator_control: bool,
    pub self_review_note: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanCreated {
    pub ban_id: i32,
    pub notice_id: i64,
    pub user_id: i32,
    pub expires_at: i64,
    pub delivery_state: Option<String>,
}
