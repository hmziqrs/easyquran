use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use ipnet::IpNet;
use rux_request_gate::{BlockScope, Escalation, InMemoryStore, RateLimitStore, RequestIdentity};
use tracing::warn;

use crate::config::settings::EscalationConfig;
use crate::modules::admin_bans_v1::dto::BanUnit;
use crate::modules::quran_v1::error::QuranErrorClass;

type Epoch = i64;

fn now_epoch() -> Epoch {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, Default)]
struct SuspiciousWindow {
    window_epoch: Epoch,
    count: u32,
}

pub struct EscalationEngine {
    cfg: EscalationConfig,
    store: Arc<InMemoryStore>,
    suspicious: Mutex<HashMap<String, SuspiciousWindow>>,
}

impl EscalationEngine {
    pub fn new(cfg: EscalationConfig, store: Arc<InMemoryStore>) -> Self {
        Self {
            cfg,
            store,
            suspicious: Mutex::new(HashMap::new()),
        }
    }

    #[allow(dead_code)]
    pub fn enabled(&self) -> bool {
        self.cfg.enabled
    }

    fn external_ip(identity: &RequestIdentity) -> Option<IpAddr> {
        match identity {
            RequestIdentity::External(ip) => Some(*ip),
            _ => None,
        }
    }

    fn allowlisted(&self, ip: IpAddr) -> bool {
        self.cfg
            .allowlist
            .iter()
            .any(|net: &IpNet| net.contains(&ip))
    }

    fn ban_key(&self, unit_str: &str) -> String {
        format!("{}:{unit_str}", self.cfg.key_prefix)
    }

    fn suspicious_count_for(&self, unit_str: &str) -> u32 {
        self.suspicious
            .lock()
            .expect("suspicious map poisoned")
            .get(unit_str)
            .map(|w| w.count)
            .unwrap_or(0)
    }

    fn prune_suspicious_capacity(map: &mut HashMap<String, SuspiciousWindow>, max: usize) {
        if map.len() <= max {
            return;
        }
        let mut entries: Vec<(String, Epoch)> = map
            .iter()
            .map(|(k, v)| (k.clone(), v.window_epoch))
            .collect();
        entries.sort_by_key(|(_, e)| *e);
        let to_remove = map.len().saturating_sub(max);
        for (k, _) in entries.into_iter().take(to_remove) {
            map.remove(&k);
        }
    }
}

#[async_trait]
impl Escalation for EscalationEngine {
    async fn active_ban(&self, identity: &RequestIdentity) -> Option<u64> {
        if !self.cfg.enabled {
            return None;
        }
        let ip = Self::external_ip(identity)?;
        if self.allowlisted(ip) {
            return None;
        }
        let unit = BanUnit::from_ip(ip)?;
        let ban_key = self.ban_key(&unit.canonical());
        match self.store.ban_status(&ban_key).await {
            Ok(Some(status)) => {
                let now = now_epoch();
                if status.block_until_at > now {
                    Some((status.block_until_at - now) as u64)
                } else {
                    None
                }
            }
            Ok(None) => None,
            Err(e) => {
                warn!(error = %e, "ban_status read failed (best-effort, no short-circuit)");
                None
            }
        }
    }

    fn observe_allowed(
        &self,
        identity: &RequestIdentity,
        count: u64,
        response: &axum::response::Response,
    ) {
        if !self.cfg.enabled {
            return;
        }
        let ip = match Self::external_ip(identity) {
            Some(ip) => ip,
            None => return,
        };
        if self.allowlisted(ip) {
            return;
        }
        let unit = match BanUnit::from_ip(ip) {
            Some(u) => u,
            None => return,
        };
        let unit_str = unit.canonical();
        let class = response.extensions().get::<QuranErrorClass>();
        let now = now_epoch();
        let mut map = self.suspicious.lock().expect("suspicious map poisoned");
        if map.len() > self.cfg.max_tracked_identities {
            Self::prune_suspicious_capacity(&mut map, self.cfg.max_tracked_identities);
        }
        let entry = map.entry(unit_str).or_insert(SuspiciousWindow {
            window_epoch: now,
            count: 0,
        });
        if count == 1 {
            entry.window_epoch = now;
            entry.count = 0;
        }
        if class.is_some() {
            entry.count = entry.count.saturating_add(1);
        }
    }

