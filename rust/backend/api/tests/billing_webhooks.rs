mod reading_common;

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Extension;
use axum_client_ip::ClientIpSource;
use base64::Engine;
use hmac::{Hmac, Mac};
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, EntityTrait, IntoActiveModel, Schema, Set, Statement,
};
use serde_json::{json, Value};
use sha2::Sha256;
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use reading_common::{login_cookie, router_with_state, seed_user, send};
use ruxlog::db::sea_models::{
    billing_checkout_intent, payment, plan, post, post_purchase, subscription, user,
};
use ruxlog::modules::billing_v1;
use ruxlog::services::billing::airwallex::AirwallexProvider;
use ruxlog::services::billing::cancel::cancel_live_subscriptions;
use ruxlog::services::billing::lemon_squeezy::LemonSqueezyProvider;
use ruxlog::services::billing::mercado_pago::MercadoPagoProvider;
use ruxlog::services::billing::paypal::PayPalProvider;
use ruxlog::services::billing::polar::PolarProvider;
use ruxlog::services::billing::revolut::RevolutProvider;
use ruxlog::services::billing::router::{BillingRouter, GeoRouter, GeoRulesConfig};
use ruxlog::services::billing::stripe::StripeProvider;
use ruxlog::services::billing::BillingProvider;
use ruxlog::AppState;
use ruxlog_types::enums::{PaymentStatus, SubscriptionStatus};

use migration::{Migrator, MigratorTrait};

const SECRET: &str = "whsec_billing_test";
const DAY: i64 = 86_400;

struct Shop {
    server: MockServer,
    state: AppState,
    app: axum::Router,
    provider: &'static str,
    buyer: String,
    admin: String,
}

fn app_for(state: &AppState) -> axum::Router {
    router_with_state(state.clone(), billing_v1::routes())
        .layer(Extension(ClientIpSource::CfConnectingIp))
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn rfc3339(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0)
        .expect("timestamp")
        .to_rfc3339()
}

async fn shop(provider: &'static str, plan_slug: &str) -> Shop {
    let server = MockServer::start().await;
    let adapter: Arc<dyn BillingProvider> = match provider {
        "stripe" => Arc::new(
            StripeProvider::new("sk_test".into(), SECRET.into()).with_base_url(server.uri()),
        ),
        "polar" => {
            Arc::new(PolarProvider::new("tok".into(), SECRET.into()).with_base_url(server.uri()))
        }
        "revolut" => Arc::new(
            RevolutProvider::new("key".into(), SECRET.into())
                .with_base_url(server.uri())
                .with_currencies(&["USD"]),
        ),
        "paypal" => Arc::new(
            PayPalProvider::new("client".into(), "secret".into(), SECRET.into())
                .with_webhook_id("wh".into())
                .with_base_url(server.uri()),
        ),
        "airwallex" => Arc::new(
            AirwallexProvider::new("client".into(), "key".into(), SECRET.into())
                .with_base_url(server.uri()),
        ),
        "mercado_pago" => Arc::new(
            MercadoPagoProvider::new("tok".into(), SECRET.into())
                .with_base_url(server.uri())
                .with_currencies(&["USD"]),
        ),
        _ => Arc::new(
            LemonSqueezyProvider::new("key".into(), SECRET.into(), "store".into())
                .with_base_url(server.uri()),
        ),
    };

    let mut state = reading_common::state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    state.billing_router = Arc::new(BillingRouter::new(
        HashMap::from([(provider.to_string(), adapter)]),
        GeoRouter::new(GeoRulesConfig {
            default_provider: provider.to_string(),
            rules: vec![],
        }),
    ));

    let buyer = seed_user(&state, "buyer").await;
    let admin = seed_user(&state, "admin").await;
    let mut promoted = admin.clone().into_active_model();
    promoted.role = Set(user::UserRole::Admin);
    let admin = promoted.update(&state.sea_db).await.expect("admin role");

    plan::ActiveModel {
        name: Set("Pro".into()),
        slug: Set(plan_slug.into()),
        price_cents: Set(900),
        currency: Set("usd".into()),
        interval: Set(plan::PlanInterval::Monthly),
        trial_days: Set(0),
        is_active: Set(true),
        sort_order: Set(0),
        created_at: Set(chrono::Utc::now().fixed_offset()),
        updated_at: Set(chrono::Utc::now().fixed_offset()),
        ..Default::default()
    }
    .insert(&state.sea_db)
    .await
    .expect("plan");

    Shop {
        app: app_for(&state),
        buyer: login_cookie(&state, &buyer).await,
        admin: login_cookie(&state, &admin).await,
        server,
        state,
        provider,
    }
}

