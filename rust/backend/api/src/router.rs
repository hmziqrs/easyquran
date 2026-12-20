use axum::{
    extract::State,
    http::{header, StatusCode},
    middleware,
    routing::{get, post},
    Json, Router,
};
use tower_http::{
    timeout::TimeoutLayer,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
    LatencyUnit,
};
use tracing::Level;

use crate::middlewares::{
    auth_marker, http_metrics, rate_limit, request_id_middleware, security_headers,
};
use crate::modules::{
    auth_v1, category_v1, csrf_v1, feed_v1, mail_v1, media_v1, post_v1, search_v1, tag_v1, user_v1,
};

use crate::modules::google_auth_v1;

use crate::modules::{email_verification_v1, forgot_password_v1};

use crate::modules::post_comment_v1;

use crate::modules::newsletter_v1;

use crate::modules::report_v1;

use crate::modules::analytics_v1;

use crate::modules::admin_acl_v1;

use crate::modules::admin_route_v1;

use crate::modules::admin_bans_v1;
use crate::modules::admin_user_bans_v1;
use crate::modules::appeal_v1;

use crate::modules::admin_abuse_v1;
use crate::modules::admin_legal_hold_v1;
use crate::modules::admin_review_v1;

#[cfg(feature = "seed-system")]
use crate::modules::seed_v1;

use crate::modules::passkey_v1;
use crate::modules::{apple_auth_v1, discord_auth_v1, facebook_auth_v1, github_auth_v1};
use crate::modules::{
    bookmark_v1, device_v1, notification_v1, preference_v1, reading_session_v1, user_analytics_v1,
};

use crate::utils::sanitize::xml_escape;

