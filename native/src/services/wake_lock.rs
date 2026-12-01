//! Keeps the screen on while a repeat runs (the web's `holdScreenAwake`),
//! through `nsh-wake-lock`: an IOKit assertion on macOS, the idle timer on
//! iOS, `FLAG_KEEP_SCREEN_ON` on Android, a power request on Windows, the
//! inhibit call on Linux.

use std::{cell::RefCell, rc::Rc};

use nsh_core::prelude::*;
use nsh_wake_lock::{WakeLockGuard, WakeLockOptions};

/// The screen stays on until this guard drops. Taking the lock is async: a
/// guard dropped before the platform answered releases the lock as soon as
/// it lands.
#[must_use = "dropping the guard lets the screen sleep"]
pub struct WakeLock {
    _held: Rc<RefCell<Option<WakeLockGuard>>>,
    /// Dropping it cancels a lock still being taken.
    _taking: Spawned<()>,
}

impl WakeLock {
    pub fn acquire() -> Self {
        let held = Rc::new(RefCell::new(None));
        let slot = Rc::downgrade(&held);
        // Detached: the effect that asks for the lock reruns, and a rerun
        // must not cancel a lock still being taken.
        let taking = Owner::detached().run(|| {
            spawn(async move {
                let guard = match nsh_wake_lock::WakeLock::new().acquire(&options()).await {
                    Ok(guard) => guard,
                    Err(e) => {
                        log::warn!("wake lock refused: {}", e.code());
                        return;
                    }
                };
                // Gone already: the guard drops here and releases the lock.
                if let Some(slot) = slot.upgrade() {
                    *slot.borrow_mut() = Some(guard);
                }
            })
        });
        Self {
            _held: held,
            _taking: taking,
        }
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
