mod reading_common;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::http::StatusCode;
use migration::{Migrator, MigratorTrait};

use reading_common::{router_with_state, send, state};
use ruxlog::modules::mail_v1;
use ruxlog::services::mail::provider::{
    canonical, MailError, MailProvider, OutboundEmail, ParsedMailEvent, SendReceipt, WebhookEvent,
    TEMPLATE_VERIFICATION,
};
use ruxlog::services::mail::router::{MailRouterLimits, GUARD_MIN_SAMPLE};
use ruxlog::services::mail::MailRouter;
use ruxlog::AppState;
use sea_orm::ConnectionTrait;
use serde_json::json;

struct BounceWebhook;

#[async_trait]
impl MailProvider for BounceWebhook {
    fn provider_name(&self) -> &'static str {
        "fake"
    }

    async fn send(&self, _msg: OutboundEmail) -> Result<SendReceipt, MailError> {
        Ok(SendReceipt {
            delivered: 1,
            ..SendReceipt::default()
        })
    }

    async fn verify_webhook(&self, _event: WebhookEvent) -> Result<ParsedMailEvent, MailError> {
        Ok(ParsedMailEvent {
            event_type: canonical::BOUNCED.to_string(),
            recipient: "gone@webhook.test".to_string(),
            message_id: None,
            diagnostic: None,
            permanent: true,
            ts: None,
            data: json!({}),
        })
    }
}

async fn send_code(state: &AppState, to: String) -> Result<SendReceipt, MailError> {
    state
        .mailer
        .send(OutboundEmail {
            to,
            subject: "Email verification code".to_string(),
            html: None,
            text: None,
            template: Some(TEMPLATE_VERIFICATION),
            list_unsubscribe: None,
        })
        .await
}

async fn run(state: &AppState, sql: &str) {
    state
        .sea_db
        .execute_unprepared(sql)
        .await
        .expect("sql runs");
}

#[tokio::test]
async fn a_failed_delivery_is_retried_and_one_bounce_counts_once() {
    let mut state = state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    let providers: HashMap<String, Arc<dyn MailProvider>> = [(
        "fake".to_string(),
        Arc::new(BounceWebhook) as Arc<dyn MailProvider>,
    )]
    .into_iter()
    .collect();
    state.mailer = Arc::new(MailRouter::new(
        providers,
        "fake".to_string(),
        state.gate_store.clone(),
        state.sea_db.clone(),
        MailRouterLimits::default(),
        true,
    ));
    let app = router_with_state(state.clone(), mail_v1::routes());
    for i in 0..GUARD_MIN_SAMPLE {
        send_code(&state, format!("user{i}@d{i}.test"))
            .await
            .expect("send accepted");
    }
    let event = json!({ "id": "bounce-1" });
    let deliver = || send(&app, "POST", "/webhook/fake", None, Some(&event));

    run(&state, "ALTER TABLE audit_logs RENAME TO audit_logs_away").await;
    let (failed, _) = deliver().await;
    assert!(failed.is_server_error(), "audit write failed: {failed}");
    run(&state, "ALTER TABLE audit_logs_away RENAME TO audit_logs").await;

    let (status, body) = deliver().await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "received": true }), "the retry is processed");
    let (status, body) = deliver().await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["duplicate"], true);

    send_code(&state, "after@after.test".to_string())
        .await
        .expect("one bounce in twenty sends must not pause mail");
}