use super::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    let web_auth_enabled = crate::config::settings::web_auth().enabled;
    let mut router = Router::new()
        .route("/healthz", get(health_check))
        .route("/robots.txt", get(robots_txt))
        .route(
            "/sitemap.xml",
            get(sitemap_xml).layer(rate_limit::rate_limit_layer(&state, 30, 60)),
        )
        .route(
            "/csrf/v1/generate",
            post(csrf_v1::controller::generate_capped)
                .layer(rate_limit::rate_limit_layer(&state, 60, 60)),
        );

    if web_auth_enabled {
        router = router.nest(
            "/auth/v1",
            auth_v1::routes()
                .layer(rate_limit::rate_limit_layer(&state, 100, 60))
                .layer(middleware::from_fn(auth_marker::emit_marker)),
        );
        router = router.nest(
            "/auth/google/v1",
            google_auth_v1::routes()
                .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                .layer(middleware::from_fn(auth_marker::emit_marker)),
        );
        router = router
            .nest(
                "/email_verification/v1",
                email_verification_v1::routes().layer(rate_limit::rate_limit_layer(&state, 20, 60)),
            )
            .nest(
                "/forgot_password/v1",
                forgot_password_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
            );
        router = router.nest(
            "/passkey/v1",
            passkey_v1::routes()
                .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                .layer(middleware::from_fn(auth_marker::emit_marker)),
        );
        router = router
            .nest(
                "/auth/facebook/v1",
                facebook_auth_v1::routes()
                    .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                    .layer(middleware::from_fn(auth_marker::emit_marker)),
            )
            .nest(
                "/auth/github/v1",
                github_auth_v1::routes()
                    .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                    .layer(middleware::from_fn(auth_marker::emit_marker)),
            )
            .nest(
                "/auth/discord/v1",
                discord_auth_v1::routes()
                    .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                    .layer(middleware::from_fn(auth_marker::emit_marker)),
            )
            .nest(
                "/auth/apple/v1",
                apple_auth_v1::routes()
                    .layer(rate_limit::rate_limit_layer(&state, 60, 60))
                    .layer(middleware::from_fn(auth_marker::emit_marker)),
            );
    }

    router = router.nest(
        "/user/v1",
        user_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
    );

    router = router.nest(
        "/post/v1",
        post_v1::routes()
            .layer(rate_limit::rate_limit_layer(&state, 200, 60))
            .merge(
                post_v1::track_view_routes().layer(rate_limit::rate_limit_layer(&state, 30, 60)),
            ),
    );

    router = router.nest(
        "/post/comment/v1",
        post_comment_v1::routes().layer(rate_limit::rate_limit_layer(&state, 100, 60)),
    );

    router = router
        .nest(
            "/category/v1",
            category_v1::routes().layer(rate_limit::rate_limit_layer(&state, 120, 60)),
        )
        .nest(
            "/tag/v1",
            tag_v1::routes().layer(rate_limit::rate_limit_layer(&state, 120, 60)),
        )
        .nest(
            "/mail/v1",
            mail_v1::routes().layer(rate_limit::rate_limit_layer(&state, 30, 60)),
        )
        .nest(
            "/feed/v1",
            feed_v1::routes().layer(rate_limit::rate_limit_layer(&state, 120, 60)),
        )
        .nest(
            "/search/v1",
            search_v1::routes().layer(rate_limit::rate_limit_layer(&state, 30, 60)),
        );

    router = router.nest(
        "/newsletter/v1",
        newsletter_v1::routes().layer(rate_limit::rate_limit_layer(&state, 100, 60)),
    );

    router = router.nest(
        "/report/v1",
        report_v1::routes().layer(rate_limit::rate_limit_layer(&state, 30, 60)),
    );

    router = router.nest(
        "/analytics/v1",
        analytics_v1::routes().layer(rate_limit::rate_limit_layer(&state, 120, 60)),
    );

    router = router.nest(
        "/admin/route/v1",
        admin_route_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
    );

    router = router.nest(
        "/admin/acl/v1",
        admin_acl_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
    );

    router =
        router.merge(admin_bans_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)));

    router =
        router.merge(admin_abuse_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)));

    router =
        router.merge(admin_review_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)));

    router = router
        .merge(admin_legal_hold_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)));

    if admin_user_bans_v1::controller::writes_enabled() {
        router = router.nest(
            "/admin/users/bans",
            admin_user_bans_v1::routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
        );
        router = router.nest(
            "/appeal/v1",
            appeal_v1::routes().layer(rate_limit::rate_limit_layer(&state, 10, 60)),
        );
    }

    router = router
        .nest(
            "/device/v1",
            device_v1::routes(&state).layer(rate_limit::rate_limit_layer(&state, 100, 60)),
        )
        .nest(
            "/notification/v1",
            notification_v1::routes().layer(rate_limit::rate_limit_layer(&state, 100, 60)),
        )
        .nest(
            "/bookmark/v1",
            rate_limit::authenticated_write_limits(
                bookmark_v1::routes(),
                &state,
                "bookmark:sync",
                rate_limit::SYNC_USER_MAX,
                rate_limit::SYNC_IP_MAX,
                rate_limit::SUBJECT_WINDOW_SECS,
            ),
        )
        .nest(
            "/preference/v1",
            rate_limit::authenticated_write_limits(
                preference_v1::routes(),
                &state,
                "preference:sync",
                rate_limit::SYNC_USER_MAX,
                rate_limit::SYNC_IP_MAX,
                rate_limit::SUBJECT_WINDOW_SECS,
            ),
        )
        .nest(
            "/reading-session/v1",
            rate_limit::authenticated_write_limits(
                reading_session_v1::routes(),
                &state,
                "session:sync",
                rate_limit::SYNC_USER_MAX,
                rate_limit::SYNC_IP_MAX,
                rate_limit::SUBJECT_WINDOW_SECS,
            ),
        )
        .nest(
            "/user/analytics/v1",
            rate_limit::authenticated_write_limits(
                user_analytics_v1::routes(),
                &state,
                "analytics:events",
                rate_limit::ANALYTICS_USER_MAX,
                rate_limit::ANALYTICS_IP_MAX,
                rate_limit::SUBJECT_WINDOW_SECS,
            ),
        );

    #[cfg(feature = "openapi")]
    {
        use utoipa::OpenApi;
        use utoipa_swagger_ui::SwaggerUi;

        router = router.merge(
            SwaggerUi::new("/api/docs").url("/api/docs.json", crate::docs::ApiDoc::openapi()),
        );
    }

    // why: browsers may silently replay 408 responses, so timeouts return 504.
    router = router.layer(TimeoutLayer::with_status_code(
        StatusCode::GATEWAY_TIMEOUT,
        crate::config::settings::request_timeout(),
    ));

    if crate::services::image_moderation::media_upload_enabled() {
        router = router.nest(
            "/media/v1",
            media_v1::routes().layer(rate_limit::rate_limit_layer(&state, 30, 60)),
        );
    }
    router = router.nest(
        "/user/v1",
        user_v1::erase_routes().layer(rate_limit::rate_limit_layer(&state, 60, 60)),
    );

    #[cfg(feature = "seed-system")]
    {
        router = router.nest(
            "/admin/seed/v1",
            seed_v1::routes().layer(rate_limit::rate_limit_layer(&state, 20, 60)),
        );
    }

    with_observability(router)
}

