use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use axum_client_ip::ClientIp;
use axum_macros::debug_handler;
use rux_request_gate::canonical_unit_key;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::json;
use subtle::ConstantTimeEq;
use tracing::{error, info, instrument, warn};
use uuid::Uuid;

use crate::{
    db::sea_models::newsletter_subscriber::{
        Column as SubscriberColumn, Entity as SubscriberEntity, SubscriberStatus,
    },
    error::{ErrorCode, ErrorResponse},
    extractors::ValidatedJson,
    services::{
        abuse_limiter::{limiter, AbuseLimiterConfig},
        audit::{self, AuditAction, AuditEvent},
        auth::AuthSession,
        mail::{
            mail_error_kind,
            provider::{TEMPLATE_NEWSLETTER, TEMPLATE_NEWSLETTER_CONFIRMATION},
        },
    },
    AppState,
};

use super::validator::{
    V1ListSubscribersQuery, V1SendNewsletterPayload, V1SubscribePayload, V1UnsubscribePayload,
};

const NEWSLETTER_PACE: std::time::Duration = std::time::Duration::from_millis(1300);
const NEWSLETTER_MAX_THROTTLE_RETRIES: u8 = 2;

fn email_domain(email: &str) -> &str {
    email.split('@').nth(1).unwrap_or("unknown")
}

fn confirm_token(secret: &[u8], email: &str) -> String {
    crate::utils::code_hash::hash_code(secret, &format!("newsletter-confirm:{email}"))
}

fn token_hash(secret: &[u8], token: &str) -> String {
    crate::utils::code_hash::hash_code(secret, &format!("newsletter-token:{token}"))
}

fn one_click_token(secret: &[u8], subscriber_id: i32) -> String {
    crate::utils::code_hash::hash_code(secret, &format!("newsletter-unsubscribe:{subscriber_id}"))
}

async fn send_mail(
    mailer: &crate::services::mail::MailRouter,
    template: &'static str,
    to_email: &str,
    subject: &str,
    html: Option<&str>,
    text: Option<&str>,
    list_unsubscribe: Option<String>,
) -> Result<(), crate::services::mail::MailError> {
    use crate::services::mail::{MailProvider, OutboundEmail};

    let msg = OutboundEmail {
        to: to_email.to_string(),
        subject: subject.to_string(),
        html: html.map(|s| s.to_string()),
        text: text.map(|s| s.to_string()),
        template: Some(template),
        list_unsubscribe,
    };
    mailer.send(msg).await.map(|_| ())
}

#[debug_handler]
#[instrument(skip(state, client_ip, payload), fields(email_domain = %email_domain(&payload.email)))]
pub async fn subscribe(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    payload: ValidatedJson<V1SubscribePayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let email = payload.email.trim().to_lowercase();
    let token = confirm_token(&state.secret_key, &email);

    let key = format!("newsletter:subscribe:{}", email);
    let config = AbuseLimiterConfig {
        temp_block_attempts: 5,
        temp_block_range: 60,
        temp_block_duration: 60 * 60,
        block_retry_limit: 20,
        block_range: 24 * 60 * 60,
        block_duration: 24 * 60 * 60,
    };
    limiter(&state.gate_store, &key, config).await?;

    limiter(
        &state.gate_store,
        &format!("newsletter:subscribe:ip:{}", canonical_unit_key(client_ip)),
        AbuseLimiterConfig {
            temp_block_attempts: 20,
            temp_block_range: 60,
            temp_block_duration: 60 * 60,
            block_retry_limit: 200,
            block_range: 24 * 60 * 60,
            block_duration: 24 * 60 * 60,
        },
    )
    .await?;

    let stored = token_hash(&state.secret_key, &token);
    let awaiting_confirmation =
        SubscriberEntity::request_confirmation(&state.sea_db, &email, stored)
            .await
            .inspect_err(|err| {
                error!(email_domain = %email_domain(&email), "Failed to create newsletter subscription: {}", err);
            })?;

    if awaiting_confirmation {
        info!(email_domain = %email_domain(&email), "Newsletter confirmation requested");
        let confirm_url = format!(
            "{}/newsletter/confirm#email={}&token={}",
            state.settings.site.url.trim_end_matches('/'),
            urlencoding::encode(&email),
            urlencoding::encode(&token)
        );
        spawn_confirmation_mail(state.mailer.clone(), email, confirm_url);
    }

    let body = json!({ "message": "Please check your email to confirm your subscription" });
    Ok((StatusCode::CREATED, Json(body)))
}