impl Shop {
    async fn answer(&self, verb: &str, at: &str, status: u16, body: Value) {
        Mock::given(method(verb))
            .and(path(at))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&self.server)
            .await;
    }

    async fn checkout(&self, uri: &str, payload: Value) -> String {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("cookie", &self.buyer)
            .header("content-type", "application/json")
            .header("cf-connecting-ip", "203.0.113.7")
            .body(Body::from(payload.to_string()))
            .expect("request");
        let response = self.app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .expect("body");
        let value: Value = serde_json::from_slice(&bytes).expect("json");
        value["data"]["session_id"]
            .as_str()
            .expect("session id")
            .to_string()
    }

    async fn subscribe(&self, plan_slug: &str) -> String {
        self.checkout("/checkout", json!({ "plan_slug": plan_slug }))
            .await
    }

    fn signature(&self, body: &[u8]) -> Vec<(&'static str, String)> {
        let sign = |message: &[u8]| {
            let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).expect("key");
            mac.update(message);
            mac
        };
        let at = now();
        let at_ms = at * 1000;
        match self.provider {
            "stripe" => {
                let signed = [format!("{at}.").as_bytes(), body].concat();
                let v1 = hex::encode(sign(&signed).finalize().into_bytes());
                vec![("stripe-signature", format!("t={at},v1={v1}"))]
            }
            "polar" => {
                let key = rux_webhook_crypto::standard_webhooks_key(SECRET);
                let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("key");
                mac.update(format!("evt.{at}.").as_bytes());
                mac.update(body);
                let v1 =
                    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
                vec![
                    ("webhook-id", "evt".to_string()),
                    ("webhook-timestamp", at.to_string()),
                    ("webhook-signature", format!("v1,{v1}")),
                ]
            }
            "revolut" => {
                let signed = [format!("v1.{at_ms}.").as_bytes(), body].concat();
                let v1 = hex::encode(sign(&signed).finalize().into_bytes());
                vec![
                    ("revolut-request-timestamp", at_ms.to_string()),
                    ("revolut-signature", format!("v1={v1}")),
                ]
            }
            "airwallex" => {
                let signed = [at_ms.to_string().as_bytes(), body].concat();
                vec![
                    ("x-timestamp", at_ms.to_string()),
                    (
                        "x-signature",
                        hex::encode(sign(&signed).finalize().into_bytes()),
                    ),
                ]
            }
            "mercado_pago" => {
                let event: Value = serde_json::from_slice(body).expect("json");
                let id = event["data"]["id"].as_str().expect("resource id");
                let manifest = format!("id:{id};request-id:req;ts:{at_ms};");
                let v1 = hex::encode(sign(manifest.as_bytes()).finalize().into_bytes());
                vec![
                    ("x-request-id", "req".to_string()),
                    ("x-signature", format!("ts={at_ms},v1={v1}")),
                ]
            }
            "paypal" => [
                "paypal-transmission-id",
                "paypal-transmission-time",
                "paypal-cert-url",
                "paypal-auth-algo",
                "paypal-transmission-sig",
            ]
            .map(|name| (name, "checked by the api mock".to_string()))
            .to_vec(),
            _ => vec![(
                "x-signature",
                hex::encode(sign(body).finalize().into_bytes()),
            )],
        }
    }

    async fn webhook(&self, event: &Value) -> StatusCode {
        let body = event.to_string();
        let mut uri = format!("/webhook/{}", self.provider);
        if self.provider == "mercado_pago" {
            uri = format!(
                "{uri}?data.id={}",
                event["data"]["id"].as_str().expect("id")
            );
        }
        let mut request = Request::builder().method("POST").uri(uri);
        for (name, value) in self.signature(body.as_bytes()) {
            request = request.header(name, value);
        }
        let request = request.body(Body::from(body)).expect("request");
        self.app
            .clone()
            .oneshot(request)
            .await
            .expect("response")
            .status()
    }

    async fn delivers(&self, event: Value) {
        assert_eq!(self.webhook(&event).await, StatusCode::OK, "{event}");
    }

    fn restart(&mut self) {
        self.state.gate_store = Arc::new(rux_request_gate::InMemoryStore::default());
        self.app = app_for(&self.state);
    }

    async fn subscriptions(&self) -> Vec<subscription::Model> {
        subscription::Entity::find()
            .all(&self.state.sea_db)
            .await
            .expect("subscriptions")
    }

    async fn only_subscription(&self) -> subscription::Model {
        let mut rows = self.subscriptions().await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.remove(0)
    }

    async fn status(&self) -> SubscriptionStatus {
        self.only_subscription().await.status
    }

    async fn has_access(&self) -> bool {
        let row = self.only_subscription().await;
        row.status == SubscriptionStatus::Active
            && row
                .current_period_end
                .is_some_and(|end| end.timestamp() > now())
    }

    async fn admin_cancel(&self, immediately: bool) -> StatusCode {
        let id = self.only_subscription().await.id;
        let body = json!({ "immediately": immediately });
        send(
            &self.app,
            "POST",
            &format!("/subscription/cancel/{id}"),
            Some(&self.admin),
            Some(&body),
        )
        .await
        .0
    }
}

