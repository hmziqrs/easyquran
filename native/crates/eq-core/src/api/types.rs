use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ApiError, Secret};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserProfile {
    pub id: i32,
    pub name: String,
    pub email: String,
    pub avatar_id: Option<i32>,
    pub is_verified: bool,
    pub is_minor: bool,
    pub age_declared: bool,
    pub role: String,
    pub two_fa_enabled: bool,
    pub oauth_provider: Option<String>,
}

impl UserProfile {
    pub fn decode(raw: &Value) -> Option<Self> {
        let o = raw.as_object()?;
        let id = i32::try_from(o.get("id")?.as_i64()?).ok()?;
        let email = o.get("email")?.as_str()?.to_owned();
        let string = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
        let flag = |k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
        let role = match o.get("role") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => "user".to_owned(),
        };
        Some(Self {
            id,
            name: string("name").unwrap_or_default(),
            email,
            avatar_id: o
                .get("avatar_id")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok()),
            is_verified: flag("is_verified"),
            is_minor: o.get("is_minor").and_then(Value::as_bool) == Some(true),
            age_declared: o.get("age_declared_at").is_some_and(Value::is_string),
            role,
            two_fa_enabled: flag("two_fa_enabled"),
            oauth_provider: string("oauth_provider"),
        })
    }

    pub(crate) fn decode_or_err(raw: &Value) -> Result<Self, ApiError> {
        Self::decode(raw).ok_or_else(|| ApiError::Decode("user profile".into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInOutcome {
    SignedIn(UserProfile),
    TotpRequired(Secret),
}

impl SignInOutcome {
    pub fn decode(body: &Value) -> Result<Self, ApiError> {
        if let Some(token) = pending_totp_token(body) {
            return Ok(Self::TotpRequired(token));
        }
        let user = body.get("user").unwrap_or(body);
        UserProfile::decode_or_err(user).map(Self::SignedIn)
    }
}

pub fn pending_totp_token(body: &Value) -> Option<Secret> {
    if body.get("status").and_then(Value::as_str) != Some("totp_required") {
        return None;
    }
    body.get("totp_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(Secret::from)
}

#[derive(Debug, Clone, Serialize)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: Secret,
    pub date_of_birth: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turnstile_token: Option<Secret>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TwoFaSetup {
    pub secret: Secret,
    pub otpauth_url: Secret,
    pub backup_codes: Vec<Secret>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct FreshAuthStatus {
    pub ready: bool,
    pub has_password: bool,
    pub two_fa_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SessionInfo {
    pub id: i64,
    #[serde(rename = "isCurrent", default)]
    pub is_current: bool,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub ip_address: Option<String>,
    #[serde(default)]
    pub last_seen: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ProfileUpdateRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<Secret>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileUpdate {
    pub user: UserProfile,
    pub email_change_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AccountDeletion {
    pub receipt_id: Value,
    #[serde(default)]
    pub user_row_erased: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkedIdentity {
    pub provider: String,
    pub provider_user_id: String,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IdentitySummary {
    pub identities: Vec<LinkedIdentity>,
    pub has_password: bool,
    pub passkey_count: u64,
    pub can_unlink_any: bool,
    #[serde(default)]
    pub linkable_providers: Vec<String>,
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct PasskeyChallenge {
    pub challenge: Value,
    pub state_handle: Secret,
}

impl std::fmt::Debug for PasskeyChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeyChallenge").finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Deserialize)]
pub struct PasskeyView {
    pub id: Value,
    pub credential_id: String,
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub transports: Value,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_used_at: Option<String>,
}

impl std::fmt::Debug for PasskeyView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeyView")
            .field("device_type", &self.device_type)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OAuthProvider {
    Google,
    Apple,
    Facebook,
    Github,
    Discord,
}

impl OAuthProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            OAuthProvider::Google => "google",
            OAuthProvider::Apple => "apple",
            OAuthProvider::Facebook => "facebook",
            OAuthProvider::Github => "github",
            OAuthProvider::Discord => "discord",
        }
    }

    pub fn has_token_nonce(self) -> bool {
        matches!(self, OAuthProvider::Google | OAuthProvider::Apple)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderToken {
    Google {
        id_token: Secret,
        access_token: Option<Secret>,
    },
    Apple {
        identity_token: Secret,
    },
    Access(Secret),
}

impl ProviderToken {
    pub(crate) fn body(&self) -> Value {
        match self {
            ProviderToken::Google {
                id_token,
                access_token,
            } => {
                let mut body = serde_json::json!({ "id_token": id_token.expose() });
                if let Some(access) = access_token {
                    body["access_token"] = Value::from(access.expose());
                }
                body
            }
            ProviderToken::Apple { identity_token } => {
                serde_json::json!({ "identity_token": identity_token.expose() })
            }
            ProviderToken::Access(token) => serde_json::json!({ "access_token": token.expose() }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NativeTokenNonce {
    pub nonce: String,
    #[serde(rename = "providerNonce")]
    pub provider_nonce: String,
    #[serde(rename = "expiresIn")]
    pub expires_in: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceChallenge {
    pub nonce: String,
    pub salt: Secret,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicJwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceRegistration {
    pub expected_user_id: i32,
    pub device_id: String,
    pub platform: String,
    pub client: String,
    pub form_factor: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_major: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub key_store: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key: Option<PublicJwk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continuity_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeviceRegistered {
    pub registered: bool,
    pub device_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    pub id: String,
    pub display_name: Option<String>,
    pub platform: String,
    pub client: String,
    pub form_factor: String,
    pub browser: Option<String>,
    pub os_major: Option<i32>,
    pub app_version: Option<String>,
    pub last_seen_at: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderSchedule {
    pub kind: String,
    pub enabled: bool,
    pub time_zone: String,
    pub reminder_minute: i32,
    pub quiet_start_minute: Option<i32>,
    pub quiet_end_minute: Option<i32>,
    #[serde(default, skip_serializing)]
    pub updated_at: Option<String>,
}

pub const REMINDER_KIND_GOAL: &str = "goal";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportBody {
    pub target_kind: String,
    pub target_id: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingEvent {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub surah: i32,
    pub ayah: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    pub ms: i64,
    pub local_day: String,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub local_day: String,
    pub ayahs_read: i64,
    pub ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct AnalyticsTotals {
    pub ayahs: i64,
    pub ms: i64,
    pub days: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct SurahTotal {
    pub surah: i64,
    pub reads: i64,
    pub ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct AyahTotal {
    pub surah: i64,
    pub ayah: i64,
    pub reads: i64,
    pub ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    pub totals: AnalyticsTotals,
    pub top_surahs: Vec<SurahTotal>,
    pub top_ayahs: Vec<AyahTotal>,
    pub days: Vec<DayTotal>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn user_profile_mirrors_the_web_decoder() {
        let user = UserProfile::decode(&json!({
            "id": 7, "email": "a@b.c", "is_verified": true, "role": "user",
            "age_declared_at": "2026-01-01T00:00:00Z", "two_fa_enabled": false
        }))
        .unwrap();
        assert!(user.age_declared && user.is_verified && !user.is_minor);
        assert_eq!(user.name, "");
        assert!(UserProfile::decode(&json!({"email": "x"})).is_none());
    }

    #[test]
    fn sign_in_outcomes_cover_every_path() {
        let pending = SignInOutcome::decode(&json!({"status":"totp_required","totp_token":"t"}));
        assert!(matches!(pending, Ok(SignInOutcome::TotpRequired(_))));
        let passkey = SignInOutcome::decode(&json!({"status":"ok","user":{"id":1,"email":"e"}}));
        assert!(matches!(passkey, Ok(SignInOutcome::SignedIn(u)) if u.id == 1));
        let password = SignInOutcome::decode(&json!({"id":2,"email":"e"}));
        assert!(matches!(password, Ok(SignInOutcome::SignedIn(u)) if u.id == 2));
    }
}
