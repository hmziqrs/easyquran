use chrono::Utc;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbErr, Set};
use serde_json::Value;

use crate::db::sea_models::audit_log;

pub const RETENTION_CLASS: &str = "audit_12m";
const RETENTION_SECS: i64 = 365 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditAction {
    RouteBlock,
    RouteUnblock,
    RouteDelete,
    CommentHide,
    CommentUnhide,
    CommentDelete,
    CommentFlagsClear,
    CommentNotice,
    BanCreate,
    BanRevoke,
    BanRenew,
    BanNoticeResend,
    UserDelete,
    CategoryDelete,
    MediaDelete,
    MediaSweep,
    NewsletterSend,
    SuppressionAdd,
    SuppressionDelete,
    SuppressionReview,
    MailGuardPause,
    SeedRun,
    DeviceRemove,
    DeviceTransfer,
    ReportSubmit,
    IncidentCapture,
    LegalHoldPlace,
    LegalHoldRenew,
    AlertDispatch,
    MediaModerationReject,
    MediaHashMatch,
    MediaUploadRefused,
    RetentionSweep,
    ErasureRecord,
    ErasureReplay,
    DataRequestOpen,
    DataRequestClose,
    DataRequestDefer,
    ReportStatusSet,
    AppealDecision,
}

impl AuditAction {
    pub const ALL: &[AuditAction] = &[
        Self::RouteBlock,
        Self::RouteUnblock,
        Self::RouteDelete,
        Self::CommentHide,
        Self::CommentUnhide,
        Self::CommentDelete,
        Self::CommentFlagsClear,
        Self::CommentNotice,
        Self::BanCreate,
        Self::BanRevoke,
        Self::BanRenew,
        Self::BanNoticeResend,
        Self::UserDelete,
        Self::CategoryDelete,
        Self::MediaDelete,
        Self::MediaSweep,
        Self::NewsletterSend,
        Self::SuppressionAdd,
        Self::SuppressionDelete,
        Self::SuppressionReview,
        Self::MailGuardPause,
        Self::SeedRun,
        Self::DeviceRemove,
        Self::DeviceTransfer,
        Self::ReportSubmit,
        Self::IncidentCapture,
        Self::LegalHoldPlace,
        Self::LegalHoldRenew,
        Self::AlertDispatch,
        Self::MediaModerationReject,
        Self::MediaHashMatch,
        Self::MediaUploadRefused,
        Self::RetentionSweep,
        Self::ErasureRecord,
        Self::ErasureReplay,
        Self::DataRequestOpen,
        Self::DataRequestClose,
        Self::DataRequestDefer,
        Self::ReportStatusSet,
        Self::AppealDecision,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RouteBlock => "route.block",
            Self::RouteUnblock => "route.unblock",
            Self::RouteDelete => "route.delete",
            Self::CommentHide => "comment.hide",
            Self::CommentUnhide => "comment.unhide",
            Self::CommentDelete => "comment.delete",
            Self::CommentFlagsClear => "comment.flags_clear",
            Self::CommentNotice => "comment.notice",
            Self::BanCreate => "ban.create",
            Self::BanRevoke => "ban.revoke",
            Self::BanRenew => "ban.renew",
            Self::BanNoticeResend => "ban.notice_resend",
            Self::UserDelete => "user.delete",
            Self::CategoryDelete => "category.delete",
            Self::MediaDelete => "media.delete",
            Self::MediaSweep => "media.sweep",
            Self::NewsletterSend => "newsletter.send",
            Self::SuppressionAdd => "suppression.add",
            Self::SuppressionDelete => "suppression.delete",
            Self::SuppressionReview => "suppression.review",
            Self::MailGuardPause => "mail.guard_pause",
            Self::SeedRun => "seed.run",
            Self::DeviceRemove => "device.remove",
            Self::DeviceTransfer => "device.transfer",
            Self::ReportSubmit => "report.submit",
            Self::IncidentCapture => "incident.capture",
            Self::LegalHoldPlace => "legal_hold.place",
            Self::LegalHoldRenew => "legal_hold.renew",
            Self::AlertDispatch => "alert.dispatch",
            Self::MediaModerationReject => "media.moderation_reject",
            Self::MediaHashMatch => "media.hash_match",
            Self::MediaUploadRefused => "media.upload_refused",
            Self::RetentionSweep => "retention.sweep",
            Self::ErasureRecord => "erasure.record",
            Self::ErasureReplay => "erasure.replay",
            Self::DataRequestOpen => "data_request.open",
            Self::DataRequestClose => "data_request.close",
            Self::DataRequestDefer => "data_request.defer",
            Self::ReportStatusSet => "report.status_set",
            Self::AppealDecision => "appeal.decision",
        }
    }

    pub fn resource_type(self) -> &'static str {
        match self {
            Self::RouteBlock | Self::RouteUnblock | Self::RouteDelete => "route",
            Self::CommentHide
            | Self::CommentUnhide
            | Self::CommentDelete
            | Self::CommentFlagsClear
            | Self::CommentNotice => "comment",
            Self::BanCreate | Self::BanRevoke | Self::BanRenew | Self::BanNoticeResend => {
                "user_ban"
            }
            Self::UserDelete => "user",
            Self::CategoryDelete => "category",
            Self::MediaDelete | Self::MediaSweep => "media",
            Self::NewsletterSend => "newsletter",
            Self::SuppressionAdd | Self::SuppressionDelete | Self::SuppressionReview => {
                "mail_suppression"
            }
            Self::MailGuardPause => "mail_guard",
            Self::SeedRun => "seed_run",
            Self::DeviceRemove | Self::DeviceTransfer => "device",
            Self::ReportSubmit => "report",
            Self::IncidentCapture => "case",
            Self::LegalHoldPlace | Self::LegalHoldRenew => "legal_hold",
            Self::AlertDispatch => "report",
            Self::MediaModerationReject | Self::MediaHashMatch | Self::MediaUploadRefused => {
                "media"
            }
            Self::RetentionSweep => "retention",
            Self::ErasureRecord | Self::ErasureReplay => "erasure",
            Self::DataRequestOpen | Self::DataRequestClose | Self::DataRequestDefer => {
                "data_request"
            }
            Self::ReportStatusSet => "report",
            Self::AppealDecision => "appeal",
        }
    }
}

pub struct AuditEvent {
    pub actor_id: Option<i32>,
    pub action: AuditAction,
    pub resource_id: String,
    pub metadata: Value,
}

pub async fn record<C: ConnectionTrait>(conn: &C, event: AuditEvent) -> Result<(), DbErr> {
    let now = Utc::now();
    audit_log::model::ActiveModel {
        user_id: Set(event.actor_id),
        action: Set(event.action.as_str().to_string()),
        resource_type: Set(event.action.resource_type().to_string()),
        resource_id: Set(event.resource_id),
        metadata: Set(Some(event.metadata)),
        ip_address: Set(None),
        user_agent: Set(None),
        created_at: Set(now.fixed_offset()),
        expires_at: Set(now.timestamp() + RETENTION_SECS),
        retention_class: Set(RETENTION_CLASS.to_string()),
        ..Default::default()
    }
    .insert(conn)
    .await?;
    Ok(())
}
