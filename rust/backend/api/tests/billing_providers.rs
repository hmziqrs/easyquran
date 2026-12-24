use ruxlog::services::billing::provider::PlanCharge;

fn plan(slug: &str) -> PlanCharge {
    PlanCharge {
        slug: slug.into(),
        price_cents: 1234,
        currency: "usd".into(),
    }
}

mod billing_mock_tests {
    use base64::Engine;
    use hmac::{Hmac, Mac};
    use ruxlog::services::billing::crypto::CryptoProvider;
    use ruxlog::services::billing::provider::{BillingError, BillingProvider, WebhookEvent};
    use ruxlog::services::billing::stripe::StripeProvider;
    use serde_json::json;
    use sha2::Sha256;
    use wiremock::matchers::{body_string_contains, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    type HmacSha256 = Hmac<Sha256>;

    fn stripe_mock_provider(server: &MockServer) -> StripeProvider {
        StripeProvider::new("sk_test_123".into(), "whsec_test".into()).with_base_url(server.uri())
    }

    fn stripe_webhook_provider(secret: &str) -> StripeProvider {
        StripeProvider::new("sk_test".into(), secret.into())
    }

    use ruxlog::services::billing::lemon_squeezy::LemonSqueezyProvider;
    use ruxlog::services::billing::paddle::PaddleProvider;
    use ruxlog::services::billing::polar::PolarProvider;

    fn sign_payload(secret: &str, payload: &[u8]) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC key");
        mac.update(payload);
        hex::encode(mac.finalize().into_bytes())
    }

    fn polar_webhooks_key(secret: &str) -> Vec<u8> {
        let trimmed = secret.strip_prefix("whsec_").unwrap_or(secret);
        base64::engine::general_purpose::STANDARD
            .decode(trimmed)
            .unwrap_or_else(|_| trimmed.as_bytes().to_vec())
    }

    fn now_secs() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn signed_event(provider: &str, payload: &[u8], secret: &str) -> WebhookEvent {
        signed_event_at(provider, payload, secret, now_secs())
    }

    fn signed_event_at(provider: &str, payload: &[u8], secret: &str, now: i64) -> WebhookEvent {
        let mut headers = axum::http::HeaderMap::new();
        let body_hex = sign_payload(secret, payload);
        let mut query: Option<String> = None;
        match provider {
            "stripe" => {
                let ts = now.to_string();
                let mut msg = Vec::with_capacity(ts.len() + 1 + payload.len());
                msg.extend_from_slice(ts.as_bytes());
                msg.push(b'.');
                msg.extend_from_slice(payload);
                let v1 = sign_payload(secret, &msg);
                headers.insert(
                    "Stripe-Signature",
                    format!("t={ts},v1={v1}").parse().unwrap(),
                );
            }
            "razorpay" => {
                headers.insert("X-Razorpay-Signature", body_hex.parse().unwrap());
            }
            "lemon_squeezy" | "lemonsqueezy" => {
                headers.insert("X-Signature", body_hex.parse().unwrap());
            }
            "polar" => {
                let webhook_id = "evt_polar_test";
                let ts_str = now.to_string();
                let key = polar_webhooks_key(secret);
                let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC key");
                mac.update(webhook_id.as_bytes());
                mac.update(b".");
                mac.update(ts_str.as_bytes());
                mac.update(b".");
                mac.update(payload);
                let sig =
                    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
                headers.insert("webhook-id", webhook_id.parse().unwrap());
                headers.insert("webhook-timestamp", ts_str.parse().unwrap());
                headers.insert("webhook-signature", format!("v1,{sig}").parse().unwrap());
            }
            "mercado_pago" => {
                const DATA_ID: &str = "1234567890";
                const REQUEST_ID: &str = "test-request-id";
                let ts_ms = (now * 1000).to_string();
                let manifest = format!("id:{DATA_ID};request-id:{REQUEST_ID};ts:{ts_ms};");
                let v1 = sign_payload(secret, manifest.as_bytes());
                headers.insert("x-request-id", REQUEST_ID.parse().unwrap());
                headers.insert(
                    "x-signature",
                    format!("ts={ts_ms},v1={v1}").parse().unwrap(),
                );
                query = Some(format!("data.id={DATA_ID}"));
            }
            "airwallex" => {
                let ts = now.to_string();
                let mut msg = Vec::with_capacity(ts.len() + payload.len());
                msg.extend_from_slice(ts.as_bytes());
                msg.extend_from_slice(payload);
                let mac = sign_payload(secret, &msg);
                headers.insert("x-timestamp", ts.parse().unwrap());
                headers.insert("x-signature", mac.parse().unwrap());
            }
            "revolut" => {
                let ts = now.to_string();
                let mut msg = format!("v1.{ts}.").into_bytes();
                msg.extend_from_slice(payload);
                let v1 = sign_payload(secret, &msg);
                headers.insert("Revolut-Request-Timestamp", ts.parse().unwrap());
                headers.insert("Revolut-Signature", format!("v1={v1}").parse().unwrap());
            }
            other => panic!("signed_event: no signing scheme for provider '{other}'"),
        }
        WebhookEvent {
            provider: provider.into(),
            payload: payload.to_vec(),
            headers,
            query,
        }
    }

    fn unsigned_event(provider: &str, payload: &[u8]) -> WebhookEvent {
        WebhookEvent {
            provider: provider.into(),
            payload: payload.to_vec(),
            headers: axum::http::HeaderMap::new(),
            query: None,
        }
    }

    #[tokio::test]
    async fn stripe_create_checkout_returns_session() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/checkout/sessions"))
            .and(header("Authorization", "Bearer sk_test_123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "cs_test_abc123",
                "url": format!("{}/checkout/redirect", server.uri()),
                "object": "checkout.session"
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let result = provider
            .create_checkout(
                &crate::plan("price_123"),
                "user@example.com",
                42,
                "https://app.example.com/success",
                "https://app.example.com/cancel",
            )
            .await
            .expect("checkout should succeed");

        assert_eq!(result.session_id, "cs_test_abc123");
        assert!(result.checkout_url.contains("/checkout/redirect"));
    }

    #[tokio::test]
    async fn stripe_create_checkout_propagates_api_error() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/checkout/sessions"))
            .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                "error": { "message": "Invalid price" }
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let result = provider
            .create_checkout(
                &crate::plan("price_invalid"),
                "user@example.com",
                1,
                "https://s.cx/s",
                "https://s.cx/c",
            )
            .await;

        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(matches!(err, BillingError::ProviderApi(_)));
    }