fn spawn_confirmation_mail(
    mailer: std::sync::Arc<crate::services::mail::MailRouter>,
    email: String,
    confirm_url: String,
) {
    tokio::spawn(async move {
        let html = format!(
            "<p>Thanks for subscribing!</p><p>Please confirm your subscription by clicking the link below:</p><p><a href=\"{0}\">{0}</a></p>",
            confirm_url
        );
        let subject = "Confirm your subscription";
        let sent = send_mail(
            &mailer,
            TEMPLATE_NEWSLETTER_CONFIRMATION,
            &email,
            subject,
            Some(&html),
            None,
            None,
        )
        .await;
        if let Err(err) = sent {
            warn!(
                email_domain = %email_domain(&email),
                error_kind = mail_error_kind(&err),
                "Newsletter confirmation mail not sent"
            );
        }
    });
}

#[debug_handler]
#[instrument(skip(state, payload), fields(email_domain = %email_domain(&payload.email)))]
pub async fn unsubscribe(
    State(state): State<AppState>,
    payload: ValidatedJson<V1UnsubscribePayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let email = payload.email.trim().to_lowercase();
    let token = payload.token.trim().to_string();

    let stored = token_hash(&state.secret_key, &token);
    match SubscriberEntity::unsubscribe(&state.sea_db, &email, Some(&stored)).await {
        Ok(Some(_)) => {
            info!(email_domain = %email_domain(&email), "Newsletter unsubscribed");
            Ok(Json(json!({ "message": "Unsubscribed successfully" })))
        }
        Ok(None) => {
            warn!(email_domain = %email_domain(&email), "Invalid unsubscribe token");
            Err(ErrorResponse::new(ErrorCode::SubscriberNotFound)
                .with_message("Invalid token or subscriber not found"))
        }
        Err(err) => {
            error!(email_domain = %email_domain(&email), "Failed to unsubscribe: {}", err);
            Err(err)
        }
    }
}

#[debug_handler]
#[instrument(skip(state, auth, payload), fields(subject = %payload.subject))]
pub async fn send(
    State(state): State<AppState>,
    auth: AuthSession,
    payload: ValidatedJson<V1SendNewsletterPayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let subject = payload.subject.clone();
    let text = payload.text.clone();
    let html = payload.html.clone();
    let state_cloned = state.clone();
    let api_base = std::env::var("API_PUBLIC_URL")
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_string())
        .filter(|v| !v.is_empty());
    let secret = state.secret_key.clone();
    audit::record(
        &state.sea_db,
        AuditEvent {
            actor_id: Some(auth.user_required()?.id),
            action: AuditAction::NewsletterSend,
            resource_id: Uuid::new_v4().to_string(),
            metadata: json!({ "subject": subject.clone() }),
        },
    )
    .await?;

    tokio::spawn(
        tracing::info_span!("newsletter_send_background", subject = %subject).in_scope(
            || async move {
                let Ok(subscribers) = SubscriberEntity::find()
                    .filter(SubscriberColumn::Status.eq(SubscriberStatus::Confirmed))
                    .all(&state_cloned.sea_db)
                    .await
                else {
                    error!("Failed to load confirmed subscribers for newsletter send");
                    tracing::Span::current().record("result", "db_error");
                    return;
                };

                let total = subscribers.len();
                info!(count = total, "Sending newsletter to subscribers");

                let mut sent = 0u64;
                let mut failed = 0u64;
                let mut throttled = 0u64;

                for sub in subscribers {
                    let unsubscribe = api_base.as_ref().map(|base| {
                        format!(
                            "{base}/newsletter/v1/unsubscribe/{}/{}",
                            sub.id,
                            one_click_token(&secret, sub.id)
                        )
                    });
                    let mut attempts = 0u8;
                    loop {
                        match send_mail(
                            &state_cloned.mailer,
                            TEMPLATE_NEWSLETTER,
                            &sub.email,
                            &subject,
                            html.as_deref(),
                            Some(&text),
                            unsubscribe.clone(),
                        )
                        .await
                        {
                            Ok(_) => {
                                sent += 1;
                                break;
                            }
                            Err(crate::services::mail::MailError::Throttled {
                                retry_after_secs,
                            }) => {
                                attempts += 1;
                                if attempts > NEWSLETTER_MAX_THROTTLE_RETRIES {
                                    throttled += 1;
                                    failed += 1;
                                    break;
                                }
                                let wait = retry_after_secs.max(1);
                                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                            }
                            Err(_) => {
                                failed += 1;
                                break;
                            }
                        }
                    }
                    tokio::time::sleep(NEWSLETTER_PACE).await;
                }

                info!(
                    sent,
                    failed, throttled, total, "Newsletter send task completed"
                );
                tracing::Span::current().record("sent", sent);
                tracing::Span::current().record("failed", failed);
                tracing::Span::current().record("result", "completed");
            },
        ),
    );

    info!("Newsletter send task spawned");

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "message": "Newsletter send queued" })),
    ))
}

