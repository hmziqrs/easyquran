use std::sync::{Mutex, Once, PoisonError};

use super::apple;
use dispatch2::DispatchQueue;
use futures_channel::oneshot;
use nsh_platform_apple::notifications::{
    ForeignNotification, ForeignNotificationHandler, set_foreign_handler,
};

struct Presses {
    waiting: Option<oneshot::Sender<()>>,
    queued: usize,
}

static PRESSES: Mutex<Presses> = Mutex::new(Presses {
    waiting: None,
    queued: 0,
});

struct Handler;

impl ForeignNotificationHandler for Handler {
    fn pressed(&self, _notification: &ForeignNotification) {
        let mut presses = PRESSES.lock().unwrap_or_else(PoisonError::into_inner);
        let heard = presses
            .waiting
            .take()
            .is_some_and(|waiting| waiting.send(()).is_ok());
        if !heard {
            presses.queued += 1;
        }
    }
}

pub(super) fn install() {
    static INSTALLED: Once = Once::new();
    if apple::center().is_none() {
        return;
    }
    INSTALLED.call_once(|| {
        DispatchQueue::main().exec_async(|| set_foreign_handler(Handler));
    });
}

pub(super) async fn next_press() -> bool {
    let receiver = {
        let mut presses = PRESSES.lock().unwrap_or_else(PoisonError::into_inner);
        if presses.queued > 0 {
            presses.queued -= 1;
            return true;
        }
        let (sender, receiver) = oneshot::channel();
        presses.waiting = Some(sender);
        receiver
    };
    receiver.await.is_ok()
}