    async fn on_first_block(&self, identity: &RequestIdentity) -> Option<u64> {
        if !self.cfg.enabled {
            return None;
        }
        let ip = Self::external_ip(identity)?;
        if self.allowlisted(ip) {
            return None;
        }
        let unit = BanUnit::from_ip(ip)?;
        let unit_str = unit.canonical();
        let ban_key = self.ban_key(&unit_str);

        if self.suspicious_count_for(&unit_str) < self.cfg.suspicious_4xx_per_window {
            return None;
        }

        let long_window = Duration::from_secs(self.cfg.long_window_secs);
        let temp_window = Duration::from_secs(self.cfg.temp_window_secs);

        if self.store.ban_unit_history_count() >= self.cfg.max_tracked_identities {
            self.store.prune_escalation_history(long_window);
            if self.store.ban_unit_history_count() >= self.cfg.max_tracked_identities {
                self.store.incr_saturation();
                warn!(
                    unit = %unit_str,
                    "escalation history at capacity; declining new ban, fixed limiting continues"
                );
                return None;
            }
        }

        let counts = match self
            .store
            .record_qualifying(&ban_key, temp_window, long_window)
            .await
        {
            Ok(c) => c,
            Err(e) => {
                warn!(error = %e, "record_qualifying failed (best-effort)");
                return None;
            }
        };

        if self.store.active_ban_count() >= self.cfg.max_active_bans {
            self.store.incr_saturation();
            warn!(
                unit = %unit_str,
                "active-ban set at capacity; declining new ban creation, fixed limiting continues"
            );
            return None;
        }

        if counts.long_count >= self.cfg.long_after {
            let dur = Duration::from_secs(self.cfg.long_duration_secs);
            if let Err(e) = self.store.set_block(&ban_key, BlockScope::Long, dur).await {
                warn!(error = %e, "set_block Long failed (best-effort)");
                return None;
            }
            tracing::info!(unit = %unit_str, scope = "Long", "escalated: qualifying-window threshold met");
            return Some(self.cfg.long_duration_secs);
        }
        if counts.temp_count >= self.cfg.temp_after {
            let dur = Duration::from_secs(self.cfg.temp_duration_secs);
            if let Err(e) = self.store.set_block(&ban_key, BlockScope::Temp, dur).await {
                warn!(error = %e, "set_block Temp failed (best-effort)");
                return None;
            }
            tracing::info!(unit = %unit_str, scope = "Temp", "escalated: qualifying-window threshold met");
            return Some(self.cfg.temp_duration_secs);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn cfg_with(temp_after: u32, long_after: u32, suspicious: u32) -> EscalationConfig {
        EscalationConfig {
            enabled: true,
            key_prefix: "quran-ban",
            temp_after,
            temp_window_secs: 3600,
            temp_duration_secs: 3600,
            long_after,
            long_window_secs: 86400,
            long_duration_secs: 604800,
            suspicious_4xx_per_window: suspicious,
            max_tracked_identities: 10_000,
            max_active_bans: 2_000,
            allowlist: Vec::new(),
        }
    }

    fn ip(a: u8, b: u8, c: u8, d: u8) -> RequestIdentity {
        RequestIdentity::External(IpAddr::V4(Ipv4Addr::new(a, b, c, d)))
    }

    fn suspicious_response() -> axum::response::Response {
        let mut resp = axum::response::Response::new(axum::body::Body::empty());
        resp.extensions_mut().insert(QuranErrorClass::UnknownRoute);
        resp
    }

    fn clean_response() -> axum::response::Response {
        axum::response::Response::new(axum::body::Body::empty())
    }

    async fn run_window_to_block(
        eng: &EscalationEngine,
        identity: &RequestIdentity,
        max: u64,
        suspicious_responses: u32,
    ) -> Option<u64> {
        for c in 1..=max {
            let resp = if c as u32 <= suspicious_responses {
                suspicious_response()
            } else {
                clean_response()
            };
            eng.observe_allowed(identity, c, &resp);
        }
        eng.on_first_block(identity).await
    }

    #[tokio::test]
    async fn disabled_engine_never_bans_or_observes() {
        let store = Arc::new(InMemoryStore::default());
        let mut cfg = cfg_with(5, 20, 1);
        cfg.enabled = false;
        let eng = EscalationEngine::new(cfg, store.clone());

        let id = ip(203, 0, 113, 5);
        for c in 1..=5u64 {
            eng.observe_allowed(&id, c, &suspicious_response());
        }
        assert!(eng.on_first_block(&id).await.is_none());
        assert!(eng.active_ban(&id).await.is_none());
        assert!(store.ban_unit_history_count() == 0);
    }

    #[tokio::test]
    async fn volume_without_suspicious_shape_never_bans() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 20), store.clone());
        let id = ip(198, 51, 100, 7);

