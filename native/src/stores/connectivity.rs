#[cfg(not(target_arch = "wasm32"))]
use nsh_connectivity::{Configuration, Connectivity, NetworkState, Reachability};
use nsh_core::prelude::*;

use crate::stores::sync::SyncStore;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Online(Option<bool>);

pub fn online() -> bool {
    global::<Online>().with(|o| o.0.unwrap_or(true))
}

pub fn start(sync: SyncStore) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        spawn(async move { watch(sync).await });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = sync;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn is_online(state: &NetworkState) -> bool {
    state.is_connected && state.is_internet_reachable != Reachability::Unreachable
}

#[cfg(not(target_arch = "wasm32"))]
fn publish(sync: SyncStore, now: bool) {
    let signal = global::<Online>();
    if signal.with_untracked(|o| o.0) == Some(now) {
        return;
    }
    signal.set(Online(Some(now)));
    sync.set_online(now);
}

#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub fn debug_publish(sync: SyncStore, online: bool) {
    publish(sync, online);
}

#[cfg(not(target_arch = "wasm32"))]
async fn watch(sync: SyncStore) {
    let connectivity = Connectivity::new();
    connectivity.configure(Configuration {
        probe_on_events: false,
        ..Configuration::default()
    });
    let mut states = match connectivity.subscribe().await {
        Ok(states) => states,
        Err(e) => {
            log::info!("connectivity watch unavailable: {}", e.code());
            return;
        }
    };
    loop {
        let now = is_online(&states.borrow_and_update());
        publish(sync, now);
        if states.changed().await.is_err() {
            return;
        }
    }
}
