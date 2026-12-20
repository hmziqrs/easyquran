use sea_orm::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderListItem {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub position: Option<i32>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

impl From<super::Model> for FolderListItem {
    fn from(m: super::Model) -> Self {
        Self {
            id: m.id,
            name: m.name,
            is_default: m.is_default,
            position: m.position,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}
