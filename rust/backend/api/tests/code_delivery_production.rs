mod reading_common;

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::to_bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use migration::{Migrator, MigratorTrait};
use reading_common::{seed_user, state};
use ruxlog::db::sea_models::{email_verification, forgot_password, user};
use ruxlog::extractors::ValidatedJson;
use ruxlog::modules::email_verification_v1::controller::{admin_issue_code, resend};
use ruxlog::modules::email_verification_v1::validator::V1AdminEmailVerificationUserPayload;
use ruxlog::modules::forgot_password_v1::controller::request_code;
use ruxlog::services::auth::{AuthBackend, AuthSession};
use ruxlog::services::mail::router::MailRouterLimits;
use ruxlog::services::mail::{MailError, MailProvider, MailRouter, OutboundEmail, SendReceipt};
use ruxlog::utils::code_hash::hash_code;
use ruxlog::AppState;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<String>>>);

#[async_trait]
impl MailProvider for Outbox {
    fn provider_name(&self) -> &'static str {
        "outbox"
    }

    async fn send(&self, msg: OutboundEmail) -> Result<SendReceipt, MailError> {
        self.0.lock().unwrap().push(msg.html.unwrap_or_default());
        Ok(SendReceipt {
            delivered: 1,
            ..Default::default()
        })
    }
}

impl Outbox {
    async fn next(&self) -> String {
        for _ in 0..500 {
            if let Some(mail) = self.0.lock().unwrap().pop() {
                return mail;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no mail sent");
    }
}

#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl Logs {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
}

impl Write for Logs {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Logs {
    type Writer = Logs;

    fn make_writer(&'a self) -> Logs {
        self.clone()
    }
}

fn code_in(mail: &str, len: usize, secret: &[u8], stored: &str) -> String {
    mail.as_bytes()
        .windows(len)
        .filter(|w| w.iter().all(u8::is_ascii_alphanumeric))
        .map(|w| std::str::from_utf8(w).unwrap())
        .find(|candidate| hash_code(secret, candidate) == stored)
        .expect("the mail carries the code")
        .to_string()
}

async fn signed_in(state: &AppState, account: &user::Model) -> AuthSession {
    let backend = AuthBackend::new(
        &state.sea_db,
        state.session_store.clone(),
        Arc::new(Mutex::new(HashSet::new())),
    );
    let session = tower_sessions::Session::new(None, state.session_store.clone(), None);
    let mut auth = rux_auth::AuthSession::new(backend, session).await;
    auth.login(account).await.expect("login");
    auth
}

async fn body_of(response: Response) -> String {
    assert!(response.status().is_success(), "{}", response.status());
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

async fn reset_hash(state: &AppState, user_id: i32) -> String {
    forgot_password::Entity::find()
        .filter(forgot_password::Column::UserId.eq(user_id))
        .one(&state.sea_db)
        .await
        .unwrap()
        .expect("reset code stored")
        .code_hash
}

async fn verification_hash(state: &AppState, user_id: i32) -> String {
    email_verification::Entity::find()
        .filter(email_verification::Column::UserId.eq(user_id))
        .one(&state.sea_db)
        .await
        .unwrap()
        .expect("verification code stored")
        .code_hash
}

async fn forgot(state: &AppState, email: &str) {
    request_code(
        &state.sea_db,
        state.mailer.clone(),
        &state.secret_key,
        email,
    )
    .await
    .expect("reset requested");
}

async fn resend_body(state: &AppState, account: &user::Model) -> String {
    let auth = signed_in(state, account).await;
    body_of(
        resend(State(state.clone()), auth)
            .await
            .expect("resent")
            .into_response(),
    )
    .await
}

#[tokio::test]
async fn production_sends_codes_by_mail_and_never_logs_or_echoes_them() {
    let mut state = state().await;
    Migrator::up(&state.sea_db, None).await.expect("migrations");
    let outbox = Outbox::default();
    let provider: Arc<dyn MailProvider> = Arc::new(outbox.clone());
    state.mailer = Arc::new(MailRouter::new(
        HashMap::from([("outbox".to_string(), provider)]),
        "outbox".to_string(),
        state.gate_store.clone(),
        state.sea_db.clone(),
        MailRouterLimits::default(),
        false,
    ));
    let logs = Logs::default();
    tracing_subscriber::fmt()
        .with_env_filter("ruxlog=trace")
        .with_ansi(false)
        .without_time()
        .with_writer(logs.clone())
        .init();
    let admin = seed_user(&state, "admin").await;
    let first = seed_user(&state, "first").await;
    let second = seed_user(&state, "second").await;
    let dev = seed_user(&state, "dev").await;
    let secret = state.secret_key.clone();

    std::env::set_var("APP_ENV", "production");

    forgot(&state, &first.email).await;
    let mail = outbox.next().await;
    let reset = code_in(&mail, 6, &secret, &reset_hash(&state, first.id).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!logs.take().contains(&reset), "reset code logged");

    let body = resend_body(&state, &first).await;
    let mail = outbox.next().await;
    let code = code_in(
        &mail,
        8,
        &secret,
        &verification_hash(&state, first.id).await,
    );
    assert!(!body.contains(&code), "{body}");
    assert!(!logs.take().contains(&code), "verification code logged");

    let auth = signed_in(&state, &admin).await;
    let payload = V1AdminEmailVerificationUserPayload { user_id: second.id };
    let body = body_of(
        admin_issue_code(State(state.clone()), auth, ValidatedJson(payload))
            .await
            .expect("issued")
            .into_response(),
    )
    .await;
    let mail = outbox.next().await;
    let code = code_in(
        &mail,
        8,
        &secret,
        &verification_hash(&state, second.id).await,
    );
    assert!(!body.contains(&code), "{body}");
    assert!(!logs.take().contains(&code), "issued code logged");

    std::env::set_var("APP_ENV", "development");

    forgot(&state, &dev.email).await;
    let seen = logs.take();
    let reset = seen
        .split("reset_code=")
        .nth(1)
        .and_then(|rest| rest.get(..6))
        .expect("development logs the reset code");
    assert_eq!(hash_code(&secret, reset), reset_hash(&state, dev.id).await);
    let body = resend_body(&state, &dev).await;
    assert!(body.contains("\"code\""), "{body}");
}
