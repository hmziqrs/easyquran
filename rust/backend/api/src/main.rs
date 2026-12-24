use axum::extract::State;
use axum::middleware;
use axum_extra::extract::cookie::SameSite;
use std::{env, net::SocketAddr, sync::Arc, time::Duration};
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
};
use tower_sessions::{cookie::Key, Expiry, SessionManagerLayer};

use ruxlog::config::env::{env_bool, env_u64, env_with_fallback, parse_env_u64};
use ruxlog::utils::cors::allowed_origins_from_env;
use ruxlog::{
    config::Settings,
    db, middlewares, router,
    services::session_store::SqliteSessionStore,
    state::{AppState, QuranRuntimeMetrics, StorageState},
    utils::telemetry,
};

use ruxlog::services::acl_service::AclService;

use ruxlog::services::{route_blocker_config, route_blocker_service::RouteBlockerService};

use ruxlog::services::billing::BillingProvider;

use ruxlog::services::billing::router::{BillingRouter, GeoRouter, GeoRulesConfig};

async fn build_mail_router(
    db: sea_orm::DatabaseConnection,
    gate_store: std::sync::Arc<rux_request_gate::InMemoryStore>,
    http_client: reqwest::Client,
) -> std::sync::Arc<ruxlog::services::mail::MailRouter> {
    use ruxlog::services::mail::{router::MailRouterLimits, smtp::SmtpMailProvider};
    use ruxlog::services::mail::{MailProvider, MailRouter};
    use std::collections::HashMap;

    let selected = env::var("MAIL_PROVIDER").unwrap_or_else(|_| "smtp".to_string());
    let rate_limit_enabled = env_bool("MAIL_RATE_LIMIT_ENABLED", true);
    let limits = MailRouterLimits {
        dedup_ttl_secs: parse_env_u64("MAIL_DEDUP_TTL_SECS", 300) as usize,
        soft_cooldown_secs: parse_env_u64("MAIL_SOFT_BOUNCE_COOLDOWN_SECS", 86_400) as i64,
        ..MailRouterLimits::default()
    };
    let from_address =
        env::var("MAIL_FROM_ADDRESS").unwrap_or_else(|_| "no-reply@domain.tld".to_string());
    let from_name = env::var("MAIL_FROM_NAME")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let reply_to = env::var("MAIL_REPLY_TO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut providers: HashMap<String, std::sync::Arc<dyn MailProvider>> = HashMap::new();
    let default = match selected.as_str() {
        "none" => {
            providers.insert(
                "none".to_string(),
                std::sync::Arc::new(ruxlog::services::mail::none::NoOpMailProvider)
                    as std::sync::Arc<dyn MailProvider>,
            );
            "none"
        }
        "cloudflare" => {
            use ruxlog::services::mail::cloudflare::CloudflareMailProvider;
            use secrecy::SecretString;

            let account_id = env::var("CLOUDFLARE_ACCOUNT_ID")
                .or_else(|_| env::var("CLOUDFLARE_EMAIL_ACCOUNT_ID"))
                .expect(
                    "MAIL_PROVIDER=cloudflare requires CLOUDFLARE_ACCOUNT_ID \
                     (or CLOUDFLARE_EMAIL_ACCOUNT_ID)",
                );
            let api_token = SecretString::from(
                env::var("CLOUDFLARE_EMAIL_API_TOKEN")
                    .expect("MAIL_PROVIDER=cloudflare requires CLOUDFLARE_EMAIL_API_TOKEN"),
            );
            let webhook_secret =
                SecretString::from(env::var("CLOUDFLARE_EMAIL_WEBHOOK_SECRET").unwrap_or_default());
            let base_url = env::var("CLOUDFLARE_EMAIL_API_BASE_URL")
                .unwrap_or_else(|_| "https://api.cloudflare.com/client/v4".to_string());
            let allowed = env::var("CLOUDFLARE_EMAIL_ALLOWED_ADDRESSES")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    s.split(',')
                        .map(|x| x.trim().to_string())
                        .collect::<Vec<_>>()
                });
            let cf = CloudflareMailProvider::new(
                account_id,
                api_token,
                webhook_secret,
                base_url,
                from_address,
                from_name,
                reply_to,
                http_client,
                allowed,
            )
            .expect("failed to build Cloudflare mail provider");
            providers.insert("cloudflare".to_string(), std::sync::Arc::new(cf));
            "cloudflare"
        }
        _ => {
            let transport = ruxlog::services::mail::smtp::create_connection().await;
            let smtp = SmtpMailProvider::new(transport, from_address, from_name);
            providers.insert("smtp".to_string(), std::sync::Arc::new(smtp));
            "smtp"
        }
    };

    tracing::info!(provider = %default, rate_limit_enabled, "Mail router initialized");
    std::sync::Arc::new(MailRouter::new(
        providers,
        default.to_string(),
        gate_store,
        db,
        limits,
        rate_limit_enabled,
    ))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    if env::args().nth(1).as_deref() == Some("migrate") {
        db::sea_connect::try_connect(true).await?;
        println!("migrated");
        return Ok(());
    }

    if env::args().nth(1).as_deref() == Some("bump-sync-epoch") {
        let conn = db::sea_connect::try_connect(false).await?;
        let epoch = db::sea_models::sync_counter::bump_sync_epoch(&conn).await?;
        println!("sync_epoch={epoch}");
        return Ok(());
    }

    let _telemetry_guard = telemetry::init();

    telemetry::init_pool_metrics();

    let settings = Arc::new(match Settings::from_env() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Configuration error: {e}");
            std::process::exit(1);
        }
    });

    tracing::info!(
        ip_source = ?settings.http.ip_source,
        internal_requests_per_minute = settings.rate_limit.internal_requests_per_minute,
        health_requests_per_minute = settings.rate_limit.health_requests_per_minute,
        internal_token_set = !settings.rate_limit.internal_token.is_empty(),
        "Ingress contract configured"
    );

    let allowed_origins = match allowed_origins_from_env() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Configuration error: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!(origins = ?allowed_origins.origins(), "Allowed origins resolved");

    ruxlog::state::load_field_enc_key();

    let sea_db = db::sea_connect::get_sea_connection().await;

    if let Err(err) =
        ruxlog::db::sea_models::user::Entity::backfill_verification_identity(&sea_db).await
    {
        eprintln!("Verification identity backfill failed: {err:?}");
        std::process::exit(1);
    }

    if let Err(err) = ruxlog::services::retention::replay_erasures(
        &sea_db,
        ruxlog::services::job_log::epoch_now(),
    )
    .await
    {
        eprintln!("Erasure replay failed: {err:?}");
        std::process::exit(1);
    }

    let gate_store = std::sync::Arc::new(rux_request_gate::InMemoryStore::default());

    gate_store.restore(ruxlog::services::rate_limit_store::load(&sea_db).await);

    let session_store = Arc::new(SqliteSessionStore::new(sea_db.clone()).await);

    let revoked_sessions: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));

    if ruxlog::config::settings::web_auth().enabled {
        let boot_backend = ruxlog::services::auth::AuthBackend::new(
            &sea_db,
            session_store.clone(),
            revoked_sessions.clone(),
        );
        match boot_backend
            .reconcile_unbound_sessions(&sea_db, session_store.clone())
            .await
        {
            Ok(n) if n > 0 => tracing::info!(
                revoked = n,
                "Startup session-binding reconciliation revoked unbound sessions"
            ),
            Ok(_) => tracing::debug!("Startup session-binding reconciliation: no unbound sessions"),
            Err(e) => tracing::error!(
                error = %e,
                "Session-binding reconciliation failed at boot (non-fatal)"
            ),
        }
    }

    let object_storage = settings.object_storage.clone();

    tracing::debug!(
        bucket = %object_storage.bucket,
        region = %object_storage.region,
        endpoint = %object_storage.endpoint,
        public_url = %object_storage.public_url,
        "Object Storage configured (access_key/secret_key redacted)"
    );
    let s3_config = aws_config::from_env()
        .endpoint_url(&object_storage.endpoint)
        .credentials_provider(aws_sdk_s3::config::Credentials::new(
            &object_storage.access_key,
            &object_storage.secret_key,
            None,
            None,
            "S3Compatible",
        ))
        .region(aws_sdk_s3::config::Region::new(
            object_storage.region.clone(),
        ))
        .load()
        .await;

    let s3_client = aws_sdk_s3::Client::new(&s3_config);

    let http_client = ruxlog::state::build_http_client();

    let mailer = build_mail_router(sea_db.clone(), gate_store.clone(), http_client.clone()).await;

    let billing_router: std::sync::Arc<BillingRouter> = {
        use ruxlog::services::billing::{
            airwallex::AirwallexProvider, crypto::CryptoProvider,
            lemon_squeezy::LemonSqueezyProvider, mercado_pago::MercadoPagoProvider,
            paddle::PaddleProvider, paypal::PayPalProvider, polar::PolarProvider,
            razorpay::RazorpayProvider, revolut::RevolutProvider, stripe::StripeProvider,
        };
        let http_client = http_client.clone();

        fn try_init<F>(name: &str, init: F) -> Option<(String, std::sync::Arc<dyn BillingProvider>)>
        where
            F: FnOnce() -> Option<std::sync::Arc<dyn BillingProvider>>,
        {
            match init() {
                Some(p) => {
                    tracing::info!(provider = name, "Billing provider initialized");
                    Some((name.to_string(), p))
                }
                None => {
                    tracing::info!(
                        provider = name,
                        "Billing provider skipped (missing env vars)"
                    );
                    None
                }
            }
        }

        let mut providers: std::collections::HashMap<String, std::sync::Arc<dyn BillingProvider>> =
            std::collections::HashMap::new();

        if let Some((k, v)) = try_init("stripe", || {
            let secret = env::var("STRIPE_SECRET_KEY").ok()?;
            let wh = env::var("STRIPE_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                StripeProvider::new(secret, wh).with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("polar", || {
            let token = env::var("POLAR_ACCESS_TOKEN").ok()?;
            let wh = env::var("POLAR_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                PolarProvider::new(token, wh).with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("lemon_squeezy", || {
            let api_key = env::var("LEMONSQUEEZY_API_KEY").ok()?;
            let wh = env::var("LEMONSQUEEZY_WEBHOOK_SECRET").ok()?;
            let store_id = env::var("LEMONSQUEEZY_STORE_ID").ok()?;
            Some(std::sync::Arc::new(
                LemonSqueezyProvider::new(api_key, wh, store_id)
                    .with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("paddle", || {
            let client_token = env::var("PADDLE_CLIENT_TOKEN").ok()?;
            let wh = env::var("PADDLE_WEBHOOK_SECRET").ok()?;
            let mut provider =
                PaddleProvider::new(client_token, wh).with_http_client(http_client.clone());
            match env::var("PADDLE_PUBLIC_KEY") {
                Ok(hex_key) if !hex_key.trim().is_empty() => {
                    provider = provider.with_public_key(&hex_key).ok()?;
                }
                _ => tracing::warn!(
                    "PADDLE_PUBLIC_KEY not set; Paddle webhooks will fail verification until it is configured"
                ),
            }
            Some(std::sync::Arc::new(provider) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("crypto", || {
            let wallet = env::var("CRYPTO_WALLET_ADDRESS").ok()?;
            let api_url = env::var("CRYPTO_API_URL")
                .unwrap_or_else(|_| "https://api.blockcypher.com/v1".to_string());
            let api_key = env::var("CRYPTO_API_KEY").unwrap_or_else(|_| String::new());
            let currency = env::var("CRYPTO_CURRENCY").unwrap_or_else(|_| "BTC".to_string());
            Some(std::sync::Arc::new(
                CryptoProvider::new(wallet, api_url, api_key, currency)
                    .with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("crypto_multi", || {
            let provider = ruxlog::services::billing::crypto::MultiChainCryptoProvider::from_env()
                .ok()?
                .with_http_client(http_client.clone());
            Some(std::sync::Arc::new(provider) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("razorpay", || {
            let key_id = env::var("RAZORPAY_KEY_ID").ok()?;
            let key_secret = env::var("RAZORPAY_KEY_SECRET").ok()?;
            let wh = env::var("RAZORPAY_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                RazorpayProvider::new(key_id, key_secret, wh).with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("mercado_pago", || {
            let access_token = env::var("MERCADO_PAGO_ACCESS_TOKEN").ok()?;
            let wh = env::var("MERCADO_PAGO_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                MercadoPagoProvider::new(access_token, wh).with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("airwallex", || {
            let client_id = env::var("AIRWALLEX_CLIENT_ID").ok()?;
            let api_key = env::var("AIRWALLEX_API_KEY").ok()?;
            let wh = env::var("AIRWALLEX_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                AirwallexProvider::new(client_id, api_key, wh)
                    .with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("revolut", || {
            let api_key = env::var("REVOLUT_API_KEY").ok()?;
            let wh = env::var("REVOLUT_WEBHOOK_SECRET").ok()?;
            Some(std::sync::Arc::new(
                RevolutProvider::new(api_key, wh).with_http_client(http_client.clone()),
            ) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if let Some((k, v)) = try_init("paypal", || {
            let client_id = env::var("PAYPAL_CLIENT_ID").ok()?;
            let client_secret = env::var("PAYPAL_CLIENT_SECRET").ok()?;
            let wh = env::var("PAYPAL_WEBHOOK_SECRET").ok()?;
            let mut provider = PayPalProvider::new(client_id, client_secret, wh)
                .with_http_client(http_client.clone());
            if let Ok(id) = env::var("PAYPAL_WEBHOOK_ID") {
                if !id.is_empty() {
                    provider = provider.with_webhook_id(id);
                }
            }
            if provider.webhook_id.is_none() {
                tracing::warn!(
                    "PAYPAL_WEBHOOK_ID not set; PayPal webhooks will fail verification until it is configured"
                );
            }
            Some(std::sync::Arc::new(provider) as std::sync::Arc<dyn BillingProvider>)
        }) {
            providers.insert(k, v);
        }

        if providers.is_empty() {
            tracing::warn!("No billing providers initialized (missing env vars). Billing endpoints will return errors.");
        }

        let names: Vec<_> = providers.keys().collect();
        tracing::info!(providers = ?names, "Billing providers available");

        let geo_config = GeoRulesConfig::from_env();
        let geo_router = GeoRouter::new(geo_config);

        std::sync::Arc::new(BillingRouter::new(providers, geo_router))
    };

    let fcm: Option<std::sync::Arc<rux_fcm::FcmClient>> = {
        if env_bool("FCM_ENABLED", false) {
            let project_id = env::var("FCM_PROJECT_ID")
                .ok()
                .filter(|s| !s.trim().is_empty());
            let sa_path = env::var("FCM_SERVICE_ACCOUNT_PATH")
                .ok()
                .filter(|s| !s.trim().is_empty());
            match (project_id, sa_path) {
                (Some(pid), Some(path)) => match rux_fcm::ServiceAccount::from_path(&path) {
                    Ok(sa) => Some(std::sync::Arc::new(rux_fcm::FcmClient::new(
                        sa,
                        pid,
                        http_client.clone(),
                    ))),
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            "FCM service-account load failed; push disabled \
                             (in-app notifications still work)"
                        );
                        None
                    }
                },
                _ => {
                    tracing::warn!(
                        "FCM_ENABLED=true but FCM_PROJECT_ID or FCM_SERVICE_ACCOUNT_PATH \
                         not set; push disabled"
                    );
                    None
                }
            }
        } else {
            None
        }
    };

    let webauthn_service: Option<std::sync::Arc<ruxlog::services::webauthn::WebauthnService>> =
        match ruxlog::services::webauthn::WebauthnService::from_env() {
            Ok(svc) => {
                tracing::info!("WebAuthn passkey service enabled");
                Some(std::sync::Arc::new(svc))
            }
            Err(e) => {
                if ruxlog::config::settings::web_auth().enabled
                    && matches!(
                        ruxlog::config::settings::env_class(),
                        ruxlog::config::settings::EnvClass::Production
                    )
                {
                    eprintln!(
                        "Configuration error: WEB_AUTH_ENABLED=true in production requires a valid \
                         WebAuthn RP — {e}"
                    );
                    std::process::exit(1);
                }
                tracing::warn!(
                    error = %e,
                    "WebAuthn passkey service disabled (invalid configuration; passkey endpoints will return 503)"
                );
                None
            }
        };

    tracing::info!(
        email_aliases_enabled = ruxlog::config::settings::email_aliases_enabled(),
        turnstile_enabled = ruxlog::services::turnstile::turnstile_enabled(),
        "Email alias + captcha policy resolved"
    );

    let image_moderator: Option<
        std::sync::Arc<dyn ruxlog::services::image_moderation::ImageModerator + Send + Sync>,
    > = {
        use ruxlog::services::image_moderation::{HttpModerator, ImageModerator};
        let enabled = env_bool("IMAGE_MODERATION_ENABLED", false);
        let url = env_with_fallback(&["IMAGE_MODERATION_URL"], None);
        let api_key = env_with_fallback(&["IMAGE_MODERATION_API_KEY"], None).unwrap_or_default();
        if enabled {
            match url {
                Some(url) if !url.trim().is_empty() => {
                    tracing::info!(url = %url, "Image moderation enabled (HttpModerator)");
                    Some(
                        std::sync::Arc::new(HttpModerator::new(http_client.clone(), url, api_key))
                            as std::sync::Arc<dyn ImageModerator + Send + Sync>,
                    )
                }
                _ => {
                    tracing::warn!(
                        "IMAGE_MODERATION_ENABLED=true but IMAGE_MODERATION_URL is unset/empty; \
                         moderation disabled and uploads will be accepted unmoderated"
                    );
                    None
                }
            }
        } else {
            None
        }
    };

    let media_upload_mounted = ruxlog::services::image_moderation::media_upload_enabled();
    if let Err(msg) = ruxlog::services::image_moderation::moderation_boot_gate(
        ruxlog::config::settings::env_class(),
        media_upload_mounted,
        image_moderator.is_some(),
    ) {
        eprintln!("Configuration error: {msg}");
        std::process::exit(1);
    }

    let quran_load_started = std::time::Instant::now();
    let (quran_store, quran_load_duration_ms) =
        match ruxlog::quran::load_quran_store(&settings.quran).await {
            Ok(store) => {
                let resident_bytes = store.uthmani.bytes() + store.simple_clean.bytes();
                let load_duration_ms = quran_load_started.elapsed().as_millis() as u64;
                tracing::info!(
                    verse_count = ruxlog::quran::VERSE_COUNT,
                    resident_bytes,
                    load_duration_ms,
                    "Quran store loaded (uthmani + simple-clean); ready to serve Arabic reads"
                );
                (std::sync::Arc::new(store), load_duration_ms)
            }
            Err(err) => {
                tracing::error!(
                    error = %err,
                    "Quran store failed to load — refusing to boot (§4.1 fail-fast)"
                );
                std::process::exit(1);
            }
        };

    let demand_collect = env_bool("QURAN_DEMAND_COLLECT", true);

    let (translation_pool, translation_catalogue_entries, translation_catalogue_load_duration_ms) = {
        let catalogue_load_started = std::time::Instant::now();
        let qset = &settings.quran;
        let catalogue_path = format!("{}/index.min.json", qset.translations_dir);
        match ruxlog::quran::load_catalogue(&catalogue_path).await {
            Ok(cat) => {
                let count = cat.len();
                let load_duration_ms = catalogue_load_started.elapsed().as_millis() as u64;
                let pool = ruxlog::quran::TranslationPool::new(
                    &cat,
                    std::path::PathBuf::from(&qset.translations_dir),
                    qset.max_resident_translations,
                    qset.max_resident_bytes,
                    std::time::Duration::from_secs(qset.translation_idle_ttl_secs),
                    demand_collect,
                    env_u64("QURAN_PREWARM_TRANSLATIONS", 2),
                );
                tracing::info!(
                    translations = count,
                    load_duration_ms,
                    max_resident_translations = qset.max_resident_translations,
                    max_resident_bytes = qset.max_resident_bytes,
                    idle_ttl_seconds = qset.translation_idle_ttl_secs,
                    "Translation catalogue loaded; pool ready for on-demand reads"
                );
                (std::sync::Arc::new(pool), count as u64, load_duration_ms)
            }
            Err(err) => {
                tracing::error!(
                    error = %err,
                    "Translation catalogue failed to load — refusing to boot (§4 fail-fast)"
                );
                std::process::exit(1);
            }
        }
    };

    let popularity_flush = if demand_collect {
        let db_for_prewarm = sea_db.clone();
        let pool_for_prewarm = translation_pool.clone();
        tokio::spawn(async move {
            let ranked =
                ruxlog::services::translation_popularity_store::load_ranked(&db_for_prewarm).await;
            pool_for_prewarm.prewarm(ranked).await;
        });
        let pop_db = sea_db.clone();
        let pop_pool = translation_pool.clone();
        Some(move || {
            let db = pop_db.clone();
            let pool = pop_pool.clone();
            async move {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let snapshot = pool.demand_snapshot();
                let catalogue_ids = pool.catalogue_ids().clone();
                let started = now;
                let result = ruxlog::services::translation_popularity_store::flush(
                    &db,
                    &snapshot,
                    &catalogue_ids,
                    now,
                )
                .await;
                let outcome = match &result {
                    Ok(_) => ruxlog::services::job_log::OUTCOME_OK,
                    Err(_) => ruxlog::services::job_log::OUTCOME_ERROR,
                };
                match result {
                    Ok(ranked) => {
                        pool.set_top_demand(ranked);
                        pool.demand_subtract(&snapshot);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "translation popularity flush failed (non-fatal)")
                    }
                }
                ruxlog::services::job_log::record(
                    &db,
                    "translation_popularity_flush",
                    started,
                    ruxlog::services::job_log::epoch_now(),
                    outcome,
                    None,
                )
                .await;
            }
        })
    } else {
        None
    };

    ruxlog::services::rate_limit_store::spawn_flush_task(
        sea_db.clone(),
        gate_store.clone(),
        popularity_flush,
    );

    let state = AppState {
        sea_db,
        gate_store,
        session_store: session_store.clone(),
        revoked_sessions: revoked_sessions.clone(),
        mailer,
        settings: settings.clone(),
        allowed_origins: allowed_origins.clone(),
        storage: StorageState {
            config: object_storage,
            client: s3_client,
            optimizer: settings.optimizer.clone(),
            image_moderator,
            known_hash_matcher: None,
        },
        secret_key: settings.cookie_key.as_bytes().to_vec(),
        http_client,
        billing_router,
        fcm,
        webauthn: webauthn_service,
        quran: quran_store,
        quran_runtime_metrics: QuranRuntimeMetrics {
            arabic_load_duration_ms: quran_load_duration_ms,
            translation_catalogue_load_duration_ms,
            translation_catalogue_entries,
        },
        quran_scripts: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
        translation_pool,
        quran_sources: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
        verified_artifacts: Default::default(),
    };

    {
        if let Err(err) = AclService::bootstrap_from_env(State(state.clone())).await {
            tracing::error!(error = %err, "Failed to bootstrap ACL constants from env");
        } else {
            tracing::info!("ACL constants bootstrapped from env");
        }
    }

    {
        let sync_interval_secs = env_u64("ROUTE_BLOCKER_SYNC_INTERVAL_SECS", 60 * 30);
        route_blocker_config::set_sync_interval_secs(sync_interval_secs);

        if let Err(err) = RouteBlockerService::initialize_cache(&state).await {
            tracing::error!(
                error = %err,
                "Initial route blocker cache sync failed; continuing without warm cache"
            );
        } else {
            tracing::info!("Initial route blocker cache sync completed successfully");
        }

        match RouteBlockerService::load_sync_paused(&state.sea_db).await {
            Ok(Some(true)) => {
                route_blocker_config::pause_sync();
                tracing::info!("Route blocker sync loop paused (persisted admin pause)");
            }
            Ok(_) => {}
            Err(err) => {
                tracing::error!(error = %err, "Failed to load persisted route blocker pause")
            }
        }

        let state_for_blocker = state.clone();
        tokio::spawn(async move {
            let notify = route_blocker_config::notifier();

            route_blocker_config::set_next_sync_at(route_blocker_config::calculate_next_sync());

            loop {
                if route_blocker_config::is_paused() {
                    tokio::select! {
                        _ = notify.notified() => {},
                        _ = tokio::time::sleep(Duration::from_secs(5)) => {},
                    }
                    continue;
                }

                let force_sync = route_blocker_config::take_force_sync_flag();

                if !force_sync {
                    let interval_secs = route_blocker_config::get_sync_interval_secs();
                    let next_sync = route_blocker_config::calculate_next_sync();
                    route_blocker_config::set_next_sync_at(next_sync);

                    let sleep = tokio::time::sleep(Duration::from_secs(interval_secs));
                    tokio::pin!(sleep);

                    tokio::select! {
                        _ = &mut sleep => {},
                        _ = notify.notified() => {
                            continue;
                        }
                    }
                }

                if route_blocker_config::is_paused() {
                    continue;
                }

                route_blocker_config::set_sync_running(true);
                let sync_start = chrono::Utc::now();
                let job_started = ruxlog::services::job_log::epoch_now();

                let sync_result = RouteBlockerService::initialize_cache(&state_for_blocker).await;
                let outcome = match &sync_result {
                    Ok(_) => ruxlog::services::job_log::OUTCOME_OK,
                    Err(_) => ruxlog::services::job_log::OUTCOME_ERROR,
                };
                if let Err(err) = &sync_result {
                    tracing::error!(
                        error = %err,
                        "Periodic route blocker cache sync failed"
                    );
                } else {
                    tracing::info!("Periodic route blocker cache sync completed successfully");
                }
                ruxlog::services::job_log::record(
                    &state_for_blocker.sea_db,
                    "route_blocker_sync",
                    job_started,
                    ruxlog::services::job_log::epoch_now(),
                    outcome,
                    None,
                )
                .await;

                route_blocker_config::set_last_sync_at(sync_start);
                route_blocker_config::set_sync_running(false);
                route_blocker_config::set_next_sync_at(route_blocker_config::calculate_next_sync());
            }
        });
    }

    ruxlog::services::scheduler::start_scheduler(state.clone());

    tracing::info!("SQLite session store established.");
    {
        let sweep_store = session_store.clone();
        let sweep_db = state.sea_db.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(3600));
            loop {
                ticker.tick().await;
                let started = ruxlog::services::job_log::epoch_now();
                let result = sweep_store.delete_expired().await;
                let outcome = match &result {
                    Ok(_) => ruxlog::services::job_log::OUTCOME_OK,
                    Err(_) => ruxlog::services::job_log::OUTCOME_ERROR,
                };
                if let Err(e) = &result {
                    tracing::warn!(error = %e, "session store expired-row sweep failed (non-fatal)");
                }
                ruxlog::services::job_log::record(
                    &sweep_db,
                    "session_store_sweep",
                    started,
                    ruxlog::services::job_log::epoch_now(),
                    outcome,
                    None,
                )
                .await;
            }
        });
    }
    let cookie_key = Key::derive_from(settings.cookie_key.as_bytes());

    let cookie_secure = settings.http.cookie_secure;

    let session_layer = SessionManagerLayer::new((*session_store).clone())
        .with_expiry(Expiry::OnInactivity(time::Duration::hours(24 * 14)))
        .with_same_site(SameSite::Lax)
        .with_secure(cookie_secure)
        .with_http_only(true)
        .with_path(settings.http.session_cookie_path.clone())
        .with_name("ruxlog.sid")
        .with_private(cookie_key);

    let compression = CompressionLayer::new();
    let cors = CorsLayer::new()
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers(middlewares::cors::private_request_headers())
        .expose_headers(vec![
            axum::http::header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::header::SET_COOKIE,
            axum::http::HeaderName::from_static("x-eq-session-rotated"),
        ])
        .allow_origin(AllowOrigin::list(allowed_origins.header_values().to_vec()))
        .allow_credentials(true)
        .max_age(Duration::from_secs(7200));

    let ip_source = settings.http.ip_source.clone();
    let trusted_proxy_cidrs = middlewares::client_ip::TrustedProxyCidrs(std::sync::Arc::new(
        settings.http.trusted_proxy_cidrs.clone(),
    ));
    let internal_token: std::sync::Arc<str> =
        std::sync::Arc::<str>::from(settings.rate_limit.internal_token.as_str());

    let ingress_marker = middlewares::client_ip::IngressMarker(std::sync::Arc::from(
        ruxlog::config::settings::ingress().edge_marker.as_str(),
    ));

    let private = router::router(state.clone())
        .layer(middleware::from_fn(
            middlewares::client_ip::resolve_client_ip,
        ))
        .layer(axum::Extension(ingress_marker.clone()))
        .layer(ip_source.clone().into_extension())
        .layer(axum::Extension(trusted_proxy_cidrs.clone()))
        .layer(axum::Extension(middlewares::client_ip::InternalApiToken(
            internal_token.clone(),
        )))
        .layer(compression.clone())
        .layer(middleware::from_fn(middlewares::cors::origin_guard))
        .layer(axum::Extension(state.clone()))
        .layer(middleware::from_fn(middlewares::static_csrf::csrf_guard))
        .layer(middleware::from_fn(
            middlewares::native_session::keep_native_alive,
        ))
        .layer(session_layer)
        .layer(middleware::from_fn(middlewares::native_session::transport))
        .layer(cors)
        .layer(middlewares::route_blocker::RouteBlockerLayer::new(
            state.clone(),
        ))
        .layer(middleware::from_fn(middlewares::cors::private_no_store))
        .layer(middleware::from_fn(
            middlewares::security_headers::security_headers,
        ));

    let escalation: Option<std::sync::Arc<dyn rux_request_gate::Escalation>> = {
        let cfg = match ruxlog::config::settings::EscalationConfig::from_env(
            settings.rate_limit.active_ban_max,
        ) {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("Configuration error: {e}");
                std::process::exit(1);
            }
        };
        if cfg.enabled {
            tracing::info!(
                allowlist_entries = cfg.allowlist.len(),
                temp_after = cfg.temp_after,
                long_after = cfg.long_after,
                "Quran ban escalation ENABLED (W3a)"
            );
            let engine: std::sync::Arc<dyn rux_request_gate::Escalation> = std::sync::Arc::new(
                ruxlog::services::rate_limit_store::escalation::EscalationEngine::new(
                    cfg,
                    state.gate_store.clone(),
                ),
            );
            Some(engine)
        } else {
            tracing::debug!("Quran ban escalation disabled (W3a default-off)");
            None
        }
    };

    let quran = ruxlog::modules::quran_v1::routes()
        .merge(
            ruxlog::modules::quran_v1::search_route()
                .layer(middlewares::rate_limit::rate_limit_layer(&state, 30, 60)),
        )
        .layer(middleware::from_fn(
            ruxlog::modules::quran_v1::error::shape_routing_errors,
        ));
    let public = router::with_observability(quran)
        .layer(compression)
        .layer(middlewares::rate_limit::quran_health_layer(&state))
        .layer(middlewares::rate_limit::quran_internal_md_layer(&state))
        .layer(middlewares::rate_limit::quran_internal_range_layer(&state))
        .layer(middlewares::rate_limit::quran_internal_layer(&state))
        .layer(middlewares::rate_limit::quran_content_layer(&state).with_escalation(escalation))
        .layer(middleware::from_fn(
            middlewares::client_ip::resolve_client_ip,
        ))
        .layer(axum::Extension(ingress_marker))
        .layer(ip_source.into_extension())
        .layer(axum::Extension(trusted_proxy_cidrs))
        .layer(axum::Extension(middlewares::client_ip::InternalApiToken(
            internal_token,
        )))
        .layer(axum::Extension(state.clone()))
        .layer(ruxlog::modules::quran_v1::cors::public_cors_layer())
        .layer(middleware::from_fn(
            middlewares::security_headers::security_headers,
        ));

    let app = axum::Router::new()
        .merge(private)
        .nest("/quran", public)
        .with_state(state);

    let host = settings.http.host.clone();
    let port = settings.http.port.clone();
    let address = format!("{}:{}", host, port);
    let address = address.parse::<std::net::SocketAddr>()?;
    tracing::info!("Listening on http://{}", address);
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