async fn stripe_shop() -> Shop {
    let shop = shop("stripe", "price_pro").await;
    shop.answer(
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_1", "url": "https://pay.invalid/cs_1" }),
    )
    .await;
    shop.answer(
        "GET",
        "/v1/subscriptions/sub_1",
        200,
        json!({
            "id": "sub_1",
            "status": "active",
            "items": { "data": [{ "current_period_end": now() + 30 * DAY }] }
        }),
    )
    .await;
    shop
}

fn stripe_completed(kind: &str, payment_status: &str, created: i64) -> Value {
    json!({
        "type": kind,
        "created": created,
        "data": { "object": {
            "id": "cs_1",
            "object": "checkout.session",
            "mode": "subscription",
            "status": "complete",
            "payment_status": payment_status,
            "subscription": "sub_1",
            "customer": "cus_1"
        }}
    })
}

fn stripe_paid(created: i64) -> Value {
    stripe_completed("checkout.session.completed", "paid", created)
}

fn stripe_subscription(kind: &str, status: &str, created: i64) -> Value {
    json!({
        "type": format!("customer.subscription.{kind}"),
        "created": created,
        "data": { "object": {
            "id": "sub_1",
            "object": "subscription",
            "status": status,
            "customer": "cus_1"
        }}
    })
}

