use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use super::{
    ApiClient, ApiError, BanNotice, Secret, SessionProbe,
    types::{SignInOutcome, UserProfile},
};
use crate::kv::{KeyValue, SecretStore};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthPhase {
    Unknown,
    SignedOut { session_expired: bool },
    PendingTotp,
    Unverified(UserProfile),
    SignedIn(UserProfile),
    Banned(BanNotice),
}

impl AuthPhase {
    pub fn user(&self) -> Option<&UserProfile> {
        match self {
            AuthPhase::SignedIn(u) | AuthPhase::Unverified(u) => Some(u),
            _ => None,
        }
    }

    fn for_user(user: UserProfile) -> Self {
        if user.is_verified {
            return AuthPhase::SignedIn(user);
        }
        AuthPhase::Unverified(user)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    Login,
    Logout,
    OAuth,
    Passkey,
    SessionRotated,
    TwoFaVerify,
    TwoFaDisable,
    CurrentSessionTerminated,
}

impl TransitionKind {
    pub fn changes_account(self) -> bool {
        matches!(
            self,
            TransitionKind::Login
                | TransitionKind::OAuth
                | TransitionKind::Passkey
                | TransitionKind::Logout
                | TransitionKind::CurrentSessionTerminated
        )
    }

    pub fn is_sign_in(self) -> bool {
        matches!(
            self,
            TransitionKind::Login | TransitionKind::OAuth | TransitionKind::Passkey
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub kind: TransitionKind,
    pub user_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInStep {
    Done(UserProfile),
    TotpRequired,
}

pub const ACCOUNT_KEY_PREFIXES: &[&str] = &[
    "easyquran.preferences.",
    "easyquran.goals.",
    "easyquran.notes.",
    "easyquran.sessions.",
    "easyquran.bookmarks.user.",
    "easyquran.bookmarks.last-folder.",
    "easyquran.sync.clock.",
    "easyquran.device.registered.",
    "easyquran.device.id.",
    "easyquran.analytics.queue.",
];

pub fn purge_account_local_data(kv: &dyn KeyValue, secrets: &dyn SecretStore, user_id: i32) {
    crate::device::register::delete_device_key(secrets, user_id);
    let keys = kv.keys();
    for prefix in ACCOUNT_KEY_PREFIXES {
        let exact = format!("{prefix}{user_id}");
        let nested = format!("{exact}.");
        for key in keys
            .iter()
            .filter(|k| **k == exact || k.starts_with(&nested))
        {
            kv.remove(key);
        }
    }
}

pub const CACHED_USER_KEY: &str = "easyquran.auth.user";

type Hook = Rc<dyn Fn(Transition)>;
type Listener = Rc<dyn Fn(&AuthPhase)>;

pub struct AuthMachine {
    client: Rc<ApiClient>,
    kv: Rc<dyn KeyValue>,
    phase: RefCell<AuthPhase>,
    totp: RefCell<Option<Secret>>,
    epoch: Cell<u64>,
    hooks: RefCell<Vec<Hook>>,
    listeners: RefCell<Vec<Listener>>,
}

impl std::fmt::Debug for AuthMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthMachine")
            .field("phase", &*self.phase.borrow())
            .finish_non_exhaustive()
    }
}

impl AuthMachine {
    pub fn new(client: Rc<ApiClient>, kv: Rc<dyn KeyValue>) -> Rc<Self> {
        let machine = Rc::new(Self {
            client: client.clone(),
            kv,
            phase: RefCell::new(AuthPhase::Unknown),
            totp: RefCell::new(None),
            epoch: Cell::new(0),
            hooks: RefCell::new(Vec::new()),
            listeners: RefCell::new(Vec::new()),
        });
        let weak: Weak<Self> = Rc::downgrade(&machine);
        client.on_session_lost(move || {
            if let Some(m) = weak.upgrade() {
                m.terminate(true);
            }
        });
        machine
    }

    pub fn client(&self) -> &Rc<ApiClient> {
        &self.client
    }

    pub fn phase(&self) -> AuthPhase {
        self.phase.borrow().clone()
    }

    pub fn user(&self) -> Option<UserProfile> {
        self.phase.borrow().user().cloned()
    }

    pub fn subscribe(&self, listener: impl Fn(&AuthPhase) + 'static) {
        self.listeners.borrow_mut().push(Rc::new(listener));
    }