#[debug_handler]
#[instrument(skip(state, _auth, payload))]
pub async fn list_subscribers(
    State(state): State<AppState>,
    _auth: AuthSession,
    payload: ValidatedJson<V1ListSubscribersQuery>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let query = payload.0.clone().into_query();

    match SubscriberEntity::find_with_query(&state.sea_db, query).await {
        Ok(result) => {
            info!(
                total = result.total,
                page = payload.page_or_default(),
                "Admin listed newsletter subscribers"
            );
            Ok(Json(json!({
                "data": result.data,
                "total": result.total,
                "per_page": SubscriberEntity::PER_PAGE,
                "page": payload.page_or_default()
            })))
        }
        Err(err) => {
            error!("Failed to list newsletter subscribers: {}", err);
            Err(err)
        }
    }
}

#[debug_handler]
#[instrument(skip(state, payload), fields(email_domain = %email_domain(&payload.email)))]
pub async fn confirm(
    State(state): State<AppState>,
    payload: ValidatedJson<V1UnsubscribePayload>,
) -> Result<impl IntoResponse, ErrorResponse> {
    let email = payload.email.trim().to_lowercase();
    let token = token_hash(&state.secret_key, payload.token.trim());

    match SubscriberEntity::confirm(&state.sea_db, &email, &token).await {
        Ok(Some(_)) => {
            info!(email_domain = %email_domain(&email), "Newsletter subscription confirmed");
            Ok(Json(json!({ "message": "Subscription confirmed" })))
        }
        Ok(None) => {
            warn!(email_domain = %email_domain(&email), "Invalid confirmation token");
            Err(ErrorResponse::new(ErrorCode::SubscriberNotFound)
                .with_message("Invalid token or subscriber not found"))
        }
        Err(err) => {
            error!(email_domain = %email_domain(&email), "Failed to confirm subscription: {}", err);
            Err(err)
        }
    }
}

#[debug_handler]
#[instrument(skip(state, token))]
pub async fn one_click_unsubscribe(
    State(state): State<AppState>,
    Path((id, token)): Path<(String, String)>,
) -> impl IntoResponse {
    if let Ok(subscriber_id) = id.parse::<i32>() {
        let expected = one_click_token(&state.secret_key, subscriber_id);
        if bool::from(expected.as_bytes().ct_eq(token.as_bytes())) {
            if let Err(err) =
                SubscriberEntity::unsubscribe_by_id(&state.sea_db, subscriber_id).await
            {
                error!("One-click unsubscribe failed: {}", err);
            }
        }
    }
    (
        StatusCode::OK,
        Json(json!({ "message": "If this address was subscribed, it is now unsubscribed." })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_domain_redacts_local_part() {
        assert_eq!(email_domain("subscriber@example.com"), "example.com");
        assert_eq!(email_domain("not-an-email"), "unknown");
    }
}
