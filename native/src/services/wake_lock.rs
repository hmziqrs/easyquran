//! Keeps the screen on while a repeat runs (the web's `holdScreenAwake`).
//! `nsh-wake-lock` at d13f6c9 requires `wasm-bindgen ^0.2.130`.
//! `nsh-extra` 0.7.1 and `nsh-secure-storage` both pin `=0.2.129`.

#[cfg(any(target_os = "macos", target_os = "ios"))]
use apple as platform;
#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "android",
    target_os = "windows",
    target_os = "linux"
)))]
use unsupported as platform;

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

thread_local! {
    static HELD: RefCell<Weak<platform::Held>> = const { RefCell::new(Weak::new()) };
}

fn share<T>(slot: &RefCell<Weak<T>>, acquire: impl FnOnce() -> Option<T>) -> Option<Rc<T>> {
    let mut slot = slot.borrow_mut();
    if let Some(held) = slot.upgrade() {
        return Some(held);
    }
    let held = Rc::new(acquire()?);
    *slot = Rc::downgrade(&held);
    Some(held)
}

/// The screen stays on until the last guard on this thread drops.
#[must_use = "dropping the guard lets the screen sleep"]
pub struct WakeLock {
    _held: Rc<platform::Held>,
}

impl WakeLock {
    pub fn acquire() -> Option<Self> {
        let held = HELD.with(|slot| share(slot, platform::acquire))?;
        Some(Self { _held: held })
    }
}

#[cfg(target_os = "macos")]
mod apple {
    //! An IOKit power assertion.

    use std::ffi::c_void;

    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        /// The `CFStringRef`s are toll-free bridged `NSString`s.
        fn IOPMAssertionCreateWithName(
            kind: *const c_void,
            level: u32,
            name: *const c_void,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    /// `kIOPMAssertionLevelOn`.
    const LEVEL_ON: u32 = 255;

    pub struct Held(u32);

    pub fn acquire() -> Option<Held> {
        let kind = NSString::from_str("PreventUserIdleDisplaySleep");
        let name = NSString::from_str(crate::APP_NAME);
        let mut id = 0;
        // SAFETY: IOKit's documented signature; both strings outlive the
        // call and `id` is an out parameter.
        let result = unsafe {
            IOPMAssertionCreateWithName(
                Retained::as_ptr(&kind).cast(),
                LEVEL_ON,
                Retained::as_ptr(&name).cast(),
                &raw mut id,
            )
        };
        (result == 0).then(|| Held(id))
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: the id `IOPMAssertionCreateWithName` gave, once.
            unsafe { IOPMAssertionRelease(self.0) };
        }
    }
}

#[cfg(target_os = "ios")]
mod apple {
    //! The application's idle timer, on the main queue.

    use std::cell::Cell;

    use dispatch2::DispatchQueue;
    use objc2::{
        msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject, Bool},
    };

    thread_local! {
        static IDLE_TIMER: Cell<(usize, Bool)> = const { Cell::new((0, Bool::NO)) };
    }

    pub struct Held(());

    pub fn acquire() -> Option<Held> {
        idle_timer(true);
        Some(Held(()))
    }

    impl Drop for Held {
        fn drop(&mut self) {
            idle_timer(false);
        }
    }

    fn idle_timer(hold: bool) {
        DispatchQueue::main().exec_async(move || {
            let Some(class) = AnyClass::get(c"UIApplication") else {
                return;
            };
            // SAFETY: UIApplication's documented API, on the main thread.
            unsafe {
                let app: Option<Retained<AnyObject>> = msg_send![class, sharedApplication];
                let Some(app) = app else { return };
                IDLE_TIMER.with(|state| {
                    let (count, previous) = state.get();
                    match (hold, count) {
                        (true, 0) => {
                            let previous: Bool = msg_send![&*app, isIdleTimerDisabled];
                            let () = msg_send![&*app, setIdleTimerDisabled: Bool::YES];
                            state.set((1, previous));
                        }
                        (true, count) => state.set((count + 1, previous)),
                        (false, 1) => {
                            let () = msg_send![&*app, setIdleTimerDisabled: previous];
                            state.set((0, Bool::NO));
                        }
                        (false, count) => state.set((count.saturating_sub(1), previous)),
                    }
                });
            }
        });
    }
}