#[tokio::test]
async fn a_stripe_payment_gets_access_once_and_the_cancellation_sticks() {
    let mut shop = stripe_shop().await;
    assert_eq!(shop.subscribe("price_pro").await, "cs_1");
    shop.restart();
    let paid_at = now();

    shop.delivers(stripe_completed(
        "checkout.session.completed",
        "unpaid",
        paid_at,
    ))
    .await;
    assert!(shop.subscriptions().await.is_empty(), "unpaid got access");

    let paid = stripe_completed("checkout.session.async_payment_succeeded", "paid", paid_at);
    shop.delivers(paid.clone()).await;
    assert!(shop.has_access().await);
    shop.restart();
    shop.delivers(paid).await;
    assert!(shop.has_access().await);

    shop.delivers(stripe_subscription("deleted", "canceled", paid_at + 10))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
    shop.delivers(stripe_subscription("updated", "active", paid_at + 20))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn a_cancellation_that_overtakes_the_checkout_still_applies() {
    let shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    let paid_at = now();

    shop.delivers(stripe_subscription("deleted", "canceled", paid_at + 10))
        .await;
    shop.delivers(stripe_paid(paid_at)).await;

    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn an_older_update_delivered_late_does_not_take_access_away() {
    let shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    let paid_at = now();

    shop.delivers(stripe_paid(paid_at)).await;
    shop.delivers(stripe_subscription("updated", "past_due", paid_at - 5))
        .await;
    shop.delivers(stripe_subscription("updated", "incomplete", paid_at))
        .await;
    assert!(shop.has_access().await);
    shop.delivers(stripe_subscription("updated", "past_due", paid_at + 5))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::PastDue);
}

#[tokio::test]
async fn a_failed_grant_keeps_the_intent_for_the_retry_after_a_restart() {
    let mut shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    let db = &shop.state.sea_db;
    db.execute_unprepared(
        "CREATE TRIGGER disk_full BEFORE INSERT ON subscriptions \
         BEGIN SELECT RAISE(ABORT, 'disk full'); END",
    )
    .await
    .expect("trigger");

    let paid = stripe_paid(now());
    assert!(shop.webhook(&paid).await.is_server_error());

    shop.state
        .sea_db
        .execute_unprepared("DROP TRIGGER disk_full")
        .await
        .expect("drop trigger");
    shop.restart();
    shop.delivers(paid).await;
    assert!(shop.has_access().await);
}

#[tokio::test]
async fn an_admin_cancel_fails_loudly_or_sticks() {
    let shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    let paid_at = now();
    shop.delivers(stripe_paid(paid_at)).await;

    let refused = Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(500))
        .mount_as_scoped(&shop.server)
        .await;
    assert!(!shop.admin_cancel(true).await.is_success());
    assert!(shop.has_access().await, "a failed cancel changed the row");
    drop(refused);

    shop.answer("POST", "/v1/subscriptions/sub_1", 200, json!({}))
        .await;
    assert_eq!(shop.admin_cancel(false).await, StatusCode::OK);
    assert!(shop.only_subscription().await.cancel_at_period_end);
    assert!(shop.has_access().await, "the paid period was cut short");

    shop.answer("DELETE", "/v1/subscriptions/sub_1", 200, json!({}))
        .await;
    assert_eq!(shop.admin_cancel(true).await, StatusCode::OK);
    shop.delivers(stripe_subscription("updated", "active", paid_at + 3600))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn a_refunded_post_purchase_is_revoked() {
    let shop = shop("stripe", "price_pro").await;
    shop.answer(
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_post", "url": "https://pay.invalid/cs_post" }),
    )
    .await;
    shop.state
        .sea_db
        .execute_unprepared(
            "INSERT INTO categories (id, name, slug, color, text_color) VALUES (1, 'c', 'c', '#000', '#fff'); \
             INSERT INTO posts (id, title, slug, content, author_id, category_id) \
             VALUES (1, 't', 't', '{}', 1, 1)",
        )
        .await
        .expect("post");
    shop.state
        .sea_db
        .execute_unprepared(
            "INSERT INTO post_access (post_id, access_type, price_cents, currency) \
             VALUES (1, 'paid', 499, 'usd')",
        )
        .await
        .expect("paywall");
    shop.checkout("/checkout/post", json!({ "post_id": 1 }))
        .await;

    let completed = |session: &str, payment: &str, amount: i64| {
        json!({
            "type": "checkout.session.completed",
            "created": now(),
            "data": { "object": {
                "id": session,
                "mode": "payment",
                "payment_status": "paid",
                "payment_intent": payment,
                "amount_total": amount,
                "currency": "usd"
            }}
        })
    };
    let owned = || post_purchase::Entity::find().all(&shop.state.sea_db);
    shop.delivers(completed("cs_post", "pi_0", 1)).await;
    assert!(owned().await.expect("purchases").is_empty(), "underpaid");

    shop.delivers(completed("cs_post", "pi_1", 499)).await;
    assert_eq!(owned().await.expect("purchases").len(), 1);
    post::Entity::delete_by_id(1)
        .exec(&shop.state.sea_db)
        .await
        .expect("delete the post");
    assert_eq!(
        owned().await.expect("purchases").len(),
        1,
        "deleting a post destroyed a financial record"
    );

    let refund = |charge: &str| {
        json!({
            "type": "charge.refunded",
            "created": now(),
            "data": { "object": { "id": charge, "payment_intent": "pi_1", "metadata": {} } }
        })
    };
    shop.delivers(refund("ch_1")).await;
    let rows = owned().await.expect("purchases");
    assert_eq!(rows.len(), 1, "a refund destroyed a financial record");
    assert!(rows[0].refunded_at.is_some());

    shop.server.reset().await;
    shop.answer(
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_again", "url": "https://pay.invalid/cs_again" }),
    )
    .await;
    shop.state
        .sea_db
        .execute_unprepared(
            "INSERT INTO posts (id, title, slug, content, author_id, category_id) \
             VALUES (1, 't', 't', '{}', 1, 1); \
             INSERT OR IGNORE INTO post_access (post_id, access_type, price_cents, currency) \
             VALUES (1, 'paid', 499, 'usd')",
        )
        .await
        .expect("post again");
    shop.checkout("/checkout/post", json!({ "post_id": 1 }))
        .await;
    shop.delivers(completed("cs_again", "pi_2", 499)).await;
    shop.delivers(refund("ch_replayed")).await;
    let rows = owned().await.expect("purchases");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].refunded_at.is_none(), "bought again");
    let payments = payment::Entity::find().all(&shop.state.sea_db).await;
    let refunded = payments
        .expect("payments")
        .into_iter()
        .filter(|p| p.status == PaymentStatus::Refunded)
        .count();
    assert_eq!(refunded, 1);
}