    #[tokio::test]
    async fn stripe_cancel_subscription_immediate() {
        let server = MockServer::start().await;

        Mock::given(method("DELETE"))
            .and(path("/v1/subscriptions/sub_123"))
            .and(header("Authorization", "Bearer sk_test_123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "sub_123",
                "status": "canceled"
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let result = provider.cancel_subscription("sub_123", true).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn stripe_cancel_subscription_at_period_end() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/subscriptions/sub_456"))
            .and(header("Authorization", "Bearer sk_test_123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "sub_456",
                "cancel_at_period_end": true
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let result = provider.cancel_subscription("sub_456", false).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn stripe_get_subscription_returns_info() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/v1/subscriptions/sub_789"))
            .and(header("Authorization", "Bearer sk_test_123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "sub_789",
                "status": "active",
                "current_period_end": 1735689600,
                "cancel_at_period_end": false
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let info = provider
            .get_subscription("sub_789")
            .await
            .expect("should get subscription");

        assert_eq!(info.provider_subscription_id, "sub_789");
        assert_eq!(info.status, "active");
        assert!(!info.cancel_at_period_end);
        assert!(info.current_period_end.is_some());
    }

    #[tokio::test]
    async fn stripe_verify_webhook_valid_signature() {
        let webhook_secret = "whsec_secret_key_123";
        let provider = stripe_webhook_provider(webhook_secret);

        let payload = json!({
            "type": "checkout.session.completed",
            "data": {
                "object": {
                    "customer": "cus_abc",
                    "subscription": "sub_xyz",
                    "payment_intent": "pi_123",
                    "payment_status": "paid",
                    "metadata": { "user_id": "42" }
                }
            }
        });
        let payload_bytes = serde_json::to_vec(&payload).unwrap();
        let event = signed_event("stripe", &payload_bytes, webhook_secret);

        let parsed = provider.verify_webhook(event).await.expect("should verify");

        assert_eq!(parsed.event_type, "checkout.session.completed");
        assert_eq!(parsed.customer_id, "cus_abc");
        assert_eq!(parsed.subscription_id, Some("sub_xyz".to_string()));
        assert_eq!(parsed.payment_id, Some("pi_123".to_string()));
    }

    #[tokio::test]
    async fn stripe_verify_webhook_invalid_signature() {
        let provider = stripe_webhook_provider("whsec_real");

        let payload = json!({"type": "test", "data": {"object": {}}});
        let event = unsigned_event("stripe", &serde_json::to_vec(&payload).unwrap());

        let result = provider.verify_webhook(event).await;
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            BillingError::WebhookVerification(_)
        ));
    }

    #[tokio::test]
    async fn stripe_create_portal_session() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1/billing_portal/sessions"))
            .and(header("Authorization", "Bearer sk_test_123"))
            .and(body_string_contains("customer"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "bps_test_123",
                "url": format!("{}/portal/session", server.uri()),
            })))
            .mount(&server)
            .await;

        let provider = stripe_mock_provider(&server);

        let url = provider
            .create_portal_session("cus_abc", "https://app.example.com/account")
            .await
            .expect("should create portal session");

        assert!(url.contains("/portal/session"));
    }

    #[test]
    fn stripe_provider_name() {
        let provider = StripeProvider::new("sk_test".into(), "whsec_test".into());
        assert_eq!(provider.provider_name(), "stripe");
    }

    #[tokio::test]
    async fn stripe_full_webhook_flow_subscription_events() {
        let webhook_secret = "whsec_flow_test";
        let provider = stripe_webhook_provider(webhook_secret);

        let updated_payload = json!({
            "type": "customer.subscription.updated",
            "data": {
                "object": {
                    "customer": "cus_flow",
                    "subscription": "sub_flow",
                    "status": "past_due"
                }
            }
        });
        let bytes = serde_json::to_vec(&updated_payload).unwrap();
        let parsed = provider
            .verify_webhook(signed_event("stripe", &bytes, webhook_secret))
            .await
            .expect("should verify");

        assert_eq!(parsed.event_type, "customer.subscription.updated");
        assert_eq!(parsed.customer_id, "cus_flow");

        let deleted_payload = json!({
            "type": "customer.subscription.deleted",
            "data": {
                "object": {
                    "customer": "cus_flow",
                    "subscription": "sub_flow",
                    "status": "canceled"
                }
            }
        });
        let bytes = serde_json::to_vec(&deleted_payload).unwrap();
        let parsed = provider
            .verify_webhook(signed_event("stripe", &bytes, webhook_secret))
            .await
            .expect("should verify");

        assert_eq!(parsed.event_type, "customer.subscription.deleted");
    }

    #[tokio::test]
    async fn stripe_invoice_payment_succeeded_webhook() {
        let webhook_secret = "whsec_invoice_test";
        let provider = stripe_webhook_provider(webhook_secret);

        let payload = json!({
            "type": "invoice.payment_succeeded",
            "data": {
                "object": {
                    "customer": "cus_inv",
                    "subscription": "sub_inv",
                    "payment_intent": "pi_inv",
                    "amount_paid": 999,
                    "currency": "usd"
                }
            }
        });
        let bytes = serde_json::to_vec(&payload).unwrap();
        let parsed = provider
            .verify_webhook(signed_event("stripe", &bytes, webhook_secret))
            .await
            .expect("should verify");

        assert_eq!(parsed.event_type, "invoice.payment_succeeded");
        assert_eq!(parsed.payment_id, Some("pi_inv".to_string()));
    }

    mod polar_tests {
        use super::*;

        fn polar_mock(server: &MockServer) -> PolarProvider {
            PolarProvider::new("polar_token".into(), "polar_whsec".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v1/checkouts/"))
                .and(header("Authorization", "Bearer polar_token"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "polar_sess_1",
                    "url": format!("{}/polar/checkout", server.uri()),
                })))
                .mount(&server)
                .await;

            let result = polar_mock(&server)
                .create_checkout(
                    &crate::plan("prod_abc"),
                    "user@test.com",
                    5,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "polar_sess_1");
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("DELETE"))
                .and(path("/v1/subscriptions/sub_pol"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_pol"})))
                .mount(&server)
                .await;

            assert!(polar_mock(&server)
                .cancel_subscription("sub_pol", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/v1/subscriptions/sub_pol2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_pol2",
                    "status": "active",
                    "current_period_end": "2026-12-31T00:00:00Z",
                    "cancel_at_period_end": false,
                })))
                .mount(&server)
                .await;

            let info = polar_mock(&server)
                .get_subscription("sub_pol2")
                .await
                .expect("ok");
            assert_eq!(info.status, "active");
        }

