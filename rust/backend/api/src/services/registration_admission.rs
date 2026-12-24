use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::Duration;

use chrono::{DateTime, Utc};
use rux_request_gate::{canonical_unit_key, InMemoryStore, RateLimitStore};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter};

use crate::db::sea_models::{post_comment, user};
use crate::error::{ErrorCode, ErrorResponse};
use crate::services::write_ceiling::secs_until_midnight_utc;

pub const FRESH_ACCOUNT_SECS: i64 = 86_400;

pub const CREATION_GLOBAL_KEY: &str = "create:global";

const DISPOSABLE_DOMAINS: &str = include_str!("disposable_domains.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreationCaps {
    pub per_ip_daily: u64,
    pub global_daily: u64,
}

impl CreationCaps {
    pub fn configured() -> Self {
        let admission = crate::config::settings::admission();
        Self {
            per_ip_daily: admission.registrations_per_ip_daily,
            global_daily: admission.registrations_global_daily,
        }
    }
}

#[derive(Clone, Copy)]
pub struct CreationSite<'a> {
    pub store: &'a InMemoryStore,
    pub ip: &'a str,
}

fn ip_bucket(ip: &str) -> String {
    match ip.parse() {
        Ok(address) => canonical_unit_key(address),
        Err(_) => ip.to_string(),
    }
}

pub fn creation_ip_key(ip: &str) -> String {
    format!("create:ip:{}", ip_bucket(ip))
}

pub fn anonymous_session_ip_key(ip: &str) -> String {
    format!("csrf-session:ip:{}", ip_bucket(ip))
}

fn refused(retry_after: u64) -> ErrorResponse {
    ErrorResponse::new(ErrorCode::RateLimited)
        .with_message(format!(
            "Too many requests. Try again in {retry_after} seconds."
        ))
        .with_retry_after(retry_after)
}

fn store_unavailable() -> ErrorResponse {
    ErrorResponse::new(ErrorCode::ServiceUnavailable)
        .with_message("Limiter unavailable (store error)")
}

async fn charge_daily(
    store: &InMemoryStore,
    key: &str,
    cap: u64,
    now: DateTime<Utc>,
) -> Result<(), ErrorResponse> {
    let window = Duration::from_secs(secs_until_midnight_utc(now));
    let (count, ttl) = store
        .incr_expire(key, window)
        .await
        .map_err(|_| store_unavailable())?;
    if count <= cap {
        return Ok(());
    }
    Err(refused(ttl.max(1)))
}

pub async fn admit_creation(
    store: &InMemoryStore,
    ip: &str,
    caps: CreationCaps,
    now: DateTime<Utc>,
) -> Result<(), ErrorResponse> {
    charge_daily(store, &creation_ip_key(ip), caps.per_ip_daily, now).await?;
    charge_daily(store, CREATION_GLOBAL_KEY, caps.global_daily, now).await
}

pub async fn admit_anonymous_session(
    store: &InMemoryStore,
    ip: &str,
    cap: u64,
    now: DateTime<Utc>,
) -> Result<(), ErrorResponse> {
    charge_daily(store, &anonymous_session_ip_key(ip), cap, now).await
}

pub const IDENTITY_PENDING_CAP: u64 = 3;

pub const IDENTITY_LIFETIME_CAP: u64 = 5;

pub async fn ensure_identity_capacity<C: ConnectionTrait>(
    db: &C,
    identity_hash: &str,
    exclude: Option<i32>,
) -> Result<(), ErrorResponse> {
    let pending = count_identity(db, identity_hash, exclude, true).await?;
    let lifetime = count_identity(db, identity_hash, exclude, false).await?;
    if pending < IDENTITY_PENDING_CAP && lifetime < IDENTITY_LIFETIME_CAP {
        return Ok(());
    }
    Err(ErrorResponse::new(ErrorCode::RateLimited)
        .with_message("Too many requests. Try again later."))
}

async fn count_identity<C: ConnectionTrait>(
    db: &C,
    identity_hash: &str,
    exclude: Option<i32>,
    pending_only: bool,
) -> Result<u64, ErrorResponse> {
    let mut query =
        user::Entity::find().filter(user::Column::VerificationIdentityHash.eq(identity_hash));
    if let Some(id) = exclude {
        query = query.filter(user::Column::Id.ne(id));
    }
    if pending_only {
        query = query.filter(user::Column::IsVerified.eq(false));
    }
    Ok(query.count(db).await?)
}

fn disposable_set() -> &'static HashSet<&'static str> {
    static SET: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
        DISPOSABLE_DOMAINS
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect()
    });
    &SET
}

pub fn is_disposable_email(email: &str) -> bool {
    let Some((_, domain)) = email.rsplit_once('@') else {
        return false;
    };
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let set = disposable_set();
    let mut rest: &str = &domain;
    loop {
        if set.contains(rest) {
            return true;
        }
        match rest.split_once('.') {
            Some((_, parent)) => rest = parent,
            None => return false,
        }
    }
}

pub fn is_fresh_account(created_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    now.signed_duration_since(created_at).num_seconds() < FRESH_ACCOUNT_SECS
}

pub fn contains_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("://") || lower.contains("www.") || lower.contains("mailto:") {
        return true;
    }
    lower.split_whitespace().any(looks_like_bare_host)
}