fn lemon(name: &str, session: &str, id: &str, attributes: Value) -> Value {
    json!({
        "meta": { "event_name": name, "custom_data": { "checkout_ref": session } },
        "data": { "id": id, "attributes": attributes }
    })
}

fn lemon_subscription(status: &str, variant: i64, updated_at: i64) -> Value {
    json!({
        "status": status,
        "order_id": 9001,
        "variant_id": variant,
        "renews_at": rfc3339(now() + 30 * DAY),
        "updated_at": rfc3339(updated_at)
    })
}

async fn lemon_shop() -> Shop {
    let shop = shop("lemon_squeezy", "4242").await;
    shop.answer(
        "POST",
        "/v1/checkouts",
        200,
        json!({ "data": { "id": "ls_checkout", "attributes": { "url": "https://pay.invalid" } } }),
    )
    .await;
    shop
}

#[tokio::test]
async fn a_lemon_squeezy_order_is_matched_by_reference_and_its_end_sticks() {
    let shop = lemon_shop().await;
    let session = shop.subscribe("4242").await;
    let paid_at = now();
    let order = json!({
        "status": "paid",
        "first_order_item": { "variant_id": 4242 },
        "updated_at": rfc3339(paid_at)
    });
    shop.delivers(lemon("order_created", &session, "9001", order))
        .await;
    let created = lemon_subscription("active", 4242, paid_at + 1);
    shop.delivers(lemon("subscription_created", &session, "77", created))
        .await;
    assert!(shop.has_access().await);
    assert_eq!(
        shop.only_subscription()
            .await
            .provider_subscription_id
            .as_deref(),
        Some("77")
    );

    let mut cancelled = lemon_subscription("cancelled", 4242, paid_at + 10);
    cancelled["cancelled"] = json!(true);
    cancelled["ends_at"] = cancelled["renews_at"].clone();
    shop.delivers(lemon("subscription_cancelled", &session, "77", cancelled))
        .await;
    assert!(shop.has_access().await, "the paid period was cut short");
    assert!(shop.only_subscription().await.cancel_at_period_end);

    let mut lapsed = lemon_subscription("cancelled", 4242, paid_at + 15);
    lapsed["cancelled"] = json!(true);
    lapsed["ends_at"] = json!(rfc3339(now() - 60));
    shop.delivers(lemon("subscription_updated", &session, "77", lapsed))
        .await;
    let stale = lemon_subscription("active", 4242, paid_at + 5);
    shop.delivers(lemon("subscription_updated", &session, "77", stale))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);

    let resumed = lemon_subscription("active", 4242, paid_at + 20);
    shop.delivers(lemon("subscription_resumed", &session, "77", resumed))
        .await;
    assert!(shop.has_access().await);

    let expired = lemon_subscription("expired", 4242, paid_at + 30);
    shop.delivers(lemon("subscription_expired", &session, "77", expired))
        .await;
    let late = lemon_subscription("active", 4242, paid_at + 40);
    shop.delivers(lemon("subscription_updated", &session, "77", late))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn a_refunded_lemon_squeezy_order_stays_revoked() {
    let shop = lemon_shop().await;
    let session = shop.subscribe("4242").await;
    let paid_at = now();
    let order = |status: &str| {
        json!({
            "status": status,
            "first_order_item": { "variant_id": 4242 },
            "updated_at": rfc3339(paid_at)
        })
    };
    shop.delivers(lemon("order_created", &session, "9001", order("paid")))
        .await;
    shop.delivers(lemon("order_refunded", &session, "9001", order("refunded")))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);

    let created = lemon_subscription("active", 4242, paid_at + 1);
    shop.delivers(lemon("subscription_created", &session, "77", created))
        .await;
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn a_lemon_squeezy_reference_does_not_buy_another_product() {
    let shop = lemon_shop().await;
    let session = shop.subscribe("4242").await;

    let cheaper = lemon_subscription("active", 1, now());
    shop.delivers(lemon("subscription_created", &session, "78", cheaper))
        .await;

    assert!(shop.subscriptions().await.is_empty());
}

