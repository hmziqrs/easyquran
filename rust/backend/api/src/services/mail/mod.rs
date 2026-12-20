pub mod cloudflare;
pub mod error_map;
mod html_templates;
pub mod none;
pub mod provider;
pub mod router;
pub mod smtp;
pub mod templates;

pub use error_map::mail_error_to_response;
pub use provider::{MailError, MailProvider, OutboundEmail, SendReceipt};
pub use router::MailRouter;

pub fn mail_error_kind(err: &MailError) -> &'static str {
    match err {
        MailError::Config(_) => "config",
        MailError::ProviderApi(_) => "provider_api",
        MailError::Request(_) => "request",
        MailError::Throttled { .. } => "throttled",
        MailError::LimiterUnavailable => "limiter_unavailable",
        MailError::Suppressed => "suppressed",
        MailError::InvalidRecipient(_) => "invalid_recipient",
        MailError::WebhookVerification(_) => "webhook_verification",
        MailError::Other(_) => "other",
    }
}

use provider::{TEMPLATE_PASSWORD_RESET, TEMPLATE_VERIFICATION};

pub struct EnforcementNoticeMail<'a> {
    pub app_name: &'a str,
    pub user_name: &'a str,
    pub reason_en: &'a str,
    pub reason_ar: &'a str,
    pub expires_at: &'a str,
    pub appeal_url: Option<&'a str>,
    pub comment: bool,
}

pub async fn send_enforcement_notice(
    mailer: &MailRouter,
    email: &str,
    notice: &EnforcementNoticeMail<'_>,
) -> Result<SendReceipt, MailError> {
    let mut ctx = tera::Context::new();
    ctx.insert("app_name", notice.app_name);
    ctx.insert("user_name", notice.user_name);
    ctx.insert("reason_en", notice.reason_en);
    ctx.insert("reason_ar", notice.reason_ar);
    ctx.insert("expires_at", notice.expires_at);
    ctx.insert("appeal_url", &notice.appeal_url);
    ctx.insert("comment", &notice.comment);
    let html = templates::render("enforcement_notice", &ctx)
        .map_err(|e| MailError::Other(format!("enforcement notice template: {e}")))?;
    mailer
        .send(OutboundEmail {
            to: email.to_string(),
            subject: "Notice about your account / إشعار بخصوص حسابك".to_string(),
            html: Some(html),
            text: None,
            template: Some(provider::TEMPLATE_ENFORCEMENT_NOTICE),
            list_unsubscribe: None,
        })
        .await
}

pub async fn send_email_verification_code(
    mailer: &MailRouter,
    email: &str,
    code: &str,
) -> Result<(), MailError> {
    let body = html_templates::email_otp_html(code);
    mailer
        .send(OutboundEmail {
            to: email.to_string(),
            subject: "Email verification code".to_string(),
            html: Some(body),
            text: None,
            template: Some(TEMPLATE_VERIFICATION),
            list_unsubscribe: None,
        })
        .await?;
    Ok(())
}

pub async fn send_forgot_password_email(
    mailer: &MailRouter,
    email: &str,
    code: &str,
) -> Result<(), MailError> {
    let body = html_templates::email_otp_html(code);
    mailer
        .send(OutboundEmail {
            to: email.to_string(),
            subject: "Password reset verification code".to_string(),
            html: Some(body),
            text: None,
            template: Some(TEMPLATE_PASSWORD_RESET),
            list_unsubscribe: None,
        })
        .await?;
    Ok(())
}
