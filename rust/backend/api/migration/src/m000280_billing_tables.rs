use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, Statement, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

const TABLES: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS plans (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        slug TEXT NOT NULL,
        description TEXT,
        price_cents INTEGER NOT NULL,
        currency TEXT NOT NULL DEFAULT 'usd',
        interval TEXT NOT NULL DEFAULT 'monthly',
        trial_days INTEGER NOT NULL DEFAULT 0,
        features TEXT,
        is_active BOOLEAN NOT NULL DEFAULT 1,
        sort_order INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )",
    "CREATE TABLE IF NOT EXISTS subscriptions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users (id) ON UPDATE CASCADE ON DELETE CASCADE,
        plan_id INTEGER NOT NULL REFERENCES plans (id) ON UPDATE CASCADE ON DELETE CASCADE,
        provider TEXT NOT NULL,
        provider_customer_id TEXT,
        provider_subscription_id TEXT,
        status TEXT NOT NULL,
        current_period_start TEXT,
        current_period_end TEXT,
        cancel_at_period_end BOOLEAN NOT NULL DEFAULT 0,
        trial_ends_at TEXT,
        metadata TEXT,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )",
    "CREATE TABLE IF NOT EXISTS payments (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users (id) ON UPDATE CASCADE ON DELETE CASCADE,
        subscription_id INTEGER REFERENCES subscriptions (id) ON UPDATE CASCADE ON DELETE SET NULL,
        plan_id INTEGER REFERENCES plans (id) ON UPDATE CASCADE ON DELETE SET NULL,
        provider TEXT NOT NULL,
        provider_payment_id TEXT,
        amount_cents INTEGER NOT NULL,
        currency TEXT NOT NULL DEFAULT 'usd',
        status TEXT NOT NULL DEFAULT 'pending',
        description TEXT,
        metadata TEXT,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )",
    // why: a purchase outlives its post; posts.id is AUTOINCREMENT, so a kept id is never reused.
    "CREATE TABLE IF NOT EXISTS post_purchases (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users (id) ON UPDATE CASCADE ON DELETE CASCADE,
        post_id INTEGER NOT NULL,
        payment_id INTEGER REFERENCES payments (id) ON UPDATE CASCADE ON DELETE SET NULL,
        provider TEXT NOT NULL,
        amount_cents INTEGER NOT NULL,
        currency TEXT NOT NULL DEFAULT 'usd',
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        refunded_at TEXT
    )",
    "CREATE TABLE IF NOT EXISTS invoices (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL REFERENCES users (id) ON UPDATE CASCADE ON DELETE CASCADE,
        subscription_id INTEGER REFERENCES subscriptions (id) ON UPDATE CASCADE ON DELETE SET NULL,
        payment_id INTEGER REFERENCES payments (id) ON UPDATE CASCADE ON DELETE SET NULL,
        invoice_number TEXT NOT NULL,
        amount_cents INTEGER NOT NULL,
        currency TEXT NOT NULL DEFAULT 'usd',
        status TEXT NOT NULL DEFAULT 'draft',
        due_date TEXT,
        paid_at TEXT,
        pdf_url TEXT,
        metadata TEXT,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )",
    "CREATE TABLE IF NOT EXISTS discount_codes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        code TEXT NOT NULL,
        description TEXT,
        discount_type TEXT NOT NULL,
        discount_value INTEGER NOT NULL,
        currency TEXT,
        max_redemptions INTEGER,
        redeemed_count INTEGER NOT NULL DEFAULT 0,
        valid_from TEXT,
        valid_until TEXT,
        plan_id INTEGER REFERENCES plans (id) ON UPDATE CASCADE ON DELETE SET NULL,
        is_active BOOLEAN NOT NULL DEFAULT 1,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    )",
    "CREATE INDEX IF NOT EXISTS idx_subscriptions_user ON subscriptions (user_id)",
    "CREATE INDEX IF NOT EXISTS idx_payments_user ON payments (user_id)",
    "CREATE INDEX IF NOT EXISTS idx_invoices_user ON invoices (user_id)",
    "CREATE INDEX IF NOT EXISTS idx_post_purchases_post ON post_purchases (post_id)",
];

const UNIQUE: &[(&str, &str, &str)] = &[
    ("idx_plans_slug", "plans", "slug"),
    ("idx_discount_codes_code", "discount_codes", "code"),
    ("idx_invoices_number", "invoices", "invoice_number"),
    (
        "idx_subscriptions_provider_ref",
        "subscriptions",
        "provider, provider_subscription_id",
    ),
    (
        "idx_payments_provider_ref",
        "payments",
        "provider, provider_payment_id",
    ),
    (
        "idx_post_purchases_user_post",
        "post_purchases",
        "user_id, post_id",
    ),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        for statement in TABLES {
            txn.execute_unprepared(statement).await?;
        }
        let refundable = Statement::from_string(
            txn.get_database_backend(),
            "SELECT 1 FROM pragma_table_info('post_purchases') WHERE name = 'refunded_at'",
        );
        if txn.query_one(refundable).await?.is_none() {
            txn.execute_unprepared("ALTER TABLE post_purchases ADD COLUMN refunded_at TEXT")
                .await?;
        }
        for (index, table, columns) in UNIQUE {
            let present = columns.replace(", ", " IS NOT NULL AND ");
            let duplicates = format!(
                "SELECT 1 FROM {table} WHERE {present} IS NOT NULL \
                 GROUP BY {columns} HAVING COUNT(*) > 1 LIMIT 1"
            );
            let backend = txn.get_database_backend();
            // why: failing here would stop the server from booting and deleting rows is not ours to do.
            if txn
                .query_one(Statement::from_string(backend, duplicates))
                .await?
                .is_some()
            {
                eprintln!("{index} not created: {table} holds duplicate ({columns}) rows");
                continue;
            }
            txn.execute_unprepared(&format!(
                "CREATE UNIQUE INDEX IF NOT EXISTS {index} ON {table} ({columns})"
            ))
            .await?;
        }
        txn.commit().await
    }

    // why: the tables may predate this migration, so rolling back never drops them.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for (index, _, _) in UNIQUE {
            db.execute_unprepared(&format!("DROP INDEX IF EXISTS {index}"))
                .await?;
        }
        Ok(())
    }
}