#[tokio::test]
async fn polar_subscription_events_reach_the_checkout_in_either_order() {
    for subscription_first in [false, true] {
        let shop = shop("polar", "prod_pro").await;
        shop.answer(
            "POST",
            "/v1/checkouts/",
            200,
            json!({ "id": "co_1", "url": "https://pay.invalid/co_1" }),
        )
        .await;
        shop.subscribe("prod_pro").await;
        let paid_at = now();
        let checkout = json!({
            "type": "checkout.updated",
            "data": { "id": "co_1", "status": "succeeded", "modified_at": rfc3339(paid_at) }
        });
        let subscription = |kind: &str, status: &str, at: i64| {
            json!({
                "type": format!("subscription.{kind}"),
                "data": {
                    "id": "sub_9",
                    "checkout_id": "co_1",
                    "status": status,
                    "current_period_end": rfc3339(now() + 30 * DAY),
                    "modified_at": rfc3339(at)
                }
            })
        };
        let mut purchase = [checkout, subscription("active", "active", paid_at)];
        if subscription_first {
            purchase.reverse();
        }
        for event in purchase {
            shop.delivers(event).await;
        }
        assert!(shop.has_access().await, "{subscription_first}");

        shop.delivers(subscription("revoked", "canceled", paid_at + 10))
            .await;
        assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
    }
}

async fn one_off_shop(provider: &'static str) -> Shop {
    let shop = shop(provider, "9999").await;
    shop.answer(
        "POST",
        "/authentication/login",
        200,
        json!({ "token": "t" }),
    )
    .await;
    shop.answer(
        "POST",
        "/checkout/preferences",
        200,
        json!({ "id": "pref", "init_point": "https://pay.invalid" }),
    )
    .await;
    for (at, id) in [
        ("/orders", "order_1"),
        ("/orders", "order_2"),
        ("/orders", "order_3"),
        ("/pa/payment_intents/create", "order_1"),
        ("/pa/payment_intents/create", "order_2"),
        ("/pa/payment_intents/create", "order_3"),
    ] {
        Mock::given(method("POST"))
            .and(path(at))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": id })))
            .up_to_n_times(1)
            .mount(&shop.server)
            .await;
    }
    shop
}

async fn one_off_paid(shop: &Shop, session: &str, payment: &str) -> Value {
    one_off_payment(shop, session, payment, 9.0, "USD").await
}

async fn one_off_payment(
    shop: &Shop,
    session: &str,
    payment: &str,
    major: f64,
    currency: &str,
) -> Value {
    match shop.provider {
        "revolut" => {
            let order = json!({
                "id": session,
                "state": "completed",
                "amount": (major * 100.0).round() as i64,
                "currency": currency
            });
            shop.answer("GET", &format!("/orders/{session}"), 200, order)
                .await;
            json!({ "event": "ORDER_COMPLETED", "order_id": session })
        }
        "airwallex" => json!({
            "id": format!("evt_{session}"),
            "name": "payment_intent.succeeded",
            "created_at": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S+0000").to_string(),
            "data": { "object": { "id": session, "amount": major, "currency": currency } }
        }),
        _ => {
            let resource = json!({
                "id": payment.parse::<i64>().expect("numeric id"),
                "status": "approved",
                "external_reference": session,
                "date_last_updated": rfc3339(now()),
                "transaction_amount": major,
                "currency_id": currency
            });
            shop.answer("GET", &format!("/v1/payments/{payment}"), 200, resource)
                .await;
            json!({ "type": "payment", "data": { "id": payment } })
        }
    }
}

#[tokio::test]
async fn a_payment_that_differs_from_the_quoted_price_grants_nothing() {
    for provider in ["revolut", "airwallex", "mercado_pago"] {
        let shop = one_off_shop(provider).await;
        for (payment, major, currency) in [("601", 1.0, "USD"), ("602", 9.0, "EUR")] {
            let session = shop.subscribe("9999").await;
            let paid = one_off_payment(&shop, &session, payment, major, currency).await;
            shop.delivers(paid).await;
            assert!(
                shop.subscriptions().await.is_empty(),
                "{provider} {major} {currency}"
            );
        }
        let kept = payment::Entity::find().all(&shop.state.sea_db).await;
        assert_eq!(kept.expect("payments").len(), 2, "{provider}");

        let session = shop.subscribe("9999").await;
        shop.delivers(one_off_paid(&shop, &session, "603").await)
            .await;
        assert!(shop.has_access().await, "{provider}");
        let kept = payment::Entity::find().all(&shop.state.sea_db).await;
        assert_eq!(kept.expect("payments").len(), 3, "{provider}");
    }
}