        #[tokio::test]
        async fn verify_webhook() {
            let raw_key = [42u8; 32];
            let secret = format!(
                "whsec_{}",
                base64::engine::general_purpose::STANDARD.encode(raw_key)
            );
            let provider = PolarProvider::new("tok".into(), secret.clone());
            let payload = json!({
                "type": "subscription.created",
                "data": { "customer_id": "cus_pol", "subscription_id": "sub_pol3", "order_id": "ord_1" }
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("polar", &bytes, &secret))
                .await
                .expect("a correctly signed Standard Webhooks request must verify");
            assert_eq!(parsed.event_type, "subscription.created");
            assert_eq!(parsed.customer_id, "cus_pol");
            assert_eq!(parsed.subscription_id.as_deref(), Some("sub_pol3"));
            assert_eq!(parsed.payment_id.as_deref(), Some("ord_1"));
        }

        #[tokio::test]
        async fn verify_webhook_rejects_tampered_body() {
            let raw_key = [7u8; 32];
            let secret = format!(
                "whsec_{}",
                base64::engine::general_purpose::STANDARD.encode(raw_key)
            );
            let provider = PolarProvider::new("tok".into(), secret.clone());
            let original = br#"{"type":"subscription.created","data":{"id":"sub_x"}}"#;
            let mut evt = signed_event("polar", original, &secret);
            evt.payload = br#"{"type":"subscription.created","data":{"id":"sub_EVIL"}}"#.to_vec();
            let err = provider
                .verify_webhook(evt)
                .await
                .expect_err("tampered body must be rejected");
            assert!(matches!(err, BillingError::WebhookVerification(_)));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                PolarProvider::new("t".into(), "s".into()).provider_name(),
                "polar"
            );
        }
    }

    mod lemon_tests {
        use super::*;

        fn lemon_mock(server: &MockServer) -> LemonSqueezyProvider {
            LemonSqueezyProvider::new("ls_key".into(), "ls_whsec".into(), "store_1".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v1/checkouts"))
                .and(header("Authorization", "Bearer ls_key"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": {
                        "id": "ls_sess_1",
                        "attributes": { "url": format!("{}/ls/checkout", server.uri()) }
                    }
                })))
                .mount(&server)
                .await;

            let result = lemon_mock(&server)
                .create_checkout(
                    &crate::plan("var_123"),
                    "user@test.com",
                    3,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            let sent: serde_json::Value = serde_json::from_slice(
                &server.received_requests().await.expect("recorded")[0].body,
            )
            .expect("json");
            assert_eq!(
                sent["data"]["attributes"]["checkout_data"]["custom"]["checkout_ref"],
                json!(result.session_id)
            );
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("PATCH"))
                .and(path("/v1/subscriptions/sub_ls"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": { "id": "sub_ls", "attributes": { "cancelled": true } }
                })))
                .mount(&server)
                .await;

            assert!(lemon_mock(&server)
                .cancel_subscription("sub_ls", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/v1/subscriptions/sub_ls2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": {
                        "id": "sub_ls2",
                        "attributes": { "status": "active", "renews_at": "2026-12-31T00:00:00Z", "cancelled": false }
                    }
                })))
                .mount(&server)
                .await;

            let info = lemon_mock(&server)
                .get_subscription("sub_ls2")
                .await
                .expect("ok");
            assert_eq!(info.status, "active");
        }

        #[tokio::test]
        async fn verify_webhook() {
            let provider = LemonSqueezyProvider::new("k".into(), "secret123".into(), "s".into());
            let payload = json!({
                "meta": { "event_name": "subscription_created" },
                "data": {
                    "id": "sub_lsw",
                    "attributes": { "customer_id": "cus_ls", "order_id": "ord_ls" }
                }
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("lemon_squeezy", &payload_bytes, "secret123"))
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "checkout.session.completed");
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                LemonSqueezyProvider::new("k".into(), "s".into(), "st".into()).provider_name(),
                "lemon_squeezy"
            );
        }
    }

    mod paddle_tests {
        use super::*;

        fn paddle_mock(server: &MockServer) -> PaddleProvider {
            PaddleProvider::new("paddle_tok".into(), "paddle_whsec".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/transactions"))
                .and(header("Authorization", "Bearer paddle_tok"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": {
                        "id": "paddle_tx_1",
                        "checkout": { "url": format!("{}/paddle/checkout", server.uri()) }
                    }
                })))
                .mount(&server)
                .await;

            let result = paddle_mock(&server)
                .create_checkout(
                    &crate::plan("pri_123"),
                    "user@test.com",
                    9,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "paddle_tx_1");
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions/sub_pad/cancel"))
                .and(wiremock::matchers::body_json(
                    json!({ "effective_from": "immediately" }),
                ))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": { "id": "sub_pad", "status": "canceled" }
                })))
                .mount(&server)
                .await;

            assert!(paddle_mock(&server)
                .cancel_subscription("sub_pad", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/subscriptions/sub_pad2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "data": {
                        "id": "sub_pad2",
                        "status": "active",
                        "next_billed_at": "2026-12-31T00:00:00Z",
                        "scheduled_change": null,
                    }
                })))
                .mount(&server)
                .await;

            let info = paddle_mock(&server)
                .get_subscription("sub_pad2")
                .await
                .expect("ok");
            assert_eq!(info.status, "active");
            assert!(!info.cancel_at_period_end);
        }

        #[tokio::test]
        async fn verify_webhook() {
            use ed25519_dalek::{Signer, SigningKey};

            let sk = SigningKey::from_bytes(&[7u8; 32]);
            let vk = sk.verifying_key();
            let provider = PaddleProvider::new("tok".into(), "padsecret".into())
                .with_public_key(&hex::encode(vk.to_bytes()))
                .expect("valid hex public key");

            let payload = json!({
                "event_type": "subscription.created",
                "data": { "customer_id": "cus_pad", "id": "sub_padw", "transaction_id": "txn_1" }
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap();

            let ts = now_secs();
            let ts_str = ts.to_string();
            let mut msg = Vec::with_capacity(ts_str.len() + payload_bytes.len());
            msg.extend_from_slice(ts_str.as_bytes());
            msg.extend_from_slice(&payload_bytes);
            let sig = sk.sign(&msg);

            let mut headers = axum::http::HeaderMap::new();
            headers.insert(
                "Paddle-Signature",
                format!("ts={ts_str};key1={}", hex::encode(sig.to_bytes()))
                    .parse()
                    .unwrap(),
            );
            let event = WebhookEvent {
                provider: "paddle".into(),
                payload: payload_bytes,
                headers,
                query: None,
            };

            let parsed = provider.verify_webhook(event).await.expect("should verify");
            assert_eq!(parsed.event_type, "subscription.created");
            assert_eq!(parsed.subscription_id, Some("sub_padw".to_string()));
            assert_eq!(parsed.payment_id, Some("txn_1".to_string()));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                PaddleProvider::new("t".into(), "s".into()).provider_name(),
                "paddle"
            );
        }
    }

    mod razorpay_tests {
        use super::*;
        use ruxlog::services::billing::razorpay::RazorpayProvider;

        fn razorpay_mock(server: &MockServer) -> RazorpayProvider {
            RazorpayProvider::new("rzp_key".into(), "rzp_secret".into(), "rzp_whsec".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions"))
                .and(header("Content-Type", "application/json"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_abc123",
                    "short_url": format!("{}/rzp/checkout", server.uri()),
                })))
                .mount(&server)
                .await;

            let result = razorpay_mock(&server)
                .create_checkout(
                    &crate::plan("plan_test"),
                    "user@test.com",
                    5,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "sub_abc123");
            assert!(result.checkout_url.contains("/rzp/checkout"));
        }

        #[tokio::test]
        async fn create_checkout_api_error() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions"))
                .respond_with(ResponseTemplate::new(400).set_body_json(json!({
                    "error": { "code": "BAD_REQUEST", "description": "Invalid plan" }
                })))
                .mount(&server)
                .await;

            let result = razorpay_mock(&server)
                .create_checkout(
                    &crate::plan("bad_plan"),
                    "u@t.com",
                    1,
                    "https://s",
                    "https://c",
                )
                .await;
            assert!(result.is_err());
            assert!(matches!(result.unwrap_err(), BillingError::ProviderApi(_)));
        }

        #[tokio::test]
        async fn cancel_subscription_immediate() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions/sub_rzp/cancel"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_rzp"})))
                .mount(&server)
                .await;

            assert!(razorpay_mock(&server)
                .cancel_subscription("sub_rzp", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn cancel_subscription_at_period_end() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions/sub_rzp2/cancel"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_rzp2"})))
                .mount(&server)
                .await;

            assert!(razorpay_mock(&server)
                .cancel_subscription("sub_rzp2", false)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/subscriptions/sub_rzp3"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_rzp3",
                    "status": "active",
                    "current_end": 1735689600,
                })))
                .mount(&server)
                .await;

            let info = razorpay_mock(&server)
                .get_subscription("sub_rzp3")
                .await
                .expect("ok");
            assert_eq!(info.provider_subscription_id, "sub_rzp3");
            assert_eq!(info.status, "active");
        }

        #[tokio::test]
        async fn verify_webhook_valid_signature() {
            let secret = "rzp_secret_123";
            let provider = RazorpayProvider::new("k".into(), "s".into(), secret.into());
            let payload = json!({
                "event": "payment.captured",
                "payload": {
                    "payment": { "entity": { "id": "pay_abc", "customer_id": "cus_rzp" } },
                    "subscription": { "entity": { "id": "sub_rzp_w" } }
                }
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("razorpay", &bytes, secret))
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "invoice.payment_succeeded");
            assert_eq!(parsed.customer_id, "cus_rzp");
            assert_eq!(parsed.subscription_id, Some("sub_rzp_w".to_string()));
        }

        #[tokio::test]
        async fn verify_webhook_invalid_signature() {
            let provider = RazorpayProvider::new("k".into(), "s".into(), "real_secret".into());
            let payload = json!({"event": "test"});
            let result = provider
                .verify_webhook(unsigned_event(
                    "razorpay",
                    &serde_json::to_vec(&payload).unwrap(),
                ))
                .await;
            assert!(result.is_err());
            assert!(matches!(
                result.unwrap_err(),
                BillingError::WebhookVerification(_)
            ));
        }

        #[tokio::test]
        async fn portal_session_returns_url() {
            let provider = RazorpayProvider::new("k".into(), "s".into(), "w".into());
            let url = provider
                .create_portal_session("cus_123", "https://app.example.com/account")
                .await
                .expect("ok");
            assert!(url.contains("cus_123"));
            assert!(url.contains("return_url="));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                RazorpayProvider::new("k".into(), "s".into(), "w".into()).provider_name(),
                "razorpay"
            );
        }
    }

    mod mercado_pago_tests {
        use super::*;
        use ruxlog::services::billing::mercado_pago::MercadoPagoProvider;

        fn mp_mock(server: &MockServer) -> MercadoPagoProvider {
            MercadoPagoProvider::new("mp_token".into(), "mp_whsec".into())
                .with_base_url(server.uri())
                .with_currencies(&["USD"])
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/checkout/preferences"))
                .and(header("Authorization", "Bearer mp_token"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "mp_pref_1",
                    "init_point": format!("{}/mp/checkout", server.uri()),
                })))
                .mount(&server)
                .await;

            let result = mp_mock(&server)
                .create_checkout(
                    &crate::plan("99.90"),
                    "user@test.com",
                    3,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            let sent = &server.received_requests().await.expect("requests")[0];
            let sent: serde_json::Value = serde_json::from_slice(&sent.body).expect("json");
            assert_eq!(sent["external_reference"], result.session_id.as_str());
            assert!(!result.session_id.is_empty());
            assert!(result.checkout_url.contains("/mp/checkout"));
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("PUT"))
                .and(path("/preapproval/sub_mp"))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"id": "sub_mp", "status": "cancelled"})),
                )
                .mount(&server)
                .await;

            assert!(mp_mock(&server)
                .cancel_subscription("sub_mp", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/preapproval/sub_mp2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_mp2",
                    "status": "authorized",
                    "next_payment_date": "2026-12-31T00:00:00Z",
                })))
                .mount(&server)
                .await;

            let info = mp_mock(&server)
                .get_subscription("sub_mp2")
                .await
                .expect("ok");
            assert_eq!(info.status, "authorized");
            assert!(info.current_period_end.is_some());
        }

        #[tokio::test]
        async fn verify_webhook_valid_signature() {
            let secret = "mp_secret_123";
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/v1/payments/1234567890"))
                .and(header("Authorization", "Bearer tok"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": 1234567890_i64, "status": "approved", "payer": {"id": "cus_mp1"},
                    "preapproval_id": "sub_mp_w", "external_reference": "mp_checkout_ref"
                })))
                .expect(1)
                .mount(&server)
                .await;
            let provider =
                MercadoPagoProvider::new("tok".into(), secret.into()).with_base_url(server.uri());
            let payload = json!({
                "type": "payment",
                "data": { "id": "1234567890" }
            });
            let payload_bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("mercado_pago", &payload_bytes, secret))
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "checkout.session.completed");
            assert_eq!(parsed.customer_id, "cus_mp1");
            assert_eq!(parsed.subscription_id, Some("sub_mp_w".to_string()));
            assert_eq!(parsed.payment_id, Some("1234567890".to_string()));
            assert_eq!(
                parsed.checkout_session_id.as_deref(),
                Some("mp_checkout_ref")
            );
        }

        #[tokio::test]
        async fn verify_webhook_invalid_signature() {
            let provider = MercadoPagoProvider::new("t".into(), "real_secret".into());
            let result = provider
                .verify_webhook(unsigned_event("mercado_pago", b"{}"))
                .await;
            assert!(result.is_err());
            assert!(matches!(
                result.unwrap_err(),
                BillingError::WebhookVerification(_)
            ));
        }

        #[tokio::test]
        async fn portal_session_returns_url() {
            let provider = MercadoPagoProvider::new("t".into(), "w".into());
            let url = provider
                .create_portal_session("cus_mp", "https://app.com/account")
                .await
                .expect("ok");
            assert!(url.contains("cus_mp"));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                MercadoPagoProvider::new("t".into(), "w".into()).provider_name(),
                "mercado_pago"
            );
        }
    }

    mod airwallex_tests {
        use super::*;
        use ruxlog::services::billing::airwallex::AirwallexProvider;

        fn awx_mock(server: &MockServer) -> AirwallexProvider {
            AirwallexProvider::new("awx_client".into(), "awx_key".into(), "awx_whsec".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/authentication/login"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"token": "awx_bearer_tok"})),
                )
                .mount(&server)
                .await;

            Mock::given(method("POST"))
                .and(path("/pa/payment_intents/create"))
                .and(header("Authorization", "Bearer awx_bearer_tok"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "int_awx_1",
                    "client_secret": "secret_abc123",
                })))
                .mount(&server)
                .await;

            let result = awx_mock(&server)
                .create_checkout(
                    &crate::plan("99.00"),
                    "user@test.com",
                    7,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "int_awx_1");
            assert!(result.checkout_url.contains("int_awx_1"));
            assert!(result.checkout_url.contains("secret_abc123"));
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/authentication/login"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"token": "tok"})))
                .mount(&server)
                .await;

            Mock::given(method("POST"))
                .and(path("/pa/subscriptions/sub_awx/cancel"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_awx"})))
                .mount(&server)
                .await;

            assert!(awx_mock(&server)
                .cancel_subscription("sub_awx", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/authentication/login"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"token": "tok"})))
                .mount(&server)
                .await;

            Mock::given(method("GET"))
                .and(path("/pa/subscriptions/sub_awx2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_awx2",
                    "status": "ACTIVE",
                    "current_period_end": "2026-12-31T00:00:00Z",
                    "cancel_at_period_end": false,
                })))
                .mount(&server)
                .await;

            let info = awx_mock(&server)
                .get_subscription("sub_awx2")
                .await
                .expect("ok");
            assert_eq!(info.status, "ACTIVE");
            assert!(!info.cancel_at_period_end);
        }

        #[tokio::test]
        async fn verify_webhook_valid_signature() {
            let secret = "awx_secret_123";
            let provider = AirwallexProvider::new("c".into(), "k".into(), secret.into());
            let payload = json!({
                "name": "payment_intent.created",
                "data": {
                    "object": {
                        "customer_id": "cus_awx",
                        "subscription_id": "sub_awx_w",
                        "payment_intent_id": "pi_awx_1",
                    }
                }
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("airwallex", &bytes, secret))
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "payment_intent.created");
            assert_eq!(parsed.customer_id, "cus_awx");
            assert_eq!(parsed.subscription_id, Some("sub_awx_w".to_string()));
            assert_eq!(parsed.payment_id, Some("pi_awx_1".to_string()));
        }

        #[tokio::test]
        async fn verify_webhook_invalid_signature() {
            let provider = AirwallexProvider::new("c".into(), "k".into(), "secret".into());
            let result = provider
                .verify_webhook(unsigned_event("airwallex", b"{}"))
                .await;
            assert!(result.is_err());
            assert!(matches!(
                result.unwrap_err(),
                BillingError::WebhookVerification(_)
            ));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                AirwallexProvider::new("c".into(), "k".into(), "w".into()).provider_name(),
                "airwallex"
            );
        }
    }

    mod revolut_tests {
        use super::*;
        use ruxlog::services::billing::revolut::RevolutProvider;

        fn rev_mock(server: &MockServer) -> RevolutProvider {
            RevolutProvider::new("rev_api_key".into(), "rev_whsec".into())
                .with_base_url(server.uri())
                .with_currencies(&["USD"])
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/orders"))
                .and(header("Authorization", "Bearer rev_api_key"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "ord_rev_1",
                    "checkout_url": format!("{}/rev/checkout", server.uri()),
                })))
                .mount(&server)
                .await;

            let result = rev_mock(&server)
                .create_checkout(
                    &crate::plan("9999"),
                    "user@test.com",
                    4,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "ord_rev_1");
            assert!(result.checkout_url.contains("/rev/checkout"));
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/subscriptions/sub_rev/cancel"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "sub_rev"})))
                .mount(&server)
                .await;

            assert!(rev_mock(&server)
                .cancel_subscription("sub_rev", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/subscriptions/sub_rev2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_rev2",
                    "state": "active",
                    "current_period_end": "2026-12-31T00:00:00Z",
                })))
                .mount(&server)
                .await;

            let info = rev_mock(&server)
                .get_subscription("sub_rev2")
                .await
                .expect("ok");
            assert_eq!(info.status, "active");
            assert!(info.current_period_end.is_some());
        }

        #[tokio::test]
        async fn verify_webhook_valid_signature() {
            let secret = "rev_secret_123";
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/orders/ord_rev_w"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "ord_rev_w", "state": "completed", "amount": 1234, "currency": "USD"
                })))
                .mount(&server)
                .await;
            let provider =
                RevolutProvider::new("k".into(), secret.into()).with_base_url(server.uri());
            let payload = json!({
                "event": "ORDER_COMPLETED",
                "order_id": "ord_rev_w",
                "merchant_order_ext_ref": "Test #rev"
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = provider
                .verify_webhook(signed_event("revolut", &bytes, secret))
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "checkout.session.completed");
            assert_eq!(parsed.payment_id, Some("ord_rev_w".to_string()));
            assert_eq!(parsed.checkout_session_id.as_deref(), Some("ord_rev_w"));
            assert_eq!(parsed.amount_cents, Some(1234));
            assert_eq!(parsed.currency.as_deref(), Some("USD"));
            assert_eq!(parsed.customer_id, "");
            assert_eq!(parsed.subscription_id, None);
        }

        #[tokio::test]
        async fn verify_webhook_invalid_signature() {
            let provider = RevolutProvider::new("k".into(), "real_secret".into());
            let result = provider
                .verify_webhook(unsigned_event("revolut", b"{}"))
                .await;
            assert!(result.is_err());
            assert!(matches!(
                result.unwrap_err(),
                BillingError::WebhookVerification(_)
            ));
        }

        #[tokio::test]
        async fn portal_session_returns_url() {
            let provider = RevolutProvider::new("k".into(), "w".into());
            let url = provider
                .create_portal_session("cus_rev", "https://app.com/account")
                .await
                .expect("ok");
            assert!(url.contains("cus_rev"));
            assert!(url.contains("return_url="));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                RevolutProvider::new("k".into(), "w".into()).provider_name(),
                "revolut"
            );
        }
    }

    mod paypal_tests {
        use super::*;
        use ruxlog::services::billing::paypal::PayPalProvider;

        fn paypal_mock(server: &MockServer) -> PayPalProvider {
            PayPalProvider::new("pp_client".into(), "pp_secret".into(), "pp_whsec".into())
                .with_base_url(server.uri())
        }

        #[tokio::test]
        async fn create_checkout() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/v1/oauth2/token"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "pp_bearer_tok",
                    "token_type": "Bearer",
                })))
                .mount(&server)
                .await;

            Mock::given(method("POST"))
                .and(path("/v1/billing/subscriptions"))
                .and(header("Authorization", "Bearer pp_bearer_tok"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "I_TESTSUB1",
                    "status": "APPROVAL_PENDING",
                    "links": [
                        { "rel": "approve", "href": format!("{}/pp/approve", server.uri()) },
                        { "rel": "self", "href": format!("{}/pp/self", server.uri()) },
                    ],
                })))
                .mount(&server)
                .await;

            let result = paypal_mock(&server)
                .create_checkout(
                    &crate::plan("P_TESTPLAN"),
                    "user@test.com",
                    8,
                    "https://s.cx/s",
                    "https://s.cx/c",
                )
                .await
                .expect("ok");
            assert_eq!(result.session_id, "I_TESTSUB1");
            assert!(result.checkout_url.contains("/pp/approve"));
        }

        #[tokio::test]
        async fn cancel_subscription() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/v1/oauth2/token"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})),
                )
                .mount(&server)
                .await;

            Mock::given(method("POST"))
                .and(path("/v1/billing/subscriptions/sub_pp/cancel"))
                .respond_with(ResponseTemplate::new(204))
                .mount(&server)
                .await;

            assert!(paypal_mock(&server)
                .cancel_subscription("sub_pp", true)
                .await
                .is_ok());
        }

        #[tokio::test]
        async fn get_subscription() {
            let server = MockServer::start().await;

            Mock::given(method("POST"))
                .and(path("/v1/oauth2/token"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})),
                )
                .mount(&server)
                .await;

            Mock::given(method("GET"))
                .and(path("/v1/billing/subscriptions/sub_pp2"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "sub_pp2",
                    "status": "ACTIVE",
                    "billing_info": { "next_billing_time": "2026-12-31T00:00:00Z" },
                })))
                .mount(&server)
                .await;

            let info = paypal_mock(&server)
                .get_subscription("sub_pp2")
                .await
                .expect("ok");
            assert_eq!(info.provider_subscription_id, "sub_pp2");
            assert_eq!(info.status, "ACTIVE");
            assert!(info.current_period_end.is_some());
        }

        #[tokio::test]
        async fn verify_webhook_valid_signature() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v1/oauth2/token"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "access_token": "pp_bearer_tok",
                    "token_type": "Bearer",
                })))
                .mount(&server)
                .await;
            Mock::given(method("POST"))
                .and(path("/v1/notifications/verify-webhook-signature"))
                .and(header("Authorization", "Bearer pp_bearer_tok"))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({ "verification_status": "SUCCESS" })),
                )
                .mount(&server)
                .await;

            let provider = PayPalProvider::new("c".into(), "s".into(), "w".into())
                .with_base_url(server.uri())
                .with_webhook_id("wh_123".into());

            let payload = json!({
                "event_type": "PAYMENT.SALE.COMPLETED",
                "resource": {
                    "id": "pay_pp1",
                    "subscriber": { "payer_id": "cus_pp1" },
                },
            });
            let bytes = serde_json::to_vec(&payload).unwrap();

            let mut headers = axum::http::HeaderMap::new();
            headers.insert("PAYPAL-TRANSMISSION-ID", "tid_1".parse().unwrap());
            headers.insert(
                "PAYPAL-TRANSMISSION-TIME",
                "2026-06-17T00:00:00Z".parse().unwrap(),
            );
            headers.insert(
                "PAYPAL-CERT-URL",
                "https://example.com/cert".parse().unwrap(),
            );
            headers.insert("PAYPAL-AUTH-ALGO", "SHA256withRSA".parse().unwrap());
            headers.insert("PAYPAL-TRANSMISSION-SIG", "sig".parse().unwrap());

            let parsed = provider
                .verify_webhook(WebhookEvent {
                    provider: "paypal".into(),
                    payload: bytes,
                    headers,
                    query: None,
                })
                .await
                .expect("should verify");
            assert_eq!(parsed.event_type, "invoice.payment_succeeded");
            assert_eq!(parsed.customer_id, "cus_pp1");
        }

        #[tokio::test]
        async fn verify_webhook_invalid_signature() {
            let provider = PayPalProvider::new("c".into(), "s".into(), "w".into());
            let result = provider
                .verify_webhook(unsigned_event("paypal", b"{}"))
                .await;
            assert!(result.is_err());
            assert!(matches!(
                result.unwrap_err(),
                BillingError::WebhookVerification(_)
            ));
        }

        #[tokio::test]
        async fn portal_session_returns_url() {
            let provider = PayPalProvider::new("c".into(), "s".into(), "w".into());
            let url = provider
                .create_portal_session("cus_pp", "https://app.com/account")
                .await
                .expect("ok");
            assert!(url.contains("cus_pp"));
        }

        #[test]
        fn provider_name() {
            assert_eq!(
                PayPalProvider::new("c".into(), "s".into(), "w".into()).provider_name(),
                "paypal"
            );
        }
    }

    mod outgoing_amount_tests {
        use super::*;
        use ruxlog::services::billing::airwallex::AirwallexProvider;
        use ruxlog::services::billing::mercado_pago::MercadoPagoProvider;
        use ruxlog::services::billing::paypal::PayPalProvider;
        use ruxlog::services::billing::provider::PlanCharge;
        use ruxlog::services::billing::razorpay::RazorpayProvider;
        use ruxlog::services::billing::revolut::RevolutProvider;

        fn priced(price_cents: i32, currency: &str) -> PlanCharge {
            PlanCharge {
                slug: "pro_monthly".into(),
                price_cents,
                currency: currency.into(),
            }
        }

        async fn accepting_server() -> MockServer {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "x", "token": "t", "access_token": "t", "data": { "id": "x" }
                })))
                .mount(&server)
                .await;
            server
        }

        async fn order_body(provider: &dyn BillingProvider, server: &MockServer) -> String {
            server.reset().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "x", "token": "t", "access_token": "t", "data": { "id": "x" }
                })))
                .mount(server)
                .await;
            provider
                .create_checkout(
                    &priced(987_654, "gbp"),
                    "u@t.com",
                    1,
                    "https://s",
                    "https://c",
                )
                .await
                .expect("checkout");
            let sent = server.received_requests().await.expect("recorded");
            String::from_utf8(sent.last().expect("request").body.clone()).expect("utf8")
        }

        fn quoting(server: &MockServer, accepted: &[&str]) -> Vec<Box<dyn BillingProvider>> {
            vec![
                Box::new(
                    RevolutProvider::new("k".into(), "w".into())
                        .with_base_url(server.uri())
                        .with_currencies(accepted),
                ),
                Box::new(
                    AirwallexProvider::new("c".into(), "k".into(), "w".into())
                        .with_base_url(server.uri())
                        .with_currencies(accepted),
                ),
                Box::new(
                    MercadoPagoProvider::new("t".into(), "w".into())
                        .with_base_url(server.uri())
                        .with_currencies(accepted),
                ),
            ]
        }

        #[tokio::test]
        async fn the_stored_price_is_what_each_provider_is_asked_to_charge() {
            let server = accepting_server().await;
            let mut sent = Vec::new();
            for provider in quoting(&server, &["GBP"]) {
                assert!(provider.charges_stored_price());
                let body = order_body(provider.as_ref(), &server).await;
                sent.push(serde_json::from_str::<serde_json::Value>(&body).expect("json"));
            }
            assert_eq!(sent[0]["amount"], json!(987_654));
            assert_eq!(sent[0]["currency"], "GBP");
            assert_eq!(sent[1]["amount"], json!(9876.54));
            assert_eq!(sent[1]["currency"], "GBP");
            assert_eq!(sent[2]["items"][0]["unit_price"], json!(9876.54));
            assert_eq!(sent[2]["items"][0]["currency_id"], "GBP");
        }

        #[tokio::test]
        async fn no_price_or_an_unconfigured_currency_sends_nothing() {
            let server = accepting_server().await;
            let cases = [
                (0, "gbp"),
                (-5, "gbp"),
                (900, "usd"),
                (900, ""),
                (900, "jpy"),
            ];
            for provider in quoting(&server, &["GBP", "JPY"]) {
                for (price, currency) in cases {
                    let refused = provider
                        .create_checkout(
                            &priced(price, currency),
                            "u@t.com",
                            1,
                            "https://s",
                            "https://c",
                        )
                        .await;
                    assert!(
                        matches!(refused, Err(BillingError::Config(_))),
                        "{} {price} {currency}",
                        provider.provider_name()
                    );
                }
            }
            assert!(server
                .received_requests()
                .await
                .expect("recorded")
                .is_empty());
        }

        #[tokio::test]
        async fn catalog_providers_send_their_price_id_and_no_amount_of_ours() {
            let server = accepting_server().await;
            let catalog: Vec<Box<dyn BillingProvider>> = vec![
                Box::new(StripeProvider::new("k".into(), "w".into()).with_base_url(server.uri())),
                Box::new(PolarProvider::new("k".into(), "w".into()).with_base_url(server.uri())),
                Box::new(PaddleProvider::new("k".into(), "w".into()).with_base_url(server.uri())),
                Box::new(
                    PayPalProvider::new("c".into(), "s".into(), "w".into())
                        .with_base_url(server.uri()),
                ),
                Box::new(
                    RazorpayProvider::new("i".into(), "s".into(), "w".into())
                        .with_base_url(server.uri()),
                ),
                Box::new(
                    LemonSqueezyProvider::new("k".into(), "w".into(), "s".into())
                        .with_base_url(server.uri()),
                ),
            ];
            for provider in catalog {
                let name = provider.provider_name();
                assert!(!provider.charges_stored_price(), "{name}");
                let body = order_body(provider.as_ref(), &server).await;
                assert!(body.contains("pro_monthly"), "{name}: {body}");
                for ours in ["987654", "9876.54", "amount", "unit_price"] {
                    assert!(!body.contains(ours), "{name}: {body}");
                }
            }
        }
    }

    mod router_tests {
        use super::*;
        use ruxlog::services::billing::router::{BillingRouter, GeoRouter, GeoRulesConfig};

        fn stripe_at_server(server: &MockServer) -> std::sync::Arc<dyn BillingProvider> {
            std::sync::Arc::new(
                StripeProvider::new("sk_test".into(), "whsec".into()).with_base_url(server.uri()),
            ) as std::sync::Arc<dyn BillingProvider>
        }

        fn make_router(
            providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>>,
            default: &str,
        ) -> BillingRouter {
            let config = GeoRulesConfig {
                default_provider: default.to_string(),
                rules: vec![],
            };
            let geo = GeoRouter::new(config);
            BillingRouter::new(providers, geo)
        }

        #[test]
        fn router_provider_names_empty() {
            let providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>> =
                std::collections::HashMap::new();
            let router = make_router(providers, "stripe");
            assert!(router.provider_names().is_empty());
        }

        #[test]
        fn router_has_provider_empty_map() {
            let providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>> =
                std::collections::HashMap::new();
            let router = make_router(providers, "stripe");
            assert!(!router.has_provider("stripe"));
        }

        #[tokio::test]
        async fn router_verify_webhook_routes_to_correct_provider() {
            let secret = "router_whsec";
            let stripe_provider: std::sync::Arc<dyn BillingProvider> =
                std::sync::Arc::new(StripeProvider::new("sk".into(), secret.into()));
            let mut providers: std::collections::HashMap<
                String,
                std::sync::Arc<dyn BillingProvider>,
            > = std::collections::HashMap::new();
            providers.insert("stripe".into(), stripe_provider);

            let router = make_router(providers, "stripe");

            let payload = json!({
                "type": "checkout.session.completed",
                "data": { "object": { "customer": "cus_1", "subscription": "sub_1", "payment_status": "paid" } }
            });
            let bytes = serde_json::to_vec(&payload).unwrap();
            let parsed = router
                .verify_webhook(signed_event("stripe", &bytes, secret))
                .await
                .expect("should route and verify");
            assert_eq!(parsed.event_type, "checkout.session.completed");
        }

        #[tokio::test]
        async fn router_verify_webhook_unknown_provider_error() {
            let providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>> =
                std::collections::HashMap::new();
            let router = make_router(providers, "stripe");

            let result = router
                .verify_webhook(unsigned_event("unknown_provider", b"{}"))
                .await;
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(matches!(err, BillingError::WebhookVerification(_)));
        }

        #[tokio::test]
        async fn router_default_provider_fallback() {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/v1/checkout/sessions"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "id": "cs_fallback",
                    "url": format!("{}/fallback", server.uri()),
                })))
                .mount(&server)
                .await;

            let mut providers: std::collections::HashMap<
                String,
                std::sync::Arc<dyn BillingProvider>,
            > = std::collections::HashMap::new();
            providers.insert("stripe".into(), stripe_at_server(&server));

            let router = make_router(providers, "stripe");

            let session = router
                .create_checkout(
                    &crate::plan("plan_1"),
                    "u@t.com",
                    1,
                    "https://s",
                    "https://c",
                )
                .await
                .expect("ok");
            assert_eq!(session.session_id, "cs_fallback");
        }

        #[tokio::test]
        async fn router_default_provider_not_in_map_errors() {
            let providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>> =
                std::collections::HashMap::new();
            let router = make_router(providers, "stripe");

            let result = router
                .create_checkout(&crate::plan("plan"), "u@t.com", 1, "https://s", "https://c")
                .await;
            assert!(result.is_err());
            assert!(matches!(result.unwrap_err(), BillingError::Config(_)));
        }
    }

    #[tokio::test]
    async fn crypto_webhook_rejected_fail_closed_btc() {
        let provider = CryptoProvider::new(
            "bc1qtestwallet".into(),
            "https://api.blockcypher.com/v1".into(),
            "bcy_key".into(),
            "BTC".into(),
        );

        let webhook_payload = json!({
            "hash": "a1b2c3d4e5f6",
            "confirmations": 6,
            "address": "bc1qtestwallet",
            "value": 0.001,
            "memo": "rux-42-some-uuid"
        });
        let bytes = serde_json::to_vec(&webhook_payload).unwrap();

        let result = provider
            .verify_webhook(unsigned_event("crypto", &bytes))
            .await;
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            BillingError::WebhookVerification(_)
        ));
    }

    #[tokio::test]
    async fn crypto_webhook_rejected_fail_closed_eth() {
        let provider = CryptoProvider::new(
            "0xEthWallet".into(),
            "https://api.etherscan.io".into(),
            "eth_key".into(),
            "ETH".into(),
        );

        let webhook_payload = json!({
            "hash": "0xethtx123",
            "confirmations": 5,
            "address": "0xEthWallet",
            "value": 0.5,
            "memo": "rux-7-tx-uuid"
        });
        let bytes = serde_json::to_vec(&webhook_payload).unwrap();

        let result = provider
            .verify_webhook(unsigned_event("crypto", &bytes))
            .await;
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            BillingError::WebhookVerification(_)
        ));
    }
}