pub fn with_observability(router: Router<AppState>) -> Router<AppState> {
    router
        .route_layer(middleware::from_fn(http_metrics::track_metrics))
        .layer(middleware::from_fn(security_headers::security_headers))
        .layer(middleware::from_fn(request_id_middleware))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(
                    DefaultMakeSpan::new()
                        .level(Level::INFO)
                        .include_headers(false),
                )
                .on_response(
                    DefaultOnResponse::new()
                        .level(Level::INFO)
                        .latency_unit(LatencyUnit::Millis),
                ),
        )
}

async fn health_check(State(state): State<AppState>) -> (StatusCode, Json<serde_json::Value>) {
    let db_status = match state.sea_db.ping().await {
        Ok(()) => "ok",
        Err(_) => "error",
    };

    let healthy = db_status == "ok";
    let status = if healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        status,
        Json(serde_json::json!({
            "status": if healthy { "healthy" } else { "degraded" },
            "components": {
                "database": db_status,
            }
        })),
    )
}

async fn robots_txt() -> (
    StatusCode,
    [(axum::http::HeaderName, &'static str); 1],
    &'static str,
) {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain")],
        "User-agent: *\nAllow: /\nDisallow: /admin/\nDisallow: /api/\nDisallow: /auth/\n",
    )
}

async fn sitemap_xml(
    State(state): State<AppState>,
) -> Result<
    (
        StatusCode,
        [(axum::http::HeaderName, &'static str); 1],
        String,
    ),
    StatusCode,
> {
    use crate::db::sea_models::post;

    let posts = post::Entity::sitemap(&state.sea_db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let raw_base_url = state.settings.site.consumer_site_url.clone();
    let base_url = xml_escape(&raw_base_url);

    let mut urls = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    urls.push_str(&format!(
        "  <url><loc>{}/</loc><changefreq>daily</changefreq><priority>1.0</priority></url>\n",
        base_url
    ));

    for p in &posts {
        let lastmod = p.updated_at.to_rfc3339();
        let slug = xml_escape(&p.slug);
        urls.push_str(&format!(
            "  <url><loc>{}/posts/{}</loc><lastmod>{}</lastmod><changefreq>weekly</changefreq><priority>0.8</priority></url>\n",
            base_url, slug, lastmod
        ));
    }

    urls.push_str("</urlset>");

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml")],
        urls,
    ))
}

#[cfg(test)]
mod robots_tests {
    use super::robots_txt;

    #[tokio::test]
    async fn robots_names_no_foreign_sitemap_and_keeps_api_paths_closed() {
        let (status, _headers, body) = robots_txt().await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert!(
            !body.contains("ruxlog"),
            "robots must not name another site: {body}"
        );
        assert!(body.contains("Disallow: /api/"));
        assert!(body.contains("Disallow: /admin/"));
    }
}