#[tokio::test]
async fn a_one_off_plan_checkout_gets_one_period_per_payment() {
    for provider in ["revolut", "airwallex", "mercado_pago"] {
        let shop = one_off_shop(provider).await;
        let session = shop.subscribe("9999").await;
        let mut paid = one_off_paid(&shop, &session, "555").await;
        shop.delivers(paid.clone()).await;
        assert!(shop.has_access().await, "{provider}");
        let row = shop.only_subscription().await;
        assert!(row.cancel_at_period_end, "{provider} does not renew");
        let end = row.current_period_end.expect("end").timestamp();
        assert!((now() + 27 * DAY..now() + 32 * DAY).contains(&end));

        paid["redelivered"] = json!(true);
        shop.delivers(paid).await;
        let replayed = shop.only_subscription().await.current_period_end;
        assert_eq!(replayed.map(|at| at.timestamp()), Some(end), "{provider}");

        let again = shop.subscribe("9999").await;
        assert_ne!(again, session);
        shop.delivers(one_off_paid(&shop, &again, "556").await)
            .await;
        let rows = shop.subscriptions().await;
        let ends = rows.iter().filter_map(|r| r.current_period_end);
        let latest = ends.max().expect("end").timestamp();
        assert!(latest > end + 27 * DAY, "{provider} lost paid days");
    }
}

#[tokio::test]
async fn the_billing_migration_boots_over_existing_duplicate_rows() {
    let state = reading_common::state().await;
    let db = &state.sea_db;
    let schema = Schema::new(sea_orm::DbBackend::Sqlite);
    let existing = schema.create_table_from_entity(plan::Entity);
    db.execute(db.get_database_backend().build(&existing))
        .await
        .expect("table from before the migration");
    db.execute_unprepared(
        "INSERT INTO plans (name, slug, price_cents, currency, interval, trial_days, is_active, \
         sort_order, created_at, updated_at) VALUES \
         ('a', 'twice', 1, 'usd', 'monthly', 0, 1, 0, '2019-01-01', '2019-01-01'), \
         ('b', 'twice', 2, 'usd', 'monthly', 0, 1, 0, '2019-01-01', '2019-01-01')",
    )
    .await
    .expect("duplicate rows");

    Migrator::up(db, None).await.expect("boots over duplicates");
    Migrator::down(db, Some(1)).await.expect("down");
    Migrator::up(db, None).await.expect("up again");

    let rows = db
        .query_all(Statement::from_string(
            db.get_database_backend(),
            "SELECT name FROM plans ORDER BY price_cents",
        ))
        .await
        .expect("plans");
    assert_eq!(rows.len(), 2);
}

#[tokio::test]
async fn admin_inserts_work_on_the_migrated_schema_and_duplicates_conflict() {
    let shop = shop("stripe", "price_pro").await;
    let code = json!({ "code": "half", "discount_type": "percentage", "discount_value": 50 });
    let new_plan = json!({
        "name": "Year", "slug": "year", "price_cents": 900, "currency": "usd", "interval": "yearly"
    });
    for (uri, body) in [("/discount/create", code), ("/plan/create", new_plan)] {
        let admin = Some(shop.admin.as_str());
        let first = send(&shop.app, "POST", uri, admin, Some(&body)).await;
        assert_eq!(first.0, StatusCode::OK, "{uri} {}", first.1);
        let second = send(&shop.app, "POST", uri, admin, Some(&body)).await;
        assert_eq!(second.0, StatusCode::CONFLICT, "{uri} {}", second.1);
    }
}

fn paypal_event(kind: &str, status: &str, at: i64, next_billing: Option<i64>) -> Value {
    let mut resource = json!({ "id": "I-SUB1", "status": status });
    if let Some(next) = next_billing {
        resource["billing_info"] = json!({ "next_billing_time": rfc3339(next) });
    }
    json!({ "event_type": kind, "create_time": rfc3339(at), "resource": resource })
}

