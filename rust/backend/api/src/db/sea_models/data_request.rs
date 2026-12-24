use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "data_requests")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub subject_kind: String,
    pub subject_id: String,
    pub origin: String,
    pub received_at: i64,
    pub due_at: i64,
    pub closed_at: Option<i64>,
    pub receipt_id: Option<i64>,
    pub opened_by: Option<i32>,
    pub expires_at: i64,
    pub retention_class: String,
    pub deferred_at: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
