//! Deep links (docs/plans/native-shared.md N4, contracts/routes.md):
//! `easyquran://…` links (every platform, through NSH core's URL schemes,
//! `nsh.json` `"schemes"`) and `https://easyquran.fyi/…` Universal Links
//! (iOS, macOS) and App Links (Android), delivered by `nsh-deep-links`.
//!
//! Every link is parsed by `eq_core::routes::parse_url` and opened through
//! [`route_from_url`] (which maps `parse_url`'s link with
//! `route_from_link`, plus the native-only paths). A link of the app whose
//! path names no screen, or a reader / zikr target that does not exist,
//! opens the not-found page (web `+error.svelte` 404).
//! A desktop launch argument (`easyquran easyquran://surah/al-fatiha`) is
//! read by `main` too, for `cargo run` and hosts that pass the URL on the
//! command line. Launch and platform delivery share a duplicate window.
//! On Apple, both the delegate inbox and NSH core can deliver one link.

use std::{
    collections::HashMap,
    sync::OnceLock,
    time::{Duration, Instant},
};

#[cfg(not(target_arch = "wasm32"))]
use eq_core::routes::HOSTS;
#[cfg(not(target_arch = "wasm32"))]
use nsh_core::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use nsh_deep_links::{DeepLinks, ErrorKind, RouteTable};

use crate::shell::{
    nav,
    routes::{Route, route_from_url},
};

/// The scheme the app answers to.
pub const SCHEME: &str = "easyquran://";

/// A deep link from the desktop launch arguments, read once at startup.
static PENDING: OnceLock<String> = OnceLock::new();

const DUPLICATE_WINDOW: Duration = Duration::from_secs(1);

#[derive(Default)]
struct LinkDelivery {
    recent: HashMap<String, Instant>,
}

impl LinkDelivery {
    fn route(&mut self, url: &str, now: Instant) -> Option<Route> {
        self.recent
            .retain(|_, opened| now.duration_since(*opened) < DUPLICATE_WINDOW);
        if self.recent.contains_key(url) {
            return None;
        }
        let route = route_from_url(url)?;
        self.recent.insert(url.to_owned(), now);
        Some(route)
    }

    fn open(&mut self, url: &str) {
        if let Some(route) = self.route(url, Instant::now()) {
            nav::open(route);
        }
    }
}

/// Stages `url` from the launch arguments (`main`, before the engine ran).
pub fn from_launch(url: impl Into<String>) {
    let _ = PENDING.set(url.into());
}

/// Opens the launch argument, once, then listens for the platform's links
/// for the rest of the run (called from the shell's install).
pub fn open_pending() {
    let mut delivery = LinkDelivery::default();
    if let Some(url) = PENDING.get() {
        delivery.open(url);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        spawn(listen(delivery));
    }
}

/// The library's table: the app's prefixes (its scheme, and the hosts as
/// the verified-link allowlist), with one catch-all screen, so every link
/// of the app reaches [`LinkDelivery::open`], which routes by `eq_core`.
#[cfg(not(target_arch = "wasm32"))]
fn table() -> Option<RouteTable> {
    let mut prefixes: Vec<String> = HOSTS.iter().map(|h| format!("https://{h}")).collect();
    prefixes.push(SCHEME.to_owned());
    let config = serde_json::json!({
        "prefixes": prefixes,
        "screens": { "Root": "", "Any": "*" },
    });
    match RouteTable::from_config(&config) {
        Ok(table) => Some(table),
        Err(e) => {
            log::warn!("deep links: route table refused ({})", e.code());
            None
        }
    }
}

/// Whether delivery ends after `kind` (a cancel or a platform failure),
/// not just the one link.
#[cfg(not(target_arch = "wasm32"))]
fn ends_delivery(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::InvalidUrl
            | ErrorKind::UrlTooLarge
            | ErrorKind::DisallowedScheme
            | ErrorKind::HostNotAllowed
            | ErrorKind::NoRoute
            | ErrorKind::InvalidParameter
            | ErrorKind::UnsupportedPlatform
    )
}

#[cfg(not(target_arch = "wasm32"))]
async fn listen(mut delivery: LinkDelivery) {
    let Some(table) = table() else {
        return;
    };
    let links = DeepLinks::platform(table);
    match links.initial().await {
        Ok(Some(link)) => delivery.open(&link.url),
        Ok(None) => {}
        Err(e) => log::info!("deep links: launch link refused ({})", e.code()),
    }
    loop {
        match links.next().await {
            Ok(link) => delivery.open(&link.url),
            Err(e) if ends_delivery(e.kind()) => {
                log::info!("deep links: delivery ended ({})", e.code());
                return;
            }
            Err(e) => log::info!("deep links: link refused ({})", e.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_universal_links_route_once_per_window() {
        let mut delivery = LinkDelivery::default();
        let now = Instant::now();
        let link = "https://easyquran.fyi/page/3";

        assert!(matches!(delivery.route(link, now), Some(Route::Reader(_))));
        assert!(delivery.route(link, now).is_none());
        assert!(
            delivery
                .route("https://easyquran.fyi/page/4", now)
                .is_some()
        );
        assert!(
            delivery
                .route(link, now + Duration::from_millis(500))
                .is_none()
        );
        assert!(delivery.route(link, now + DUPLICATE_WINDOW).is_some());
    }
}
