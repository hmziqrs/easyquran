# Billing Provider Integration Guide

## Architecture

The billing system uses a trait-based provider pattern. Each payment provider implements the `BillingProvider` trait defined in `src/services/billing/provider.rs`.

## Adding a New Provider

1. **Create provider file** at `src/services/billing/yourprovider.rs`:
   ```rust
   use async_trait::async_trait;
   use super::provider::{BillingProvider, BillingError, ...};

   pub struct YourProvider { /* config fields */ }

   #[async_trait]
   impl BillingProvider for YourProvider {
       fn provider_name(&self) -> &'static str { "yourprovider" }
       async fn create_checkout(...) -> Result<CheckoutSession, BillingError> { ... }
       async fn cancel_subscription(...) -> Result<(), BillingError> { ... }
       async fn get_subscription(...) -> Result<SubscriptionInfo, BillingError> { ... }
       async fn verify_webhook(...) -> Result<ParsedWebhook, BillingError> { ... }
       async fn create_portal_session(...) -> Result<String, BillingError> { ... }
   }
   ```

2. **Declare the module** in `src/services/billing/mod.rs`:
   ```rust
   pub mod yourprovider;
   ```

3. **Register it** in `src/main.rs` with `try_init`, which reads its env vars and skips the provider when one is missing.

`BillingRouter` then picks a provider per request from `BILLING_GEO_RULES`, `BILLING_GEO_RULES_FILE` or `BILLING_PROVIDER` (default `stripe`).

## Existing Providers

Stripe, Polar, LemonSqueezy, Paddle, PayPal, Razorpay, Mercado Pago, Airwallex, Revolut and crypto (single-chain and multi-chain). All are always compiled in.

## Pricing

- Revolut, Airwallex and Mercado Pago charge the plan's own `price_cents` (hundredths) in the plan's `currency`. Each accepts only configured currencies, comma-separated: `REVOLUT_CURRENCIES` (default `EUR`), `AIRWALLEX_CURRENCIES` (default `USD`), `MERCADO_PAGO_CURRENCIES` (default `BRL`). Zero- and three-decimal currencies are refused.
- Stripe, Polar, Paddle, PayPal, Razorpay and LemonSqueezy take the plan slug as their own price, plan, product or variant id. The amount is whatever is set at the provider and is not compared with the plan.
- Crypto cannot sell plans.

## Database Tables

- `plans` — Subscription plan definitions (name, price, interval, features)
- `subscriptions` — Active user subscriptions linked to a plan and provider
- `payments` — Payment records (append-only for audit trail)
- `invoices` — Invoice documents with PDF URLs
- `payout_accounts` — Provider-specific payout configuration per user
- `payout_ledgers` — Immutable financial ledger (credit/debit/payout entries)
- `discount_codes` — Promotional codes with redemption limits
- `post_access` — Per-post paywall rules (free/paid/subscriber_only)

No migration creates `payout_accounts` or `payout_ledgers` yet.

## API Endpoints

The billing routes are not mounted in `src/router.rs`, and `tests/billing_unmounted.rs` checks that. `billing_v1::routes()` defines these under `/billing/v1/`:

**Admin** (requires admin role):
- `POST /plan/list`, `/plan/create`, `/plan/update/{id}`, `/plan/delete/{id}`
- `POST /subscription/list`, `/subscription/cancel/{id}`
- `POST /payment/list`, `/invoice/list`
- `POST /discount/list`, `/discount/create`, `/discount/delete/{id}`
- `POST /post/access/{post_id}`

**Consumer** (requires authentication):
- `POST /checkout` — Initiate checkout for a plan
- `POST /checkout/post` — Initiate checkout for a post
- `GET /subscriptions` — List user's subscriptions
- `GET /payments` — List user's payment history

**Public**:
- `GET /plans` — List active plans
- `GET /access/{post_id}` — Check access to a post
- `POST /webhook/{provider}` — Receive provider webhooks
