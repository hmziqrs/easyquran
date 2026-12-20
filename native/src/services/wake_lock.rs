use std::{cell::RefCell, rc::Rc};

use nsh_core::prelude::*;
use nsh_wake_lock::{WakeLockGuard, WakeLockOptions};

#[must_use = "dropping the guard lets the screen sleep"]
pub struct WakeLock {
    _held: Rc<RefCell<Option<WakeLockGuard>>>,
}

impl WakeLock {
    pub fn acquire() -> Self {
        let held = Rc::new(RefCell::new(None));
        let slot = Rc::downgrade(&held);
        Owner::detached().run(|| {
            spawn(async move {
                let guard = match nsh_wake_lock::WakeLock::new().acquire(&options()).await {
                    Ok(guard) => guard,
                    Err(e) => {
                        log::warn!("wake lock refused: {}", e.code());
                        return;
                    }
                };
                if let Some(slot) = slot.upgrade() {
                    *slot.borrow_mut() = Some(guard);
                }
            });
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
