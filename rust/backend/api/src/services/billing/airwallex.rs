use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};

use super::provider::{
    accepted_currencies, major_to_cents, BillingError, BillingProvider, CheckoutSession,
    ParsedWebhook, PlanCharge, SubscriptionInfo, WebhookEvent,
};

use crate::state::build_http_client;

pub struct AirwallexProvider {
    pub client_id: String,
    pub api_key: SecretString,
    pub webhook_secret: SecretString,
    pub base_url: String,
    pub checkout_base_url: String,
    pub currencies: Vec<String>,
    pub http_client: reqwest::Client,
}

impl AirwallexProvider {
    pub fn new(client_id: String, api_key: String, webhook_secret: String) -> Self {
        Self {
            client_id,
            api_key: api_key.into(),
            webhook_secret: webhook_secret.into(),
            base_url: std::env::var("AIRWALLEX_API_BASE_URL")
                .unwrap_or_else(|_| "https://api.airwallex.com/api/v1".to_string()),
            checkout_base_url: std::env::var("AIRWALLEX_CHECKOUT_BASE_URL")
                .unwrap_or_else(|_| "https://checkout.airwallex.com".to_string()),
            currencies: accepted_currencies("AIRWALLEX_CURRENCIES", "USD"),
            http_client: build_http_client(),
        }
    }

    pub fn with_base_url(mut self, url: String) -> Self {
        self.base_url = url;
        self
    }

    pub fn with_http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = client;
        self
    }

    pub fn with_currencies(mut self, currencies: &[&str]) -> Self {
        self.currencies = currencies.iter().map(|c| c.to_ascii_uppercase()).collect();
        self
    }
}

impl AirwallexProvider {
    async fn get_access_token(&self) -> Result<String, BillingError> {
        let client = self.http_client.clone();
        let resp = client
            .post(format!("{}/authentication/login", self.base_url))
            .header("x-client-id", &self.client_id)
            .header("x-api-key", self.api_key.expose_secret())
            .send()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(BillingError::ProviderApi(format!("Auth failed: {}", body)));
        }

        let data: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        data["token"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| BillingError::ProviderApi("No token in auth response".to_string()))
    }
}

