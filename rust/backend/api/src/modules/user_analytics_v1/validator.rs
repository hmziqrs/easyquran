use chrono::{DateTime, FixedOffset, NaiveDate};
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

fn valid_local_day(day: &str) -> Result<(), ValidationError> {
    if NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok() {
        Ok(())
    } else {
        Err(ValidationError::new("invalid_local_day")
            .with_message("localDay must be a valid YYYY-MM-DD date".into()))
    }
}

fn valid_source_id(id: &str) -> Result<(), ValidationError> {
    let charset =
        |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-');
    if id.len() <= 64 && id.chars().all(charset) {
        Ok(())
    } else {
        Err(ValidationError::new("invalid_source_id")
            .with_message("sourceId must be ≤64 chars of [a-z0-9._-]".into()))
    }
}

fn valid_client_uuid(id: &str) -> Result<(), ValidationError> {
    let ok = id.len() == 36
        && id.chars().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    if ok {
        Ok(())
    } else {
        Err(ValidationError::new("invalid_uuid").with_message("must be a dashed hex UUID".into()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct ReadingEventItem {
    #[validate(custom(function = valid_client_uuid))]
    pub id: String,
    #[validate(custom(function = valid_client_uuid))]
    pub session_id: Option<String>,
    #[validate(range(min = 1, max = 114))]
    pub surah: i32,
    #[validate(range(min = 1, max = 286))]
    pub ayah: i32,
    #[validate(custom(function = valid_source_id))]
    pub source_id: Option<String>,
    #[validate(range(min = 0, max = 3_600_000))]
    pub ms: i64,
    #[validate(custom(function = valid_local_day))]
    pub local_day: String,
    pub at: DateTime<FixedOffset>,
}

#[derive(Debug, Deserialize, Serialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct V1EventsPayload {
    pub expected_user_id: i32,
    #[validate(length(max = 100), nested)]
    pub events: Option<Vec<ReadingEventItem>>,
}

#[derive(Debug, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct V1DaysQuery {
    #[validate(custom(function = valid_local_day))]
    pub from: String,
    #[validate(custom(function = valid_local_day))]
    pub to: String,
}
