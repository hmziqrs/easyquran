use async_trait::async_trait;
use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};

use super::provider::{
    accepted_currencies, BillingError, BillingProvider, CheckoutSession, ParsedWebhook, PlanCharge,
    SubscriptionInfo, WebhookEvent,
};

use crate::state::build_http_client;

const API_VERSION: &str = "2026-10-06";

pub struct RevolutProvider {
    pub api_key: SecretString,
    pub webhook_secret: SecretString,
    pub base_url: String,
    pub currencies: Vec<String>,
    pub http_client: reqwest::Client,
}

impl RevolutProvider {
    pub fn new(api_key: String, webhook_secret: String) -> Self {
        Self {
            api_key: api_key.into(),
            webhook_secret: webhook_secret.into(),
            base_url: std::env::var("REVOLUT_API_BASE_URL")
                .unwrap_or_else(|_| "https://merchant.revolut.com/api".to_string()),
            currencies: accepted_currencies("REVOLUT_CURRENCIES", "EUR"),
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

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.http_client
            .request(method, format!("{}{path}", self.base_url))
            .bearer_auth(self.api_key.expose_secret())
            .header("Revolut-Api-Version", API_VERSION)
    }

    async fn completed_order(&self, order_id: &str) -> Result<(i64, String), BillingError> {
        let well_formed = !order_id.is_empty()
            && order_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'));
        if !well_formed {
            return Err(BillingError::WebhookVerification(
                "Invalid Revolut order id".into(),
            ));
        }
        let order: serde_json::Value = self
            .request(Method::GET, &format!("/orders/{order_id}"))
            .send()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?
            .error_for_status()
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?
            .json()
            .await
            .map_err(|e| BillingError::ProviderApi(e.to_string()))?;
        let paid = order["state"].as_str() == Some("completed");
        match (order["amount"].as_i64(), order["currency"].as_str()) {
            (Some(amount), Some(currency)) if paid => Ok((amount, currency.to_string())),
            _ => Err(BillingError::ProviderApi(format!(
                "Revolut order {order_id} does not read back as completed"
            ))),
        }
    }
}

impl std::fmt::Debug for RevolutProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevolutProvider")
            .field("api_key", &"<redacted>")
            .field("webhook_secret", &"<redacted>")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl BillingProvider for RevolutProvider {
    fn provider_name(&self) -> &'static str {
        "revolut"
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
        _cancel_url: &str,
    ) -> Result<CheckoutSession, BillingError> {
        let currency = plan.checked_currency("revolut", &self.currencies)?;

        let body = serde_json::json!({
            "amount": plan.price_cents,
            "currency": currency,
            "description": format!("Plan: {}", plan.slug),
            "metadata": {
                "user_id": user_id.to_string(),
                "customer_email": customer_email,
                "plan_slug": plan.slug,
            },
            "redirect_url": success_url,
        });

        let resp = self
            .request(Method::POST, "/orders")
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

        Ok(CheckoutSession {
            session_id: data["id"].as_str().unwrap_or_default().to_string(),
            checkout_url: data["checkout_url"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        })
    }

    async fn cancel_subscription(
        &self,
        provider_subscription_id: &str,
        _immediately: bool,
    ) -> Result<(), BillingError> {
        let path = format!("/subscriptions/{provider_subscription_id}/cancel");
        let resp = self
            .request(Method::POST, &path)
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
        let path = format!("/subscriptions/{provider_subscription_id}");
        let resp = self
            .request(Method::GET, &path)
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
            status: data["state"].as_str().unwrap_or_default().to_string(),
            current_period_end: current_end,
            cancel_at_period_end: false,
        })
    }

    async fn verify_webhook(&self, event: WebhookEvent) -> Result<ParsedWebhook, BillingError> {
        let sig_header = super::webhook_util::header_str(&event.headers, "Revolut-Signature")
            .ok_or_else(|| {
                BillingError::WebhookVerification("Missing Revolut-Signature header".into())
            })?;
        let candidates: Vec<&str> = sig_header
            .split(',')
            .map(|c| c.trim())
            .filter_map(|c| c.strip_prefix("v1="))
            .collect();
        if candidates.is_empty() {
            return Err(BillingError::WebhookVerification(
                "Revolut-Signature has no 'v1=' scheme".into(),
            ));
        }
        let ts = super::webhook_util::header_str(&event.headers, "Revolut-Request-Timestamp")
            .ok_or_else(|| {
                BillingError::WebhookVerification("Missing Revolut-Request-Timestamp header".into())
            })?;

        let ts_raw: i64 = ts.trim().parse().map_err(|_| {
            BillingError::WebhookVerification("Revolut timestamp not an integer".into())
        })?;
        let ts_secs = if ts_raw > 1_000_000_000_000 {
            ts_raw / 1000
        } else {
            ts_raw
        };
        if !super::webhook_util::timestamp_fresh(ts_secs, chrono::Utc::now().timestamp()) {
            return Err(BillingError::WebhookVerification(format!(
                "Revolut timestamp outside tolerance (ts={ts_secs})"
            )));
        }

        let payload_str = std::str::from_utf8(&event.payload)
            .map_err(|e| BillingError::WebhookVerification(e.to_string()))?;
        let mut manifest = Vec::with_capacity(ts.len() + 4 + event.payload.len());
        manifest.extend_from_slice(b"v1.");
        manifest.extend_from_slice(ts.as_bytes());
        manifest.push(b'.');
        manifest.extend_from_slice(&event.payload);
        let verified = candidates.iter().any(|mac_hex| {
            super::webhook_util::verify_hmac_sha256_hex(
                self.webhook_secret.expose_secret().as_bytes(),
                &manifest,
                mac_hex,
            )
        });
        if !verified {
            return Err(BillingError::WebhookVerification(
                "Revolut signature mismatch".into(),
            ));
        }

        let data: serde_json::Value = serde_json::from_str(payload_str)
            .map_err(|e| BillingError::WebhookVerification(e.to_string()))?;

        let native_event = data["event"].as_str().unwrap_or_default();
        let event_type = match native_event {
            "ORDER_COMPLETED" => super::provider::canonical::CHECKOUT_COMPLETED,
            other => other,
        }
        .to_string();

        let order_id = data["order_id"].as_str().map(String::from);
        let paid = match native_event {
            "ORDER_COMPLETED" => Some(
                self.completed_order(order_id.as_deref().unwrap_or_default())
                    .await?,
            ),
            _ => None,
        };

        Ok(ParsedWebhook {
            event_type,
            customer_id: String::new(),
            subscription_id: None,
            payment_id: order_id.clone(),
            checkout_session_id: order_id,
            current_period_end: None,
            subscription_status: None,
            user_id: None,
            amount_cents: paid.as_ref().map(|(amount, _)| *amount),
            currency: paid.map(|(_, currency)| currency),
            data,
        })
    }

    async fn create_portal_session(
        &self,
        provider_customer_id: &str,
        return_url: &str,
    ) -> Result<String, BillingError> {
        Ok(format!(
            "https://business.revolut.com/customer/{}?return_url={}",
            provider_customer_id,
            urlencoding::encode(return_url)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_revolut_provider_name() {
        let provider = RevolutProvider::new("api_key".into(), "whsec".into());
        assert_eq!(provider.provider_name(), "revolut");
    }

    #[test]
    fn test_revolut_new() {
        let provider = RevolutProvider::new("rev_test_key".into(), "whsec_test".into());
        assert_eq!(provider.api_key.expose_secret(), "rev_test_key");
        assert_eq!(provider.webhook_secret.expose_secret(), "whsec_test");
        assert_eq!(provider.base_url, "https://merchant.revolut.com/api");
    }

    #[test]
    fn test_revolut_custom_base_url() {
        let provider = RevolutProvider::new("k".into(), "w".into())
            .with_base_url("http://localhost:9999".into());
        assert_eq!(provider.base_url, "http://localhost:9999");
    }

    use crate::services::billing::webhook_util;

    fn signed_revolut(payload: &[u8], ts: i64, secret: &str) -> WebhookEvent {
        let ts_str = ts.to_string();
        let mut msg = b"v1.".to_vec();
        msg.extend_from_slice(ts_str.as_bytes());
        msg.push(b'.');
        msg.extend_from_slice(payload);
        let sig = webhook_util::hmac_sha256_hex(secret.as_bytes(), &msg);
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("Revolut-Request-Timestamp", ts_str.parse().unwrap());
        headers.insert("Revolut-Signature", format!("v1={sig}").parse().unwrap());
        WebhookEvent {
            provider: "revolut".into(),
            payload: payload.to_vec(),
            headers,
            query: None,
        }
    }

    #[tokio::test]
    async fn verify_webhook_normalizes_native_events_to_canonical() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/orders/ord_1"))
            .and(wiremock::matchers::header(
                "Revolut-Api-Version",
                API_VERSION,
            ))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "id": "ord_1", "state": "completed", "amount": 900, "currency": "EUR"
                })),
            )
            .mount(&server)
            .await;
        let provider = RevolutProvider::new("k".into(), "whsec".into()).with_base_url(server.uri());
        let now = chrono::Utc::now().timestamp();

        let cases: &[(&str, &str)] = &[
            (
                r#"{"event":"ORDER_COMPLETED","order_id":"ord_1","merchant_order_ext_ref":"Test #3928"}"#,
                "checkout.session.completed",
            ),
            (
                r#"{"event":"ORDER_PAYMENT_FAILED","order_id":"ord_1"}"#,
                "ORDER_PAYMENT_FAILED",
            ),
            (
                r#"{"event":"ORDER_PAYMENT_DECLINED","order_id":"ord_1"}"#,
                "ORDER_PAYMENT_DECLINED",
            ),
            (
                r#"{"event":"ORDER_CREATED","order_id":"ord_1"}"#,
                "ORDER_CREATED",
            ),
        ];
        for (body, expected) in cases {
            let evt = signed_revolut(body.as_bytes(), now, "whsec");
            let parsed = provider.verify_webhook(evt).await.expect("must verify");
            assert_eq!(parsed.event_type, *expected, "body={body}");
        }

        let evt = signed_revolut(
            br#"{"event":"ORDER_COMPLETED","order_id":"ord_1","merchant_order_ext_ref":"Test #1"}"#,
            now,
            "whsec",
        );
        let parsed = provider.verify_webhook(evt).await.unwrap();
        assert_eq!(parsed.event_type, "checkout.session.completed");
        assert_eq!(parsed.checkout_session_id.as_deref(), Some("ord_1"));
        assert_eq!(parsed.payment_id.as_deref(), Some("ord_1"));
        assert_eq!(parsed.customer_id, "");
        assert_eq!(parsed.user_id, None);
        assert_eq!(parsed.amount_cents, Some(900));
        assert_eq!(parsed.currency.as_deref(), Some("EUR"));

        let mut evt = signed_revolut(
            br#"{"event":"ORDER_COMPLETED","order_id":"ord_1"}"#,
            now,
            "whsec",
        );
        evt.payload = br#"{"event":"ORDER_COMPLETED","order_id":"ord_EVIL"}"#.to_vec();
        let err = provider
            .verify_webhook(evt)
            .await
            .expect_err("tampered body rejected");
        assert!(matches!(
            err,
            BillingError::WebhookVerification(msg) if msg.contains("mismatch")
        ));

        let mut evt = signed_revolut(
            br#"{"event":"ORDER_COMPLETED","order_id":"ord_1"}"#,
            now,
            "whsec",
        );
        evt.headers.remove("Revolut-Signature");
        evt.headers
            .insert("Revolut-Signature", "deadbeef".parse().unwrap());
        provider
            .verify_webhook(evt)
            .await
            .expect_err("non-v1 scheme rejected");
    }
}