        for _ in 0..30 {
            let created = run_window_to_block(&eng, &id, 600, 0).await;
            assert!(created.is_none(), "raw volume must never create a ban");
        }
        assert!(eng.active_ban(&id).await.is_none());
        assert_eq!(store.ban_unit_history_count(), 0);
    }

    #[tokio::test]
    async fn qualifying_windows_reach_temp_then_long() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 20), store.clone());
        let id = ip(203, 0, 113, 10);
        let ban_key = "quran-ban:203.0.113.10/32";

        for _ in 0..5 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        let status = store
            .ban_status(ban_key)
            .await
            .unwrap()
            .expect("Temp ban expected after 5 qualifying windows");
        assert_eq!(status.scope, BlockScope::Temp);

        for _ in 5..20 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        let status2 = store
            .ban_status(ban_key)
            .await
            .unwrap()
            .expect("ban expected after long threshold");
        assert_eq!(
            status2.scope,
            BlockScope::Long,
            "Long must win once the long threshold is met"
        );
    }

    #[tokio::test]
    async fn long_wins_when_both_thresholds_match_in_one_window() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 5, 20), store.clone());
        let id = ip(203, 0, 113, 20);

        for _ in 0..5 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        let status = store
            .ban_status("quran-ban:203.0.113.20/32")
            .await
            .unwrap()
            .expect("ban expected");
        assert_eq!(status.scope, BlockScope::Long);
    }

    #[tokio::test]
    async fn active_ban_blocks_request_one_after_window_rollover() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 20), store.clone());
        let id = ip(203, 0, 113, 30);
        let ban_key = "quran-ban:203.0.113.30/32".to_string();

        for _ in 0..5 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        assert!(eng.active_ban(&id).await.is_some());

        eng.observe_allowed(&id, 1, &clean_response());
        assert!(
            eng.active_ban(&id).await.is_some(),
            "active ban must hold after fixed-window rollover"
        );
        assert!(store.ban_status(&ban_key).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn active_ban_survives_restart_via_snapshot_restore() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 20), store.clone());
        let id = ip(203, 0, 113, 40);
        for _ in 0..5 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        let snaps = store.snapshot();
        let store2 = Arc::new(InMemoryStore::default());
        store2.restore(snaps);
        let eng2 = EscalationEngine::new(cfg_with(5, 20, 20), store2.clone());
        assert!(
            eng2.active_ban(&id).await.is_some(),
            "ban must survive restart via L2 snapshot/restore"
        );
    }

    #[tokio::test]
    async fn observe_allowed_never_appends_qualifying_history() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 5), store.clone());
        let id = ip(203, 0, 113, 50);

        for c in 1..=600u64 {
            eng.observe_allowed(&id, c, &suspicious_response());
        }
        assert_eq!(
            store.ban_unit_history_count(),
            0,
            "observe_allowed must not create qualifying history"
        );
        eng.on_first_block(&id).await;
        assert_eq!(store.ban_unit_history_count(), 1);
    }

    #[tokio::test]
    async fn allowlisted_identity_never_bans() {
        let mut cfg = cfg_with(5, 20, 1);
        cfg.allowlist = vec!["203.0.113.0/24".parse().unwrap()];
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg, store.clone());
        let id = ip(203, 0, 113, 77);

        for _ in 0..50 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        assert!(
            eng.active_ban(&id).await.is_none(),
            "allowlisted IP never bans"
        );
        assert_eq!(store.ban_unit_history_count(), 0);
    }

    #[tokio::test]
    async fn internal_identity_never_bans() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(5, 20, 1), store.clone());
        let id = RequestIdentity::InternalService(rux_request_gate::InternalServiceId::WebSsr);

        for _ in 0..50 {
            run_window_to_block(&eng, &id, 600, 20).await;
        }
        assert!(
            eng.active_ban(&id).await.is_none(),
            "internal identity never bans"
        );
        assert_eq!(store.ban_unit_history_count(), 0);
    }

    #[tokio::test]
    async fn capacity_saturation_preserves_active_bans_and_fixed_limiting() {
        let mut cfg = cfg_with(1, 100, 1);
        cfg.max_tracked_identities = 2;
        cfg.max_active_bans = 2;
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg, store.clone());

        let a = ip(10, 0, 0, 1);
        let b = ip(10, 0, 0, 2);
        run_window_to_block(&eng, &a, 10, 1).await;
        run_window_to_block(&eng, &b, 10, 1).await;
        assert!(eng.active_ban(&a).await.is_some());
        assert!(eng.active_ban(&b).await.is_some());

        let started = now_epoch();
        while now_epoch() == started {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let c = ip(10, 0, 0, 3);
        let created = run_window_to_block(&eng, &c, 10, 1).await;
        assert!(created.is_none(), "capacity must decline a new ban");

        assert!(eng.active_ban(&a).await.is_some());
        assert!(eng.active_ban(&b).await.is_some());
        assert!(store.saturation_count() >= 1);
    }

    #[tokio::test]
    async fn suspicious_counter_resets_each_window() {
        let store = Arc::new(InMemoryStore::default());
        let eng = EscalationEngine::new(cfg_with(1, 100, 20), store.clone());
        let id = ip(203, 0, 113, 90);

        let r = run_window_to_block(&eng, &id, 600, 19).await;
        assert!(r.is_none());
        let r2 = run_window_to_block(&eng, &id, 600, 20).await;
        assert!(
            r2.is_some(),
            "fresh window with threshold suspicious events qualifies"
        );
    }
}
