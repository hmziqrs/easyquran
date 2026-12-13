use std::sync::{Arc, Mutex};

use nsh_wake_lock::{WakeLockGuard, WakeLockOptions};

#[must_use = "dropping the guard lets the screen sleep"]
pub struct WakeLock {
    _held: Arc<Mutex<Option<WakeLockGuard>>>,
}

impl WakeLock {
    pub fn acquire() -> Self {
        let held = Arc::new(Mutex::new(None));
        let slot = Arc::downgrade(&held);
        // why: QuickJS #[module] calls run outside a Rust reactive owner, so Owner::detached()+spawn panics; use a tiny worker thread instead.
        let _ = std::thread::Builder::new()
            .name("eq-wake-lock".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                let guard =
                    rt.block_on(async { nsh_wake_lock::WakeLock::new().acquire(&options()).await });
                match guard {
                    Ok(guard) => {
                        if let Some(slot) = slot.upgrade()
                            && let Ok(mut inner) = slot.lock()
                        {
                            *inner = Some(guard);
                        }
                    }
                    Err(e) => {
                        log::warn!("wake lock refused: {}", e.code());
                    }
                }
            });
        Self { _held: held }
    }
}

fn options() -> WakeLockOptions {
    let mut options = WakeLockOptions::default();
    options.display = true;
    options.reason = Some("Repeating a recitation".to_owned());
    options.app_name = Some("EasyQuran".to_owned());
    options.app_reverse_domain = Some("fyi.easyquran.app".to_owned());
    options
}
