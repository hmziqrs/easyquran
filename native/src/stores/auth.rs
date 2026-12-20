use std::rc::Rc;

use eq_core::{
    api::{
        ApiClient, ApiConfig, ApiError, AuthMachine, AuthPhase, Secret, SessionProbe, SignInStep,
        TransitionKind,
        auth_state::Transition,
        types::{SignInOutcome, UserProfile},
    },
    clock::SystemClock,
    device::{DeviceEnv, RegisterOutcome, ensure_device_registered},
    kv::{KeyValue, SecretStore},
    net::Transport,
};
use nsh_core::prelude::*;

use crate::services::{
    auth as service,
    storage::{NshKv, SharedSecrets},
    transport::NshTransport,
};

pub struct AuthDeps {
    pub config: ApiConfig,
    pub transport: Rc<dyn Transport>,
    pub kv: Rc<dyn KeyValue>,
    pub secrets: Option<Rc<dyn SecretStore>>,
    pub device: DeviceEnv,
}

impl AuthDeps {
    pub fn platform() -> Self {
        Self {
            config: service::api_config(),
            transport: Rc::new(NshTransport),
            kv: Rc::new(NshKv),
            secrets: None,
            device: service::device_env(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct AuthStore {
    phase: Signal<AuthPhase>,
    ready: Signal<bool>,
    deleted: Signal<Option<i32>>,
    machine: Stored<Option<Rc<AuthMachine>>>,
    registering: Stored<Registration>,
    owner: Owner,
    kv: Stored<Rc<dyn KeyValue>>,
    device: Stored<DeviceEnv>,
}

#[derive(Default)]
struct Registration {
    running: bool,
    waiters: Vec<futures_channel::oneshot::Sender<()>>,
}

struct RegistrationGuard(Stored<Registration>);

impl Drop for RegistrationGuard {
    fn drop(&mut self) {
        let _ = self.0.try_with(|state| {
            state.running = false;
            for waiter in state.waiters.drain(..) {
                let _ = waiter.send(());
            }
        });
    }
}

impl AuthStore {
    pub fn new() -> Self {
        Self::with(AuthDeps::platform())
    }

    pub fn with(deps: AuthDeps) -> Self {
        let AuthDeps {
            config,
            transport,
            kv,
            secrets,
            device,
        } = deps;
        let store = Self {
            phase: signal(AuthPhase::Unknown),
            ready: signal(false),
            deleted: signal(None),
            machine: stored(None),
            registering: stored(Registration::default()),
            owner: Owner::current(),
            kv: stored(kv),
            device: stored(device),
        };
        spawn(async move { store.start(config, transport, secrets).await });
        store
    }

    async fn start(
        self,
        config: ApiConfig,
        transport: Rc<dyn Transport>,
        secrets: Option<Rc<dyn SecretStore>>,
    ) {
        let secrets: Rc<dyn SecretStore> = match secrets {
            Some(secrets) => secrets,
            None => Rc::new(SharedSecrets(open_secrets().await)),
        };
        let client = Rc::new(ApiClient::new(config, transport, secrets));
        let machine = AuthMachine::new(client, self.kv.get());
        let phase = self.phase;
        machine.subscribe(move |p| {
            let _ = phase.try_set(p.clone());
        });
        machine.on_transition(move |t: Transition| {
            if t.kind.is_sign_in() {
                self.register_device();
            }
        });
        self.machine.with(|m| *m = Some(machine.clone()));
        machine.hydrate().await;
        let _ = self.ready.try_set(true);
        if machine.user().is_some() {
            self.register_device();
        }
    }

    pub fn phase(&self) -> AuthPhase {
        self.phase.get()
    }

    pub fn user(&self) -> Option<UserProfile> {
        self.phase.with(|p| p.user().cloned())
    }

    pub fn ready(&self) -> bool {
        self.ready.get()
    }

    pub fn machine(&self) -> Option<Rc<AuthMachine>> {
        self.machine.get()
    }

    pub fn client(&self) -> Option<Rc<ApiClient>> {
        self.machine().map(|m| m.client().clone())
    }

    fn require(&self) -> Result<Rc<AuthMachine>, ApiError> {
        self.machine()
            .ok_or_else(|| ApiError::Decode("auth is still starting".into()))
    }

    pub async fn sign_in(self, email: String, password: Secret) -> Result<SignInStep, ApiError> {
        self.require()?.log_in(&email, &password).await
    }

    pub async fn submit_totp(self, code: Secret) -> Result<SignInStep, ApiError> {
        self.require()?.submit_totp(&code).await
    }

    pub async fn complete_sign_in(
        self,
        result: Result<SignInOutcome, ApiError>,
        kind: TransitionKind,
    ) -> Result<SignInStep, ApiError> {
        self.require()?.complete_sign_in(result, kind).await
    }

    pub fn cancel_totp(self) {
        if let Some(m) = self.machine() {
            m.cancel_totp();
        }
    }

    pub async fn sign_out(self, push_token: Option<String>) -> Result<(), ApiError> {
        let machine = self.require()?;
        let account = machine.user().map(|user| user.id);
        let push_sign_out = crate::stores::push::begin_sign_out();
        self.wait_registration().await;
        let push_token = push_token
            .or_else(|| account.and_then(|id| crate::stores::push::token_to_remove(self, id)));
        let result = machine.log_out(push_token.as_deref()).await;
        push_sign_out.finish(result.is_ok(), push_token.is_some());
        result
    }

    pub async fn refresh_user(self) -> SessionProbe {
        match self.machine() {
            Some(m) => m.refresh_user().await,
            None => SessionProbe::Unknown,
        }
    }

    pub fn set_user(self, user: UserProfile) {
        if let Some(m) = self.machine() {
            m.set_user(user);
        }
    }

    pub fn account_deleted(self, user_id: i32) {
        if let Some(m) = self.machine() {
            m.account_deleted(user_id);
        }
        self.deleted.set(Some(user_id));
    }

    pub fn deleted_account(&self) -> Option<i32> {
        self.deleted.get()
    }

    pub fn kv(&self) -> Rc<dyn KeyValue> {
        self.kv.get()
    }

    async fn wait_registration(self) {
        loop {
            let waiting = self.registering.with(|state| {
                if !state.running {
                    return None;
                }
                let (done, waiting) = futures_channel::oneshot::channel();
                state.waiters.push(done);
                Some(waiting)
            });
            let Some(waiting) = waiting else {
                return;
            };
            let _ = waiting.await;
        }
    }

    fn register_device(self) {
        self.owner.run(|| {
            spawn(async move {
                self.wait_registration().await;
                if let Some(user) = self.machine().and_then(|machine| machine.user()) {
                    self.register_now(&user, None).await;
                }
            })
        });
    }

    pub(super) async fn register_push_token(
        self,
        account: i32,
        token: &str,
        allowed: impl FnOnce() -> bool,
    ) -> bool {
        self.wait_registration().await;
        let Some(user) = self.machine().and_then(|machine| machine.user()) else {
            return false;
        };
        if user.id != account || user.is_minor || !allowed() {
            return false;
        }
        self.register_now(&user, Some(token)).await
    }

    async fn register_now(self, user: &UserProfile, token: Option<&str>) -> bool {
        let Some(machine) = self.machine() else {
            return false;
        };
        self.registering.with(|state| state.running = true);
        let _guard = RegistrationGuard(self.registering);
        let outcome = ensure_device_registered(
            machine.client(),
            self.kv.get().as_ref(),
            &SystemClock,
            &self.device.get(),
            user,
            token,
        )
        .await;
        match outcome {
            Ok(RegisterOutcome::Registered { keyed, .. }) => {
                log::debug!("device registered (keyed: {keyed})");
                true
            }
            Ok(RegisterOutcome::NotDue) => true,
            Ok(RegisterOutcome::Minor) => false,
            Err(error) => {
                log::warn!("device registration failed: status {}", error.status());
                false
            }
        }
    }
}

impl Default for AuthStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn open_secrets() -> std::sync::Arc<crate::services::storage::PlatformSecrets> {
    let dir = nsh_core::element::data_dir();
    match blocking(move || service::open_secrets(dir)).await {
        Ok(secrets) => secrets,
        Err(_) => std::sync::Arc::new(crate::services::storage::PlatformSecrets::memory()),
    }
}

#[cfg(target_arch = "wasm32")]
async fn open_secrets() -> std::sync::Arc<crate::services::storage::PlatformSecrets> {
    std::sync::Arc::new(crate::services::storage::PlatformSecrets::memory())
}