#[tokio::test]
async fn a_cancelled_paypal_subscription_keeps_the_paid_period() {
    let shop = shop("paypal", "P-PLAN").await;
    shop.answer(
        "POST",
        "/v1/oauth2/token",
        200,
        json!({ "access_token": "t", "expires_in": 3600 }),
    )
    .await;
    shop.answer(
        "POST",
        "/v1/notifications/verify-webhook-signature",
        200,
        json!({ "verification_status": "SUCCESS" }),
    )
    .await;
    shop.answer(
        "POST",
        "/v1/billing/subscriptions",
        201,
        json!({ "id": "I-SUB1", "links": [{ "rel": "approve", "href": "https://pay.invalid" }] }),
    )
    .await;
    shop.answer(
        "POST",
        "/v1/billing/subscriptions/I-SUB1/cancel",
        422,
        json!({}),
    )
    .await;
    shop.answer(
        "GET",
        "/v1/billing/subscriptions/I-SUB1",
        200,
        json!({ "id": "I-SUB1", "status": "CANCELLED" }),
    )
    .await;
    shop.subscribe("P-PLAN").await;
    let paid_at = now();
    let paid_until = paid_at + 30 * DAY;

    shop.delivers(paypal_event(
        "BILLING.SUBSCRIPTION.ACTIVATED",
        "ACTIVE",
        paid_at,
        Some(paid_until),
    ))
    .await;
    assert!(shop.has_access().await);

    for (offset, kind) in [(10, "CANCELLED"), (20, "UPDATED")] {
        let kind = format!("BILLING.SUBSCRIPTION.{kind}");
        shop.delivers(paypal_event(&kind, "CANCELLED", paid_at + offset, None))
            .await;
        let row = shop.only_subscription().await;
        assert!(shop.has_access().await, "{kind} cut the paid period short");
        assert!(row.cancel_at_period_end, "{kind}");
        let end = row.current_period_end.expect("end").timestamp();
        assert_eq!(end, paid_until, "{kind}");
    }

    assert_eq!(shop.admin_cancel(false).await, StatusCode::OK);
    assert!(shop.has_access().await);
}

#[tokio::test]
async fn webhooks_for_an_erased_account_write_no_personal_data_back() {
    let shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    shop.state
        .sea_db
        .execute_unprepared(
            "UPDATE users SET email = 'erased-' || id || '@erased.invalid' \
             WHERE id IN (SELECT user_id FROM billing_checkout_intents)",
        )
        .await
        .expect("erase the buyer");

    let refused = Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(500))
        .mount_as_scoped(&shop.server)
        .await;
    let paid = stripe_paid(now());
    assert_eq!(shop.webhook(&paid).await, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
    drop(refused);

    Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&shop.server)
        .await;
    shop.delivers(paid).await;
    shop.delivers(stripe_subscription("updated", "active", now()))
        .await;
    shop.delivers(json!({
        "type": "invoice.payment_succeeded",
        "created": now(),
        "data": { "object": {
            "customer": "cus_1", "subscription": "sub_1", "payment_intent": "pi_9"
        }}
    }))
    .await;

    let row = shop.only_subscription().await;
    assert_eq!(row.status, SubscriptionStatus::Canceled);
    assert_eq!(row.provider_customer_id, None);
    assert_eq!(row.metadata, None);
    let payments = payment::Entity::find().all(&shop.state.sea_db).await;
    let payments = payments.expect("payments");
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0].metadata, None);
}

#[tokio::test]
async fn a_checkout_without_an_intent_cancels_only_for_an_erased_account() {
    let shop = stripe_shop().await;
    Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&shop.server)
        .await;
    shop.subscribe("price_pro").await;
    let intents = billing_checkout_intent::Entity::find()
        .all(&shop.state.sea_db)
        .await
        .expect("intents");
    let buyer = intents[0].user_id;
    shop.state
        .sea_db
        .execute_unprepared("DELETE FROM billing_checkout_intents")
        .await
        .expect("purge");
    let paid = |user_id: i32| {
        let mut event = stripe_paid(now());
        event["data"]["object"]["metadata"] = json!({ "user_id": user_id.to_string() });
        event
    };

    shop.delivers(paid(buyer)).await;
    shop.delivers(paid(987_654)).await;
    shop.state
        .sea_db
        .execute_unprepared(&format!(
            "UPDATE users SET email = 'erased-{buyer}@erased.invalid' WHERE id = {buyer}"
        ))
        .await
        .expect("erase the buyer");
    let mut late = paid(buyer);
    late["redelivered"] = json!(true);
    shop.delivers(late.clone()).await;
    late["redelivered"] = json!(2);
    shop.delivers(late).await;
    assert!(shop.subscriptions().await.is_empty());
}

#[tokio::test]
async fn cancelling_everything_for_a_user_reports_failures_and_repeats_safely() {
    let shop = stripe_shop().await;
    shop.subscribe("price_pro").await;
    shop.delivers(stripe_paid(now())).await;
    let user_id = shop.only_subscription().await.user_id;
    let cancel =
        || cancel_live_subscriptions(&shop.state.sea_db, &shop.state.billing_router, user_id);

    let refused = Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(500))
        .mount_as_scoped(&shop.server)
        .await;
    let failed = cancel().await.expect("rows");
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(shop.status().await, SubscriptionStatus::Active);
    drop(refused);

    Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&shop.server)
        .await;
    for _ in 0..2 {
        assert!(cancel().await.expect("rows").is_empty());
    }
    assert_eq!(shop.status().await, SubscriptionStatus::Canceled);
}
