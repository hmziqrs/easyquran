mod reading_common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::{middleware, Extension};
use axum_client_ip::ClientIpSource;
use migration::{Migrator, MigratorTrait};

use reading_common::{harness, router_with_state, send, state, Harness};
use ruxlog::db::sea_models::newsletter_subscriber::{
    Entity as Subscriber, NewSubscriber, SubscriberStatus,
};
use ruxlog::middlewares::client_ip::resolve_client_ip;
use ruxlog::modules::newsletter_v1;
use ruxlog::services::mail::provider::{MailError, MailProvider, OutboundEmail, SendReceipt};
use ruxlog::services::mail::router::MailRouterLimits;
use ruxlog::services::mail::MailRouter;
use ruxlog::utils::code_hash::hash_code;
use ruxlog::AppState;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{json, Value};
use tower::ServiceExt;

#[derive(Default)]
struct CapturedMail {
    sent: Mutex<Vec<OutboundEmail>>,
}

#[async_trait]
impl MailProvider for CapturedMail {
    fn provider_name(&self) -> &'static str {
        "capture"
    }

    async fn send(&self, msg: OutboundEmail) -> Result<SendReceipt, MailError> {
        self.sent.lock().unwrap().push(msg);
        Ok(SendReceipt {
            delivered: 1,
            ..SendReceipt::default()
        })
    }
}

