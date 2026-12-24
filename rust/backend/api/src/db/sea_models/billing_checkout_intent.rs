use sea_orm::entity::prelude::*;

use ruxlog_types::enums::PlanInterval;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "billing_checkout_intents")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub provider: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub session_id: String,
    pub user_id: i32,
    pub post_id: Option<i32>,
    pub plan_id: Option<i32>,
    pub amount_cents: Option<i32>,
    pub currency: Option<String>,
    pub product_ref: Option<String>,
    pub interval: Option<PlanInterval>,
    pub provider_subscription_id: Option<String>,
    pub subscription_id: Option<i32>,
    pub payment_id: Option<String>,
    pub consumed_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