impl std::fmt::Debug for AirwallexProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AirwallexProvider")
            .field("client_id", &self.client_id)
            .field("api_key", &"<redacted>")
            .field("webhook_secret", &"<redacted>")
            .field("base_url", &self.base_url)
            .field("checkout_base_url", &self.checkout_base_url)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl BillingProvider for AirwallexProvider {
    fn provider_name(&self) -> &'static str {
        "airwallex"
    }

    fn charges_stored_price(&self) -> bool {
        true
    }

    async fn create_checkout(
        &self,
        plan: &PlanCharge,
        customer_email: &str,
        user_id: i32,
        success_url: &str,
        cancel_url: &str,
    ) -> Result<CheckoutSession, BillingError> {
        let currency = plan.checked_currency("airwallex", &self.currencies)?;
        let token = self.get_access_token().await?;
        let client = self.http_client.clone();

        let body = serde_json::json!({
            "request_id": uuid::Uuid::new_v4().to_string(),
            "amount": plan.major_units(),
            "currency": currency,
            "merchant_order_id": format!("order_{}_{}", user_id, chrono::Utc::now().timestamp()),
            "metadata": {
                "user_id": user_id.to_string(),
                "plan_slug": plan.slug,
                "customer_email": customer_email,
            },
            "return_url": success_url,
            "cancel_url": cancel_url,
        });

        let resp = client
            .post(format!("{}/pa/payment_intents/create", self.base_url))
            .header("Authorization", format!("Bearer {}", token))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(BillingError::ProviderApi(body));
        }

        let data: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        let client_secret = data["client_secret"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let checkout_url = format!(
            "{}/checkout?intent_id={}&client_secret={}",
            self.checkout_base_url,
            data["id"].as_str().unwrap_or_default(),
            urlencoding::encode(&client_secret),
        );

        Ok(CheckoutSession {
            session_id: data["id"].as_str().unwrap_or_default().to_string(),
            checkout_url,
        })
    }

    async fn cancel_subscription(
        &self,
        provider_subscription_id: &str,
        _immediately: bool,
    ) -> Result<(), BillingError> {
        let token = self.get_access_token().await?;
        let client = self.http_client.clone();
        let url = format!(
            "{}/pa/subscriptions/{}/cancel",
            self.base_url, provider_subscription_id
        );

        let resp = client
            .post(&url)
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(BillingError::ProviderApi(body));
        }

        Ok(())
    }

    async fn get_subscription(
        &self,
        provider_subscription_id: &str,
    ) -> Result<SubscriptionInfo, BillingError> {
        let token = self.get_access_token().await?;
        let client = self.http_client.clone();
        let url = format!(
            "{}/pa/subscriptions/{}",
            self.base_url, provider_subscription_id
        );

        let resp = client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(BillingError::ProviderApi(body));
        }

        let data: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;

        let current_end = data["current_period_end"]
            .as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());

        Ok(SubscriptionInfo {
            provider_subscription_id: data["id"].as_str().unwrap_or_default().to_string(),
            status: data["status"].as_str().unwrap_or_default().to_string(),
            current_period_end: current_end,
            cancel_at_period_end: data["cancel_at_period_end"].as_bool().unwrap_or(false),
        })
    }

    async fn verify_webhook(&self, event: WebhookEvent) -> Result<ParsedWebhook, BillingError> {
        let ts =
            super::webhook_util::header_str(&event.headers, "x-timestamp").ok_or_else(|| {
                BillingError::WebhookVerification("Missing x-timestamp header".into())
            })?;
        let mac_hex =
            super::webhook_util::header_str(&event.headers, "x-signature").ok_or_else(|| {
                BillingError::WebhookVerification("Missing x-signature header".into())
            })?;

        let ts_raw: i64 = ts.trim().parse().map_err(|_| {
            BillingError::WebhookVerification("Airwallex timestamp not an integer".into())
        })?;
        let ts_secs = if ts_raw > 1_000_000_000_000 {
            ts_raw / 1000
        } else {
            ts_raw
        };
        if !super::webhook_util::timestamp_fresh(ts_secs, chrono::Utc::now().timestamp()) {
            return Err(BillingError::WebhookVerification(format!(
                "Airwallex timestamp outside tolerance (ts={ts_secs})"
            )));
        }

        let payload_str = std::str::from_utf8(&event.payload)
            .map_err(|e| BillingError::WebhookVerification(e.to_string()))?;
        let mut manifest = Vec::with_capacity(ts.len() + event.payload.len());
        manifest.extend_from_slice(ts.as_bytes());
        manifest.extend_from_slice(&event.payload);
        if !super::webhook_util::verify_hmac_sha256_hex(
            self.webhook_secret.expose_secret().as_bytes(),
            &manifest,
            &mac_hex,
        ) {
            return Err(BillingError::WebhookVerification(
                "Airwallex signature mismatch".into(),
            ));
        }

        let data: serde_json::Value = serde_json::from_str(payload_str)
            .map_err(|e| BillingError::WebhookVerification(e.to_string()))?;

        let native_event = data["name"].as_str().unwrap_or_default();
        let event_type = match native_event {
            "payment_intent.succeeded" => super::provider::canonical::CHECKOUT_COMPLETED,
            "subscription.active"
            | "subscription.in_trial"
            | "subscription.unpaid"
            | "subscription.modified" => super::provider::canonical::SUBSCRIPTION_UPDATED,
            "subscription.cancelled" => super::provider::canonical::SUBSCRIPTION_DELETED,
            other => other,
        }
        .to_string();

        let obj = &data["data"]["object"];
        let intent_id = obj["payment_intent_id"]
            .as_str()
            .or_else(|| obj["id"].as_str())
            .map(String::from);
        let lifecycle_subscription_id = if native_event.starts_with("subscription.") {
            obj["id"].as_str().map(String::from)
        } else {
            None
        };

        Ok(ParsedWebhook {
            event_type,
            customer_id: obj["customer_id"].as_str().unwrap_or_default().to_string(),
            subscription_id: obj["subscription_id"]
                .as_str()
                .map(String::from)
                .or(lifecycle_subscription_id),
            payment_id: intent_id.clone(),
            checkout_session_id: intent_id,
            current_period_end: super::provider::period_end_to_unix(obj.get("current_period_end")),
            subscription_status: obj["subscription_status"]
                .as_str()
                .or_else(|| obj["status"].as_str())
                .map(String::from),
            user_id: obj["merchant_order_id"].as_str().and_then(|s| {
                s.strip_prefix("order_")
                    .and_then(|rest| rest.split('_').next())
                    .unwrap_or(s)
                    .parse()
                    .ok()
            }),
            amount_cents: obj["amount"].as_f64().map(major_to_cents),
            currency: obj["currency"].as_str().map(String::from),
            data,
        })
    }

    async fn create_portal_session(
        &self,
        provider_customer_id: &str,
        return_url: &str,
    ) -> Result<String, BillingError> {
        Ok(format!(
            "{}/customer/{}?return_url={}",
            self.checkout_base_url,
            provider_customer_id,
            urlencoding::encode(return_url)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_airwallex_provider_name() {
        let provider = AirwallexProvider::new("client_id".into(), "api_key".into(), "whsec".into());
        assert_eq!(provider.provider_name(), "airwallex");
    }

    #[test]
    fn checkout_base_url_defaults_to_production_not_sandbox() {
        std::env::remove_var("AIRWALLEX_CHECKOUT_BASE_URL");
        let provider = AirwallexProvider::new("c".into(), "k".into(), "w".into());
        assert_eq!(provider.checkout_base_url, "https://checkout.airwallex.com");
        assert!(
            !provider.checkout_base_url.contains("demo"),
            "must not default to the sandbox host: {}",
            provider.checkout_base_url
        );
    }

    #[test]
    fn test_airwallex_new() {
        let provider = AirwallexProvider::new(
            "awx_test_client".into(),
            "awx_test_key".into(),
            "whsec_test".into(),
        );
        assert_eq!(provider.client_id, "awx_test_client");
        assert_eq!(provider.api_key.expose_secret(), "awx_test_key");
        assert_eq!(provider.webhook_secret.expose_secret(), "whsec_test");
    }

    #[test]
    fn test_airwallex_custom_base_url() {
        let provider = AirwallexProvider::new("c".into(), "k".into(), "w".into())
            .with_base_url("http://localhost:9999".into());
        assert_eq!(provider.base_url, "http://localhost:9999");
    }

    use crate::services::billing::webhook_util;

    fn signed_airwallex(payload: &[u8], ts: i64, secret: &str) -> WebhookEvent {
        let ts_str = ts.to_string();
        let mut msg = Vec::with_capacity(ts_str.len() + payload.len());
        msg.extend_from_slice(ts_str.as_bytes());
        msg.extend_from_slice(payload);
        let sig = webhook_util::hmac_sha256_hex(secret.as_bytes(), &msg);
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-timestamp", ts_str.parse().unwrap());
        headers.insert("x-signature", sig.parse().unwrap());
        WebhookEvent {
            provider: "airwallex".into(),
            payload: payload.to_vec(),
            headers,
            query: None,
        }
    }

    #[tokio::test]
    async fn verify_webhook_normalizes_native_events_to_canonical() {
        let provider = AirwallexProvider::new("c".into(), "k".into(), "whsec".into());
        let now = chrono::Utc::now().timestamp();

        let cases: &[(&str, &str)] = &[
            (
                r#"{"name":"payment_intent.succeeded","data":{"object":{"payment_intent_id":"int_1","status":"SUCCEEDED","merchant_order_id":"order_42","amount":99.99,"currency":"USD"}}}"#,
                "checkout.session.completed",
            ),
            (
                r#"{"name":"subscription.active","data":{"object":{"id":"sub_2","status":"ACTIVE"}}}"#,
                "customer.subscription.updated",
            ),
            (
                r#"{"name":"subscription.modified","data":{"object":{"id":"sub_2","status":"ACTIVE"}}}"#,
                "customer.subscription.updated",
            ),
            (
                r#"{"name":"subscription.cancelled","data":{"object":{"subscription_id":"sub_3","status":"CANCELLED"}}}"#,
                "customer.subscription.deleted",
            ),
            (
                r#"{"name":"refund.created","data":{"object":{}}}"#,
                "refund.created",
            ),
        ];
        for (body, expected) in cases {
            let evt = signed_airwallex(body.as_bytes(), now, "whsec");
            let parsed = provider.verify_webhook(evt).await.expect("must verify");
            assert_eq!(parsed.event_type, *expected, "body={body}");
        }

        let evt = signed_airwallex(
            br#"{"name":"payment_intent.succeeded","data":{"object":{"payment_intent_id":"int_1","status":"SUCCEEDED","merchant_order_id":"order_42_1700000000","amount":99.99,"currency":"USD"}}}"#,
            now,
            "whsec",
        );
        let parsed = provider.verify_webhook(evt).await.unwrap();
        assert_eq!(parsed.checkout_session_id.as_deref(), Some("int_1"));
        assert_eq!(parsed.payment_id.as_deref(), Some("int_1"));
        assert_eq!(parsed.subscription_status.as_deref(), Some("SUCCEEDED"));
        assert_eq!(parsed.user_id, Some(42));
        assert_eq!(parsed.amount_cents, Some(9999));
        assert_eq!(parsed.currency.as_deref(), Some("USD"));

        let evt = signed_airwallex(
            br#"{"name":"payment_intent.succeeded","data":{"object":{"id":"int_real","status":"SUCCEEDED","merchant_order_id":"order_7_1700000000"}}}"#,
            now,
            "whsec",
        );
        let parsed = provider.verify_webhook(evt).await.unwrap();
        assert_eq!(parsed.checkout_session_id.as_deref(), Some("int_real"));
        assert_eq!(parsed.payment_id.as_deref(), Some("int_real"));

        let evt = signed_airwallex(
            br#"{"name":"subscription.cancelled","data":{"object":{"id":"sub_xyz","status":"CANCELLED"}}}"#,
            now,
            "whsec",
        );
        let parsed = provider.verify_webhook(evt).await.unwrap();
        assert_eq!(parsed.event_type, "customer.subscription.deleted");
        assert_eq!(parsed.subscription_id.as_deref(), Some("sub_xyz"));

        let evt = signed_airwallex(
            br#"{"name":"payment_intent.succeeded","data":{"object":{"id":"int_no_sub","status":"SUCCEEDED"}}}"#,
            now,
            "whsec",
        );
        let parsed = provider.verify_webhook(evt).await.unwrap();
        assert_eq!(parsed.subscription_id, None);
    }
}
