pub use sea_orm_migration::prelude::*;

mod m000001_init;
mod m000002_rate_limit_state;
mod m000003_translation_popularity;
mod m000004_auth_session_binding;
mod m000005_device_notification_oauth;
mod m000006_email_code_unique_user;
mod m000007_bookmarks;
mod m000008_bookmark_verse_unique;
mod m000009_lowercase_emails;
mod m000010_passkey_credentials;
mod m000011_device_token_ownership;
mod m000012_bookmark_context;
mod m000013_reading_sessions;
mod m000014_user_analytics;
mod m000015_newsletter_subscribers;
mod m000016_abuse_measurement;
mod m000017_sync_protocol;
mod m000018_device_registry;
mod m000019_device_keys;
mod m000021_user_preferences;
mod m000022_verification_identity;
mod m000026_email_change_pending;
mod m000030_user_ban_contract;
mod m000031_reminder_schedules;
mod m000032_user_bans_evidence_safe;
mod m000033_notice_channel;
mod m000034_appeals;
mod m000035_shared_device_check;
mod m000050_audit_logs_evidence;
mod m000060_reports;
mod m000061_case_evidence;
mod m000070_mail_budget;
mod m000100_comment_notice_hardening;
mod m000110_device_token_hygiene;
mod m000120_media_deletions;
mod m000140_media_upload_indexes;
mod m000150_retention_sweep;
mod m000160_erasure_receipts;
mod m000170_data_requests;
mod m000200_user_is_minor;
mod m000210_user_age_declared;
mod m000220_retention_sweep_indexes;
mod m000230_reset_code_attempts;
mod m000240_data_request_deferral;
mod m000260_sync_purged_and_clamped;
mod m000270_billing_durable_intents;
mod m000280_billing_tables;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m000001_init::Migration),
            Box::new(m000002_rate_limit_state::Migration),
            Box::new(m000003_translation_popularity::Migration),
            Box::new(m000004_auth_session_binding::Migration),
            Box::new(m000005_device_notification_oauth::Migration),
            Box::new(m000006_email_code_unique_user::Migration),
            Box::new(m000007_bookmarks::Migration),
            Box::new(m000008_bookmark_verse_unique::Migration),
            Box::new(m000009_lowercase_emails::Migration),
            Box::new(m000010_passkey_credentials::Migration),
            Box::new(m000011_device_token_ownership::Migration),
            Box::new(m000012_bookmark_context::Migration),
            Box::new(m000013_reading_sessions::Migration),
            Box::new(m000014_user_analytics::Migration),
            Box::new(m000015_newsletter_subscribers::Migration),
            Box::new(m000016_abuse_measurement::Migration),
            Box::new(m000017_sync_protocol::Migration),
            Box::new(m000018_device_registry::Migration),
            Box::new(m000019_device_keys::Migration),
            Box::new(m000021_user_preferences::Migration),
            Box::new(m000022_verification_identity::Migration),
            Box::new(m000026_email_change_pending::Migration),
            Box::new(m000030_user_ban_contract::Migration),
            Box::new(m000031_reminder_schedules::Migration),
            Box::new(m000032_user_bans_evidence_safe::Migration),
            Box::new(m000050_audit_logs_evidence::Migration),
            Box::new(m000033_notice_channel::Migration),
            Box::new(m000034_appeals::Migration),
            Box::new(m000035_shared_device_check::Migration),
            Box::new(m000060_reports::Migration),
            Box::new(m000061_case_evidence::Migration),
            Box::new(m000070_mail_budget::Migration),
            Box::new(m000100_comment_notice_hardening::Migration),
            Box::new(m000110_device_token_hygiene::Migration),
            Box::new(m000120_media_deletions::Migration),
            Box::new(m000140_media_upload_indexes::Migration),
            Box::new(m000150_retention_sweep::Migration),
            Box::new(m000160_erasure_receipts::Migration),
            Box::new(m000170_data_requests::Migration),
            Box::new(m000200_user_is_minor::Migration),
            Box::new(m000210_user_age_declared::Migration),
            Box::new(m000220_retention_sweep_indexes::Migration),
            Box::new(m000230_reset_code_attempts::Migration),
            Box::new(m000240_data_request_deferral::Migration),
            Box::new(m000260_sync_purged_and_clamped::Migration),
            Box::new(m000270_billing_durable_intents::Migration),
            Box::new(m000280_billing_tables::Migration),
        ]
    }
}