#[cfg(target_os = "android")]
mod platform {
    //! A `PowerManager` screen lock (permission `WAKE_LOCK`): the window flag
    //! that is newer needs the activity, which NSH does not hand out.

    use nsh::jni::objects::{GlobalRef, JValue};

    use crate::services::android_jni::{context, with_env};

    /// `PowerManager.SCREEN_BRIGHT_WAKE_LOCK`.
    const SCREEN_BRIGHT: i32 = 0xa;

    pub struct Held(GlobalRef);

    pub fn acquire() -> Option<Held> {
        let taken = with_env(|env| {
            let service = env.new_string("power")?;
            let manager = env
                .call_method(
                    context(),
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&service)],
                )?
                .l()?;
            let tag = env.new_string("easyquran:repeat")?;
            let lock = env
                .call_method(
                    &manager,
                    "newWakeLock",
                    "(ILjava/lang/String;)Landroid/os/PowerManager$WakeLock;",
                    &[JValue::Int(SCREEN_BRIGHT), JValue::Object(&tag)],
                )?
                .l()?;
            let lock = env.new_global_ref(lock)?;
            env.call_method(&lock, "acquire", "()V", &[])?;
            Ok(Held(lock))
        });
        taken
            .inspect_err(|e| log::info!("audio: no wake lock: {e}"))
            .ok()
    }

    impl Drop for Held {
        fn drop(&mut self) {
            let released = with_env(|env| {
                env.call_method(&self.0, "release", "()V", &[])?;
                Ok(())
            });
            if let Err(error) = released {
                log::info!("audio: wake lock: {error}");
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    //! The engine thread's execution state: taken and released there.

    use std::marker::PhantomData;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(state: u32) -> u32;
    }

    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x1;
    const ES_DISPLAY_REQUIRED: u32 = 0x2;
    const ES_AWAYMODE_REQUIRED: u32 = 0x40;

    /// Not `Send`: the state is its thread's.
    pub struct Held(u32, PhantomData<*const ()>);

    pub fn acquire() -> Option<Held> {
        // SAFETY: a Win32 call without pointers; 0 is a failure.
        let before = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED) };
        (before != 0).then(|| Held(before, PhantomData))
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: as above.
            unsafe {
                SetThreadExecutionState(
                    ES_CONTINUOUS
                        | (self.0
                            & (ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED | ES_AWAYMODE_REQUIRED)),
                )
            };
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    //! `org.freedesktop.ScreenSaver` on the session bus, held by a thread:
    //! the lock lasts as long as its connection.

    use std::{
        sync::mpsc::{Receiver, Sender, channel},
        thread,
    };

    use zbus::blocking::Connection;

    const NAME: &str = "org.freedesktop.ScreenSaver";
    const PATH: &str = "/org/freedesktop/ScreenSaver";

    /// Dropping the sender ends the thread, which releases the lock.
    pub struct Held {
        _release: Sender<()>,
    }

    pub fn acquire() -> Option<Held> {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("eq-wake-lock".to_owned())
            .spawn(move || {
                if let Err(error) = hold(&rx) {
                    log::info!("audio: no wake lock: {error}");
                }
            })
            .ok()?;
        Some(Held { _release: tx })
    }

    fn hold(release: &Receiver<()>) -> zbus::Result<()> {
        let bus = Connection::session()?;
        let reply = bus.call_method(
            Some(NAME),
            PATH,
            Some(NAME),
            "Inhibit",
            &(crate::APP_NAME, crate::APP_NAME),
        )?;
        let cookie: u32 = reply.body().deserialize()?;
        // Until the guard goes.
        let _ = release.recv();
        bus.call_method(Some(NAME), PATH, Some(NAME), "UnInhibit", &cookie)?;
        Ok(())
    }
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "android",
    target_os = "windows",
    target_os = "linux"
)))]
mod unsupported {
    pub struct Held(());

    pub fn acquire() -> Option<Held> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn overlapping_guards_release_the_platform_once_after_the_last_drop() {
        struct Held<'a>(&'a Cell<u32>);
        impl Drop for Held<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let released = Cell::new(0);
        let slot = RefCell::new(Weak::new());
        assert!(share(&slot, || None).is_none());
        let first = share(&slot, || Some(Held(&released))).unwrap();
        let second = share(&slot, || panic!("already held")).unwrap();
        drop(first);
        assert_eq!(released.get(), 0);
        drop(second);
        assert_eq!(released.get(), 1);
    }
}
