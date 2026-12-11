use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use eq_core::device::register::{forget_registered_token, registered_token};
use nsh_core::{
    notifications::NotificationPermission,
    platform::Lifecycle,
    prelude::{
        cleanup, effect, global, lifecycle, request_notification_permission, spawn, untracked,
    },
};

use crate::{
    features::reminders::push_token_changed,
    services::push::{self, Event},
    shell::{nav, routes::Route},
    stores::auth::AuthStore,
};

#[derive(Default)]
struct Gate {
    account: Option<i32>,
    generation: u64,
}

impl Gate {
    fn set(&mut self, account: Option<i32>) -> bool {
        if self.account == account {
            return false;
        }
        self.account = account;
        self.generation += 1;
        true
    }

    fn allows(&self, generation: u64, account: i32) -> bool {
        self.account == Some(account) && self.generation == generation
    }
}

#[derive(Default)]
struct State {
    gate: Gate,
    registered: Option<String>,
    attempted: Option<(i32, String)>,
    permit: Option<push::Permit>,
    again: bool,
    delete_when_idle: Option<bool>,
    signing_out: bool,
    pending_press: bool,
}

impl State {
    fn set_account(&mut self, account: Option<i32>) -> bool {
        let changed = self.gate.set(account);
        if changed && let Some(permit) = &self.permit {
            permit.store(false, Ordering::Release);
        }
        changed
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with_borrow_mut(f)
}

#[derive(Clone, Default)]
struct PushUiState {
    subscribed: bool,
    busy: bool,
    error: bool,
}

fn push_ui() -> nsh_core::prelude::Signal<PushUiState> {
    global::<PushUiState>()
}

fn opt_out_key(account: i32) -> String {
    format!("push_disabled:{account}")
}

fn is_opted_out(kv: &dyn eq_core::kv::KeyValue, account: i32) -> bool {
    kv.get(&opt_out_key(account)).as_deref() == Some("1")
}

fn set_opted_out(kv: &dyn eq_core::kv::KeyValue, account: i32, opted_out: bool) {
    let key = opt_out_key(account);
    if opted_out {
        let _ = kv.set(&key, "1");
    } else {
        let _ = kv.remove(&key);
    }
}

pub fn subscribed() -> bool {
    push_ui().with(|u| u.subscribed)
}

pub fn busy() -> bool {
    push_ui().with(|u| u.busy)
}

pub fn has_error() -> bool {
    push_ui().with(|u| u.error)
}

pub fn current_token() -> Option<String> {
    state(|s| s.registered.clone())
}

pub fn permissions_changed() {
    if push::configured() {
        push::emit(Event::Refresh);
    }
}

pub(super) struct SignOut {
    finished: bool,
}

impl SignOut {
    pub(super) fn finish(mut self, success: bool, known_token: bool) {
        self.finished = true;
        end_sign_out(success, known_token);
    }
}

impl Drop for SignOut {
    fn drop(&mut self) {
        if !self.finished {
            end_sign_out(false, false);
        }
    }
}

pub(super) fn begin_sign_out() -> SignOut {
    state(|s| {
        s.signing_out = true;
        s.set_account(None);
    });
    publish(None);
    SignOut { finished: false }
}

fn end_sign_out(success: bool, known_token: bool) {
    state(|s| {
        s.signing_out = false;
        if success {
            s.attempted = None;
        }
    });
    if success {
        delete_provider_token(known_token);
    }
    permissions_changed();
}

pub(super) fn token_to_remove(auth: AuthStore, account: i32) -> Option<String> {
    registered_token(auth.kv().as_ref(), account)
        .filter(|token| push::is_fcm_token(token))
        .or_else(|| {
            state(|s| {
                s.attempted
                    .as_ref()
                    .filter(|(owner, _)| *owner == account)
                    .map(|(_, token)| token.clone())
            })
        })
}

pub fn listen(auth: AuthStore) {
    push::configure();
    let mut events = push::events();
    spawn(async move {
        while let Ok(event) = events.recv().await {
            match event {
                Event::Refresh => refresh(auth),
                Event::Message => show_hint(auth),
                Event::PushPress => {
                    state(|s| s.pending_press = true);
                    open_push_press(auth);
                }
                Event::Press => nav::open(Route::Account),
            }
        }
    });
    cleanup(|| {
        state(|s| {
            if let Some(permit) = s.permit.take() {
                permit.store(false, Ordering::Release);
            }
            *s = State::default();
        });
        push_ui().set(PushUiState::default());
    });
    if push::configured() {
        effect(move || {
            auth.ready();
            let active = lifecycle() == Lifecycle::Active;
            let account = auth
                .user()
                .filter(|user| !user.is_minor)
                .map(|user| user.id);
            untracked(move || {
                update_account(account);
                open_push_press(auth);
                if active {
                    refresh(auth);
                }
            });
        });
    }
}

fn open_push_press(auth: AuthStore) {
    if !push::configured() || !auth.ready() || !state(|s| std::mem::take(&mut s.pending_press)) {
        return;
    }
    let Some(user) = auth.user().filter(|user| !user.is_minor) else {
        return;
    };
    let generation = state(|s| s.gate.generation);
    if registered_token(auth.kv().as_ref(), user.id).is_none() {
        return;
    }
    spawn(async move {
        if push::permission().await == NotificationPermission::Granted
            && allowed(auth, generation, user.id)
        {
            nav::open(Route::Account);
        }
    });
}

fn update_account(account: Option<i32>) {
    let (changed, had_account) = state(|s| {
        let had_account = s.gate.account.is_some();
        let account = account.filter(|_| !s.signing_out);
        (s.set_account(account), had_account)
    });
    if changed {
        let known_token = current_token().is_some();
        publish(None);
        if had_account {
            delete_provider_token(known_token);
        }
    }
}

fn publish(token: Option<String>) {
    let is_some = token.is_some();
    let changed = state(|s| {
        let changed = s.registered.is_some() != is_some;
        s.registered = token;
        changed
    });
    push_ui().update(|u| {
        u.subscribed = is_some;
        if is_some {
            u.error = false;
        }
    });
    if changed {
        push_token_changed();
    }
}

fn delete_provider_token(known_token: bool) {
    let deferred = state(|s| {
        if s.permit.is_none() {
            return false;
        }
        s.delete_when_idle = Some(known_token || s.delete_when_idle.unwrap_or(false));
        true
    });
    if !deferred {
        push::delete_token(known_token);
    }
}

fn allowed(auth: AuthStore, generation: u64, account: i32) -> bool {
    state(|s| s.gate.allows(generation, account))
        && auth
            .user()
            .is_some_and(|user| user.id == account && !user.is_minor)
}

fn show_hint(auth: AuthStore) {
    let Some((generation, account)) = state(|s| {
        s.registered
            .as_ref()
            .and(s.gate.account)
            .map(|id| (s.gate.generation, id))
    }) else {
        return;
    };
    spawn(async move {
        if push::permission().await == NotificationPermission::Granted
            && allowed(auth, generation, account)
            && current_token().is_some()
            && lifecycle() == Lifecycle::Active
        {
            push::show_hint().await;
        }
    });
}

fn refresh(auth: AuthStore) {
    let Some(user) = auth.user() else {
        return;
    };
    if !push::configured() {
        return;
    }
    update_account((!user.is_minor).then_some(user.id));
    let run = state(|s| {
        if s.signing_out {
            return None;
        }
        if s.permit.is_some() {
            s.again = true;
            return None;
        }
        let permit = Arc::new(AtomicBool::new(true));
        s.permit = Some(permit.clone());
        Some((s.gate.generation, permit))
    });
    let Some((generation, permit)) = run else {
        return;
    };
    spawn(async move {
        refresh_token(auth, generation, user.id, user.is_minor, permit).await;
        let (delete, again) = state(|s| {
            s.permit = None;
            (
                std::mem::take(&mut s.delete_when_idle),
                std::mem::take(&mut s.again),
            )
        });
        if let Some(known_token) = delete {
            push::delete_token(known_token);
        }
        if again {
            refresh(auth);
        }
    });
}

async fn remove_token(auth: AuthStore, account: i32, token: &str) -> bool {
    let Some(client) = auth.client() else {
        return false;
    };
    if client.device_token_delete(account, token).await.is_err() {
        return false;
    }
    let kv = auth.kv();
    if registered_token(kv.as_ref(), account).as_deref() == Some(token) {
        forget_registered_token(kv.as_ref(), account);
    }
    state(|s| {
        s.attempted
            .take_if(|(owner, attempted)| *owner == account && attempted == token);
    });
    true
}

async fn withdraw(auth: AuthStore, account: i32) {
    publish(None);
    if let Some(token) = token_to_remove(auth, account) {
        let _ = remove_token(auth, account, &token).await;
        delete_provider_token(true);
    }
}

pub async fn enable(auth: AuthStore) {
    if !push::configured() {
        return;
    }
    let Some(user) = auth.user().filter(|user| !user.is_minor) else {
        return;
    };
    push_ui().update(|u| {
        u.busy = true;
        u.error = false;
    });
    set_opted_out(auth.kv().as_ref(), user.id, false);
    let mut permission = push::permission().await;
    if permission == NotificationPermission::Default {
        permission = request_notification_permission().await;
    }
    if permission != NotificationPermission::Granted {
        push_ui().update(|u| u.busy = false);
        return;
    }
    update_account(Some(user.id));
    let permit = Arc::new(AtomicBool::new(true));
    let generation = state(|s| {
        if let Some(prev) = s.permit.replace(permit.clone()) {
            prev.store(false, Ordering::Release);
        }
        s.gate.generation
    });
    refresh_token(auth, generation, user.id, user.is_minor, permit).await;
    let delete = state(|s| {
        s.permit = None;
        std::mem::take(&mut s.delete_when_idle)
    });
    if let Some(known_token) = delete {
        push::delete_token(known_token);
    }
    let failed = current_token().is_none();
    push_ui().update(|u| {
        u.busy = false;
        u.error = failed;
    });
}

pub async fn disable(auth: AuthStore) {
    let Some(user) = auth.user() else {
        return;
    };
    push_ui().update(|u| {
        u.busy = true;
        u.error = false;
    });
    set_opted_out(auth.kv().as_ref(), user.id, true);
    withdraw(auth, user.id).await;
    push_ui().update(|u| u.busy = false);
}

async fn refresh_token(
    auth: AuthStore,
    generation: u64,
    account: i32,
    minor: bool,
    permit: push::Permit,
) {
    let permission = push::permission().await;
    if !state(|s| !s.signing_out && s.gate.generation == generation)
        || !auth.user().is_some_and(|user| user.id == account)
    {
        return;
    }
    if minor
        || permission != NotificationPermission::Granted
        || is_opted_out(auth.kv().as_ref(), account)
    {
        withdraw(auth, account).await;
        return;
    }
    if !allowed(auth, generation, account) {
        return;
    }
    let Some(token) = push::request_token(permit).await else {
        return;
    };
    let permission = push::permission().await;
    if !allowed(auth, generation, account) {
        return;
    }
    if permission != NotificationPermission::Granted {
        withdraw(auth, account).await;
        delete_provider_token(true);
        return;
    }
    if let Some(old) = token_to_remove(auth, account).filter(|old| old != &token) {
        publish(None);
        if !remove_token(auth, account, &old).await || !allowed(auth, generation, account) {
            return;
        }
    }
    let registered = auth
        .register_push_token(account, &token, || {
            if !allowed(auth, generation, account) {
                return false;
            }
            state(|s| s.attempted = Some((account, token.clone())));
            true
        })
        .await;
    if registered {
        let permission = push::permission().await;
        if allowed(auth, generation, account) {
            if permission == NotificationPermission::Granted {
                publish(Some(token));
            } else {
                withdraw(auth, account).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_callback_from_before_logout_cannot_register_even_for_the_same_account() {
        let mut state = State::default();
        state.set_account(Some(7));
        let request = Arc::new(AtomicBool::new(true));
        state.permit = Some(request.clone());
        let generation = state.gate.generation;
        assert!(state.gate.allows(generation, 7));

        state.set_account(None);
        assert!(!request.load(Ordering::Acquire));
        state.set_account(Some(7));
        assert!(!state.gate.allows(generation, 7));
        assert!(state.gate.allows(state.gate.generation, 7));
        assert!(!state.gate.allows(state.gate.generation, 9));
    }
}
