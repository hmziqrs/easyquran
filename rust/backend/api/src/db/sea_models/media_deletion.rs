use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "media_deletions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub media_id: i32,
    pub bucket: Option<String>,
    pub object_keys: String,
    pub uploader_id: Option<i32>,
    pub deleted_by: Option<i32>,
    pub deleted_at: i64,
    pub expires_at: i64,
    pub retention_class: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