fn looks_like_bare_host(token: &str) -> bool {
    let trimmed = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let host = trimmed.split('/').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let tld = labels[labels.len() - 1];
    let tld_ok = (2..=24).contains(&tld.len()) && tld.chars().all(|c| c.is_ascii_alphabetic());
    let labels_ok = labels.iter().all(|label| {
        !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    tld_ok && labels_ok
}

pub async fn check_fresh_comment<C: ConnectionTrait>(
    db: &C,
    author: &user::Model,
    content: &str,
    now: DateTime<Utc>,
    is_create: bool,
) -> Result<(), ErrorResponse> {
    if !is_fresh_account(author.created_at.with_timezone(&Utc), now) {
        return Ok(());
    }
    if contains_link(content) {
        return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
            .with_message("New accounts cannot include links for their first 24 hours"));
    }
    if is_create {
        let existing = post_comment::Entity::find()
            .filter(post_comment::Column::UserId.eq(author.id))
            .count(db)
            .await?;
        if existing >= 1 {
            return Err(ErrorResponse::new(ErrorCode::OperationNotAllowed)
                .with_message("New accounts can post one comment in their first 24 hours"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, day, hour, 0, 0).unwrap()
    }

    #[test]
    fn disposable_matches_domain_and_subdomains_only() {
        assert!(is_disposable_email("someone@mailinator.com"));
        assert!(is_disposable_email("someone@Mail.YOPMAIL.com"));
        assert!(!is_disposable_email("someone@gmail.com"));
        assert!(!is_disposable_email("someone@notmailinator.com"));
        assert!(!is_disposable_email("no-at-sign"));
    }

    #[test]
    fn list_has_no_comment_or_blank_entries_leaking_in() {
        let set = disposable_set();
        assert!(set.len() >= 10);
        assert!(set.iter().all(|d| !d.is_empty() && !d.starts_with('#')));
    }

    #[test]
    fn fresh_window_is_24_hours() {
        let created = at(6, 0);
        assert!(is_fresh_account(created, at(6, 23)));
        assert!(!is_fresh_account(created, at(7, 0)));
    }

    #[test]
    fn link_detection_flags_urls_and_bare_hosts() {
        assert!(contains_link("see https://example.com/x"));
        assert!(contains_link("go to www.example.org"));
        assert!(contains_link("visit example.com today"));
        assert!(contains_link("(bit.ly/abc)"));
        assert!(!contains_link("a plain comment about the surah"));
        assert!(!contains_link("e.g. this"));
        assert!(contains_link("ends with example.com."));
    }

    #[tokio::test]
    async fn creation_cap_refuses_past_per_ip_cap() {
        let store = InMemoryStore::default();
        let caps = CreationCaps {
            per_ip_daily: 3,
            global_daily: 100,
        };
        for _ in 0..3 {
            admit_creation(&store, "203.0.113.9", caps, at(6, 12))
                .await
                .unwrap();
        }
        let err = admit_creation(&store, "203.0.113.9", caps, at(6, 12))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::RateLimited);
        assert!(err.retry_after.is_some_and(|s| s >= 1));
        admit_creation(&store, "198.51.100.4", caps, at(6, 12))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn global_ceiling_refuses_across_addresses() {
        let store = InMemoryStore::default();
        let caps = CreationCaps {
            per_ip_daily: 50,
            global_daily: 4,
        };
        for n in 0..4 {
            admit_creation(&store, &format!("192.0.2.{n}"), caps, at(6, 12))
                .await
                .unwrap();
        }
        let err = admit_creation(&store, "192.0.2.200", caps, at(6, 12))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::RateLimited);
    }

    #[tokio::test]
    async fn concurrent_burst_admits_exactly_the_cap() {
        let store = std::sync::Arc::new(InMemoryStore::default());
        let caps = CreationCaps {
            per_ip_daily: 7,
            global_daily: 1_000,
        };
        let mut tasks = Vec::new();
        for _ in 0..40 {
            let store = store.clone();
            tasks.push(tokio::spawn(async move {
                admit_creation(&store, "203.0.113.50", caps, at(6, 12))
                    .await
                    .is_ok()
            }));
        }
        let mut admitted = 0;
        for task in tasks {
            if task.await.unwrap() {
                admitted += 1;
            }
        }
        assert_eq!(admitted, 7);
    }

    #[tokio::test]
    async fn anonymous_session_cap_refuses_next_session() {
        let store = InMemoryStore::default();
        for _ in 0..2 {
            admit_anonymous_session(&store, "203.0.113.77", 2, at(6, 9))
                .await
                .unwrap();
        }
        let err = admit_anonymous_session(&store, "203.0.113.77", 2, at(6, 9))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::RateLimited);
    }

    #[test]
    fn creation_keys_are_per_ip_and_global() {
        assert_eq!(creation_ip_key("203.0.113.1"), "create:ip:203.0.113.1/32");
        assert_eq!(
            creation_ip_key("2001:db8:1:2:aaaa::1"),
            creation_ip_key("2001:db8:1:2:bbbb::2")
        );
        assert_ne!(creation_ip_key("a"), CREATION_GLOBAL_KEY);
    }
}
