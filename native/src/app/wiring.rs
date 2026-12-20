use std::rc::Rc;

use eq_core::{device::identity::device_id_for, kv::KeyValue};
use nsh_core::prelude::*;

use crate::stores::{auth::AuthStore, sync::SyncStore};

pub fn connect(auth: AuthStore, sync: SyncStore, kv: Rc<dyn KeyValue>) {
    effect(move || {
        if !auth.ready() {
            return;
        }
        if let Some(client) = untracked(|| auth.client()) {
            sync.set_transport(client);
        }
    });

    let applied: Stored<Option<i32>> = stored(None);
    effect(move || {
        let user = auth.user();
        let ready = auth.ready() && sync.ready();
        if !ready {
            return;
        }
        let current = user.as_ref().map(|u| u.id);
        if applied.get() == current {
            return;
        }
        applied.with(|a| *a = current);
        let Some(user) = user else {
            untracked(|| sync.sign_out());
            return;
        };
        let device_id = device_id_for(kv.as_ref(), user.id, user.is_minor);
        untracked(|| {
            sync.sign_in(i64::from(user.id), device_id, |result| {
                if let Err(e) = result {
                    log::warn!("sync sign-in failed: {e}");
                }
            });
        });
    });

    effect(move || {
        let Some(user_id) = auth.deleted_account() else {
            return;
        };
        untracked(|| {
            applied.with(|a| *a = None);
            sync.sign_out();
            sync.purge(i64::from(user_id));
        });
    });

    let probing: Stored<bool> = stored(false);
    effect(move || {
        if !sync.status().session_lost || probing.get() {
            return;
        }
        probing.with(|p| *p = true);
        spawn(async move {
            let _ = auth.refresh_user().await;
            sync.clear_session_lost();
            probing.with(|p| *p = false);
        });
    });
}