impl CapturedMail {
    async fn first_to(&self, to: &str) -> OutboundEmail {
        for _ in 0..200 {
            let found = self
                .sent
                .lock()
                .unwrap()
                .iter()
                .find(|m| m.to == to)
                .cloned();
            if let Some(msg) = found {
                return msg;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no mail reached the test provider for {to}");
    }

    fn count_to(&self, to: &str) -> usize {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.to == to)
            .count()
    }
}

async fn newsletter_app() -> (axum::Router, AppState, Arc<CapturedMail>) {
    let mut state = state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    let mail = Arc::new(CapturedMail::default());
    let providers: HashMap<String, Arc<dyn MailProvider>> =
        [("capture".to_string(), mail.clone() as Arc<dyn MailProvider>)]
            .into_iter()
            .collect();
    state.mailer = Arc::new(MailRouter::new(
        providers,
        "capture".to_string(),
        state.gate_store.clone(),
        state.sea_db.clone(),
        MailRouterLimits::default(),
        true,
    ));
    let routes = newsletter_v1::routes()
        .layer(middleware::from_fn(resolve_client_ip))
        .layer(Extension(ClientIpSource::CfConnectingIp));
    (router_with_state(state.clone(), routes), state, mail)
}

async fn subscribe(app: &axum::Router, email: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method("POST")
        .uri("/subscribe")
        .header("content-type", "application/json")
        .header("cf-connecting-ip", "203.0.113.40")
        .body(Body::from(json!({ "email": email }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn confirm_token_in(msg: &OutboundEmail) -> String {
    let html = msg.html.clone().expect("confirmation mail has a body");
    let after = html.split("&token=").nth(1).expect("link carries a token");
    after.split('"').next().unwrap().to_string()
}

async fn status_by_email(state: &AppState, email: &str) -> SubscriberStatus {
    Subscriber::find()
        .filter(ruxlog::db::sea_models::newsletter_subscriber::Column::Email.eq(email))
        .one(&state.sea_db)
        .await
        .unwrap()
        .unwrap()
        .status
}

#[tokio::test]
async fn subscribing_a_confirmed_address_keeps_it_confirmed_and_answers_like_a_new_one() {
    let (app, state, mail) = newsletter_app().await;
    Subscriber::create(
        &state.sea_db,
        NewSubscriber {
            email: "reader@optin.test".to_string(),
            status: SubscriberStatus::Confirmed,
            token: "stored-hash-placeholder".to_string(),
        },
    )
    .await
    .expect("subscriber inserted");

    let existing = subscribe(&app, "reader@optin.test").await;
    let fresh = subscribe(&app, "new@optin.test").await;

    assert_eq!(existing, fresh, "the answer must not reveal the status");
    assert_eq!(fresh.0, StatusCode::CREATED);
    mail.first_to("new@optin.test").await;
    assert_eq!(mail.count_to("reader@optin.test"), 0);
    assert_eq!(
        status_by_email(&state, "reader@optin.test").await,
        SubscriberStatus::Confirmed
    );
}

#[tokio::test]
async fn a_second_subscribe_does_not_kill_the_link_already_delivered() {
    let (app, state, mail) = newsletter_app().await;
    subscribe(&app, "twice@optin.test").await;
    let token = confirm_token_in(&mail.first_to("twice@optin.test").await);
    subscribe(&app, "twice@optin.test").await;

    let req = json!({ "email": "twice@optin.test", "token": token });
    let (status, _) = send(&app, "POST", "/confirm", None, Some(&req)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        status_by_email(&state, "twice@optin.test").await,
        SubscriberStatus::Confirmed
    );
}

#[tokio::test]
async fn an_unsubscribed_address_stays_out_when_an_old_link_is_clicked() {
    let (app, state, mail) = newsletter_app().await;
    subscribe(&app, "gone@optin.test").await;
    let token = confirm_token_in(&mail.first_to("gone@optin.test").await);
    let req = json!({ "email": "gone@optin.test", "token": token });
    let (status, _) = send(&app, "POST", "/unsubscribe", None, Some(&req)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(&app, "POST", "/confirm", None, Some(&req)).await;

    assert!(status.is_client_error(), "confirm refused: {status}");
    assert_eq!(
        status_by_email(&state, "gone@optin.test").await,
        SubscriberStatus::Unsubscribed
    );
}

async fn confirmed_subscriber(h: &Harness, email: &str) -> i32 {
    let row = Subscriber::create(
        &h.state.sea_db,
        NewSubscriber {
            email: email.to_string(),
            status: SubscriberStatus::Confirmed,
            token: "stored-hash-placeholder".to_string(),
        },
    )
    .await
    .expect("subscriber inserted");
    row.id
}

fn one_click_token(h: &Harness, id: i32) -> String {
    hash_code(&h.state.secret_key, &format!("newsletter-unsubscribe:{id}"))
}

async fn status_of(h: &Harness, id: i32) -> SubscriberStatus {
    Subscriber::find_by_id(id)
        .one(&h.state.sea_db)
        .await
        .unwrap()
        .unwrap()
        .status
}

#[tokio::test]
async fn one_click_unsubscribe_answers_200_for_unknown_and_wrong_tokens() {
    let h = harness(axum::Router::new().nest("/newsletter/v1", newsletter_v1::routes())).await;
    let id = confirmed_subscriber(&h, "reader@one-click.test").await;

    let uri = format!("/newsletter/v1/unsubscribe/{id}/not-the-token");
    let (status, _) = send(&h.app, "POST", &uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_of(&h, id).await, SubscriberStatus::Confirmed);

    let (status, body) = send(
        &h.app,
        "POST",
        "/newsletter/v1/unsubscribe/999999/whatever",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "unknown id still 200");
    assert!(body.get("message").is_some());

    let (status, _) = send(
        &h.app,
        "POST",
        "/newsletter/v1/unsubscribe/abc/x",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "non-numeric id still 200");
}

#[tokio::test]
async fn one_click_unsubscribe_with_right_token_unsubscribes() {
    let h = harness(axum::Router::new().nest("/newsletter/v1", newsletter_v1::routes())).await;
    let id = confirmed_subscriber(&h, "leaving@one-click.test").await;
    let token = one_click_token(&h, id);

    let uri = format!("/newsletter/v1/unsubscribe/{id}/{token}");
    let (status, _) = send(&h.app, "POST", &uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_of(&h, id).await, SubscriberStatus::Unsubscribed);
}