    pub fn on_transition(&self, hook: impl Fn(Transition) + 'static) {
        self.hooks.borrow_mut().push(Rc::new(hook));
    }

    fn set_phase(&self, phase: AuthPhase) {
        if *self.phase.borrow() == phase {
            return;
        }
        match phase.user() {
            Some(user) => self.cache_user(user),
            None => self.kv.remove(CACHED_USER_KEY),
        }
        *self.phase.borrow_mut() = phase.clone();
        let listeners: Vec<Listener> = self.listeners.borrow().clone();
        for listener in listeners {
            listener(&phase);
        }
    }

    fn cache_user(&self, user: &UserProfile) {
        let value = serde_json::json!({
            "id": user.id, "name": user.name, "email": user.email,
            "avatar_id": user.avatar_id, "is_verified": user.is_verified,
            "is_minor": user.is_minor, "role": user.role,
            "two_fa_enabled": user.two_fa_enabled, "oauth_provider": user.oauth_provider,
            "age_declared_at": user.age_declared.then_some("declared"),
        });
        let _ = self.kv.set(CACHED_USER_KEY, &value.to_string());
    }

    fn transition(&self, kind: TransitionKind, user_id: Option<i32>) {
        self.epoch.set(self.epoch.get().wrapping_add(1));
        let hooks: Vec<Hook> = self.hooks.borrow().clone();
        for hook in hooks {
            hook(Transition { kind, user_id });
        }
    }

    pub async fn hydrate(&self) -> AuthPhase {
        if !self.client.has_session() {
            self.kv.remove(CACHED_USER_KEY);
            self.set_phase(AuthPhase::SignedOut {
                session_expired: false,
            });
            return self.phase();
        }
        if let Some(user) = self
            .kv
            .get(CACHED_USER_KEY)
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .and_then(|v| UserProfile::decode(&v))
        {
            self.set_phase(AuthPhase::for_user(user));
        }
        let epoch = self.epoch.get();
        let pending = self.client.login_totp_pending().await;
        if epoch != self.epoch.get() {
            return self.phase();
        }
        if let Ok(Some(token)) = pending {
            *self.totp.borrow_mut() = Some(token);
            self.set_phase(AuthPhase::PendingTotp);
            return self.phase();
        }
        self.probe().await;
        self.phase()
    }

    pub async fn probe(&self) -> SessionProbe {
        if matches!(*self.phase.borrow(), AuthPhase::PendingTotp) {
            return SessionProbe::Unknown;
        }
        let epoch = self.epoch.get();
        let sent = self.client.session();
        let reply = self.client.get_user().await;
        if epoch != self.epoch.get() {
            return self.superseded_probe();
        }
        match reply {
            Ok(user) => {
                self.adopt(user.clone(), None);
                SessionProbe::Authenticated(user)
            }
            Err(ApiError::Http(e)) if e.ban_notice().is_some() => {
                self.banned(e.ban_notice().unwrap_or_default());
                SessionProbe::Anonymous
            }
            Err(ApiError::Http(e))
                if matches!(e.status, 401 | 403)
                    && self.client.session().is_some_and(|now| Some(now) != sent) =>
            {
                SessionProbe::Unknown
            }
            Err(ApiError::Http(e)) if matches!(e.status, 401 | 403) => {
                let signed_in = self.phase.borrow().user().is_some();
                let signed_out = matches!(*self.phase.borrow(), AuthPhase::SignedOut { .. });
                if signed_in {
                    self.terminate(true);
                }
                if !signed_in && !signed_out {
                    self.set_phase(AuthPhase::SignedOut {
                        session_expired: false,
                    });
                }
                SessionProbe::Anonymous
            }
            Err(_) => {
                if matches!(*self.phase.borrow(), AuthPhase::Unknown) && !self.client.has_session()
                {
                    self.set_phase(AuthPhase::SignedOut {
                        session_expired: false,
                    });
                }
                SessionProbe::Unknown
            }
        }
    }

    fn superseded_probe(&self) -> SessionProbe {
        match *self.phase.borrow() {
            AuthPhase::SignedOut { .. } => SessionProbe::Anonymous,
            _ => SessionProbe::Unknown,
        }
    }

    pub async fn refresh_user(&self) -> SessionProbe {
        self.probe().await
    }

