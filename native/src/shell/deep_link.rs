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

pub const SCHEME: &str = "easyquran://";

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

pub fn from_launch(url: impl Into<String>) {
    let _ = PENDING.set(url.into());
}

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
