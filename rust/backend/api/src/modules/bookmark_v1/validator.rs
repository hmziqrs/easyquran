use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MutationKind {
    #[serde(rename = "bookmark.upsert")]
    BookmarkUpsert,
    #[serde(rename = "folder.upsert")]
    FolderUpsert,
}

fn valid_client_uuid(id: &str) -> Result<(), ValidationError> {
    fn invalid(detail: &'static str) -> ValidationError {
        ValidationError::new("invalid_uuid").with_message(detail.into())
    }
    if id.len() != 36 {
        return Err(invalid("id must be 36 characters"));
    }
    for (i, c) in id.chars().enumerate() {
        let ok = match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        };
        if !ok {
            return Err(invalid("id must be a dashed hex UUID"));
        }
    }
    Ok(())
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

fn valid_stamp(stamp: &str) -> Result<(), ValidationError> {
    if eq_sync_core::is_valid_stamp(stamp) {
        Ok(())
    } else {
        Err(ValidationError::new("invalid_stamp").with_message("stamp fails the format".into()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct SyncMutation {
    pub kind: MutationKind,
    #[validate(custom(function = valid_client_uuid))]
    pub id: String,
    #[validate(custom(function = valid_stamp))]
    pub name_stamp: Option<String>,
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    #[validate(custom(function = valid_stamp))]
    pub position_stamp: Option<String>,
    pub position: Option<i32>,
    #[validate(custom(function = valid_stamp))]
    pub deleted_stamp: Option<String>,
    #[validate(custom(function = valid_stamp))]
    pub stamp: Option<String>,
    pub deleted: Option<bool>,
    #[validate(custom(function = valid_client_uuid))]
    pub folder_id: Option<String>,
    #[validate(range(min = 1, max = 114))]
    pub surah: Option<i32>,
    #[validate(range(min = 1, max = 286))]
    pub ayah: Option<i32>,
    #[validate(range(min = 1, max = 114))]
    pub end_surah: Option<i32>,
    #[validate(range(min = 1, max = 286))]
    pub end_ayah: Option<i32>,
    #[validate(custom(function = valid_source_id))]
    pub source_id: Option<String>,
    pub updated_at: Option<DateTime<FixedOffset>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct ClientInfo {
    pub protocol: u32,
    #[validate(length(max = 16))]
    pub platform: Option<String>,
    #[validate(length(max = 32))]
    pub app_version: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct V1BookmarkSyncPayload {
    pub expected_user_id: i32,
    #[validate(length(max = 200))]
    pub mutations: Option<Vec<serde_json::Value>>,
    #[validate(range(min = 0))]
    pub since: Option<i64>,
    #[validate(range(min = -1))]
    pub after: Option<i64>,
    #[validate(nested)]
    pub client: Option<ClientInfo>,
}