    fn adopt(&self, user: UserProfile, kind: Option<TransitionKind>) {
        let previous = self.phase.borrow().user().map(|u| u.id);
        let edge = kind.or_else(|| {
            previous
                .filter(|id| *id != user.id)
                .map(|_| TransitionKind::Login)
        });
        *self.totp.borrow_mut() = None;
        if let Some(kind) = edge {
            self.transition(kind, Some(user.id));
        }
        self.set_phase(AuthPhase::for_user(user));
    }

    pub fn set_user(&self, user: UserProfile) {
        self.set_phase(AuthPhase::for_user(user));
    }

    fn banned(&self, notice: BanNotice) {
        let previous = self.phase.borrow().user().map(|u| u.id);
        if previous.is_some() {
            self.client.clear_session();
            self.transition(TransitionKind::CurrentSessionTerminated, previous);
        }
        *self.totp.borrow_mut() = None;
        self.set_phase(AuthPhase::Banned(notice));
    }

    fn terminate(&self, notice: bool) {
        let previous = self.phase.borrow().user().map(|u| u.id);
        let Some(user_id) = previous else {
            return;
        };
        self.client.clear_csrf();
        *self.totp.borrow_mut() = None;
        self.transition(TransitionKind::CurrentSessionTerminated, Some(user_id));
        self.set_phase(AuthPhase::SignedOut {
            session_expired: notice,
        });
    }

    pub async fn complete_sign_in(
        &self,
        result: Result<SignInOutcome, ApiError>,
        kind: TransitionKind,
    ) -> Result<SignInStep, ApiError> {
        match result {
            Ok(SignInOutcome::TotpRequired(token)) => {
                *self.totp.borrow_mut() = Some(token);
                self.set_phase(AuthPhase::PendingTotp);
                Ok(SignInStep::TotpRequired)
            }
            Ok(SignInOutcome::SignedIn(user)) => {
                self.adopt(user.clone(), Some(kind));
                Ok(SignInStep::Done(user))
            }
            Err(ApiError::Http(e)) if e.is_already_authenticated() => {
                match self.client.get_user().await {
                    Ok(user) => {
                        self.adopt(user.clone(), Some(TransitionKind::Login));
                        Ok(SignInStep::Done(user))
                    }
                    Err(_) => Err(ApiError::Http(e)),
                }
            }
            Err(ApiError::Http(e)) if e.ban_notice().is_some() => {
                self.banned(e.ban_notice().unwrap_or_default());
                Err(ApiError::Http(e))
            }
            Err(e) => Err(e),
        }
    }

    pub async fn log_in(&self, email: &str, password: &Secret) -> Result<SignInStep, ApiError> {
        let result = self.client.log_in(email.trim(), password).await;
        self.complete_sign_in(result, TransitionKind::Login).await
    }

    pub async fn submit_totp(&self, code: &Secret) -> Result<SignInStep, ApiError> {
        let token = self.totp.borrow().clone();
        let Some(token) = token else {
            self.set_phase(AuthPhase::SignedOut {
                session_expired: false,
            });
            return Err(ApiError::Decode("no pending sign-in".into()));
        };
        let result = self.client.login_totp(&token, code).await;
        self.complete_sign_in(result, TransitionKind::Login).await
    }

    pub fn cancel_totp(&self) {
        *self.totp.borrow_mut() = None;
        if matches!(*self.phase.borrow(), AuthPhase::PendingTotp) {
            self.set_phase(AuthPhase::SignedOut {
                session_expired: false,
            });
        }
    }

    pub async fn log_out(&self, push_token: Option<&str>) -> Result<(), ApiError> {
        let previous = self.phase.borrow().user().map(|u| u.id);
        if let (Some(user_id), Some(token)) = (previous, push_token)
            && self
                .client
                .device_token_delete(user_id, token)
                .await
                .is_ok()
        {
            crate::device::register::forget_registered_token(self.kv.as_ref(), user_id);
        }
        let departed = self.client.end_session();
        let _ = self.client.secrets().flushed().await;
        *self.totp.borrow_mut() = None;
        self.transition(TransitionKind::Logout, previous);
        self.set_phase(AuthPhase::SignedOut {
            session_expired: false,
        });
        self.client.revoke_departed(departed).await;
        Ok(())
    }

    pub fn account_deleted(&self, user_id: i32) {
        self.client.clear_session();
        purge_account_local_data(self.kv.as_ref(), self.client.secrets().as_ref(), user_id);
        self.transition(TransitionKind::Logout, Some(user_id));
        self.set_phase(AuthPhase::SignedOut {
            session_expired: false,
        });
    }
}
