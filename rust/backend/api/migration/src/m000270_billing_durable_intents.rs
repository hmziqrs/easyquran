use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS billing_checkout_intents (
        provider TEXT NOT NULL,
        session_id TEXT NOT NULL,
        user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
        post_id INTEGER,
        plan_id INTEGER,
        amount_cents INTEGER,
        currency TEXT,
        product_ref TEXT,
        interval TEXT,
        provider_subscription_id TEXT,
        subscription_id INTEGER,
        payment_id TEXT,
        consumed_at INTEGER,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (provider, session_id)
    )",
    "CREATE INDEX IF NOT EXISTS idx_billing_checkout_intents_payment \
     ON billing_checkout_intents (provider, payment_id)",
    "CREATE INDEX IF NOT EXISTS idx_billing_checkout_intents_user \
     ON billing_checkout_intents (user_id)",
    "CREATE TABLE IF NOT EXISTS billing_provider_states (
        provider TEXT NOT NULL,
        kind TEXT NOT NULL,
        reference TEXT NOT NULL,
        status TEXT,
        ended INTEGER NOT NULL DEFAULT 0,
        event_at INTEGER,
        period_end INTEGER,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (provider, kind, reference)
    )",
];

const DOWN: &[&str] = &[
    "DROP TABLE IF EXISTS billing_provider_states",
    "DROP TABLE IF EXISTS billing_checkout_intents",
];

async fn run(manager: &SchemaManager<'_>, statements: &[&str]) -> Result<(), DbErr> {
    let txn = manager.get_connection().begin().await?;
    for statement in statements {
        txn.execute_unprepared(statement).await?;
    }
    txn.commit().await
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        run(manager, UP).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        run(manager, DOWN).await
    }
}
