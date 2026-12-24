use std::rc::Rc;

use eq_core::{
    api::{
        ApiClient, ApiConfig, ApiError, AuthMachine, AuthPhase, Secret, SessionProbe, SignInStep,
        auth_state::purge_account_local_data,
        types::{RegisterRequest, UserProfile},
    },
    device::identity::{Platform, client_label, device_id_for, key_store_label},
    kv::KeyValue,
};
use nsh_core::{JsonValue, prelude::*};
use serde_json::json;

use super::common::{BridgeKv, BridgeTransport, err, secrets};

fn user_json(u: &UserProfile) -> JsonValue {
    json!({
        "id": u.id,
        "name": u.name,
        "email": u.email,
        "avatarId": u.avatar_id,
        "isVerified": u.is_verified,
        "isMinor": u.is_minor,
        "ageDeclared": u.age_declared,
        "role": u.role,
        "twoFaEnabled": u.two_fa_enabled,
        "oauthProvider": u.oauth_provider,
    })
}

fn phase_json(phase: &AuthPhase) -> JsonValue {
    match phase {
        AuthPhase::Unknown => json!({ "phase": "unknown" }),
        AuthPhase::SignedOut { session_expired } => {
            json!({ "phase": "signedOut", "sessionExpired": session_expired })
        }
        AuthPhase::PendingTotp => json!({ "phase": "pendingTotp" }),
        AuthPhase::Unverified(u) => json!({ "phase": "unverified", "user": user_json(u) }),
        AuthPhase::SignedIn(u) => json!({ "phase": "signedIn", "user": user_json(u) }),
        AuthPhase::Banned(b) => json!({
            "phase": "banned",
            "reasonCode": b.reason_code,
            "appealPath": b.appeal_path,
        }),
    }
}

fn probe_json(probe: &SessionProbe) -> JsonValue {
    match probe {
        SessionProbe::Authenticated(u) => json!({ "probe": "authenticated", "user": user_json(u) }),
        SessionProbe::Anonymous => json!({ "probe": "anonymous" }),
        SessionProbe::Unknown => json!({ "probe": "unknown" }),
    }
}

fn step_json(step: &SignInStep) -> JsonValue {
    match step {
        SignInStep::Done(u) => json!({ "step": "done", "user": user_json(u) }),
        SignInStep::TotpRequired => json!({ "step": "totpRequired" }),
    }
}

fn api_err(e: ApiError) -> String {
    err(e)
}

#[class]
pub struct EqAuth {
    pub(crate) client: Rc<ApiClient>,
    pub(crate) machine: Rc<AuthMachine>,
    kv: Rc<dyn KeyValue>,
}

#[class]
impl EqAuth {
    pub fn new(api_base: Option<String>) -> Self {
        let config = api_base.map_or_else(ApiConfig::production, ApiConfig::new);
        let kv: Rc<dyn KeyValue> = Rc::new(BridgeKv);
        let client = Rc::new(ApiClient::new(config, Rc::new(BridgeTransport), secrets()));
        let machine = AuthMachine::new(client.clone(), kv.clone());
        Self {
            client,
            machine,
            kv,
        }
    }

    #[getter]
    pub fn api_base(&self) -> String {
        self.client.config().base().to_owned()
    }

    pub fn has_session(&self) -> bool {
        self.client.has_session()
    }

    pub fn phase(&self) -> JsonValue {
        phase_json(&self.machine.phase())
    }

    pub fn user(&self) -> JsonValue {
        self.machine
            .user()
            .as_ref()
            .map_or(JsonValue::Null, user_json)
    }

    pub fn subscribe(&self, #[args(phase)] listener: Callback<JsonValue>) {
        self.machine
            .subscribe(move |phase| listener.post(phase_json(phase)));
    }

    pub fn on_session_lost(&self, listener: Callback<()>) {
        self.client.on_session_lost(move || listener.post(()));
    }

    pub fn session_saved(&self) -> bool {
        self.client.session_saved()
    }

    pub fn on_session_unsaved(&self, listener: Callback<()>) {
        self.client.on_session_unsaved(move || listener.post(()));
    }

    pub fn device_id(&self, user_id: i32, is_minor: bool) -> String {
        device_id_for(self.kv.as_ref(), user_id, is_minor)
    }

    pub fn device_info(&self) -> JsonValue {
        let platform = Platform::current();
        let kind = secrets().kind();
        json!({
            "platform": platform.map(Platform::as_str),
            "client": platform.map(client_label),
            "keyStore": platform.and_then(|p| key_store_label(p, kind)).map(|k| k.as_str()),
        })
    }

    pub async fn cancel_totp(this: Instance<Self>) {
        this.with(|s| s.machine.clone()).cancel_totp();
    }

    pub async fn hydrate(this: Instance<Self>) -> JsonValue {
        let machine = this.with(|s| s.machine.clone());
        phase_json(&machine.hydrate().await)
    }

    pub async fn probe(this: Instance<Self>) -> JsonValue {
        let machine = this.with(|s| s.machine.clone());
        probe_json(&machine.probe().await)
    }

    pub async fn refresh_user(this: Instance<Self>) -> JsonValue {
        let machine = this.with(|s| s.machine.clone());
        probe_json(&machine.refresh_user().await)
    }

    pub async fn log_in(
        this: Instance<Self>,
        email: String,
        password: String,
    ) -> Result<JsonValue, String> {
        let machine = this.with(|s| s.machine.clone());
        let step = machine
            .log_in(&email, &Secret::new(password))
            .await
            .map_err(api_err)?;
        Ok(step_json(&step))
    }

    pub async fn submit_totp(this: Instance<Self>, code: String) -> Result<JsonValue, String> {
        let machine = this.with(|s| s.machine.clone());
        let step = machine
            .submit_totp(&Secret::new(code))
            .await
            .map_err(api_err)?;
        Ok(step_json(&step))
    }

    pub async fn log_out(this: Instance<Self>, push_token: Option<String>) -> Result<(), String> {
        let machine = this.with(|s| s.machine.clone());
        machine
            .log_out(push_token.as_deref())
            .await
            .map_err(api_err)
    }

    pub async fn register(
        this: Instance<Self>,
        name: String,
        email: String,
        password: String,
        date_of_birth: String,
        turnstile_token: Option<String>,
    ) -> Result<(), String> {
        let client = this.with(|s| s.client.clone());
        let request = RegisterRequest {
            name,
            email,
            password: Secret::new(password),
            date_of_birth,
            turnstile_token: turnstile_token.map(Secret::new),
        };
        client.register(&request).await.map_err(api_err)
    }

    pub async fn verify_email(this: Instance<Self>, code: String) -> Result<(), String> {
        let client = this.with(|s| s.client.clone());
        client
            .verify_email(&Secret::new(code))
            .await
            .map_err(api_err)
    }

    pub async fn resend_verification(this: Instance<Self>) -> Result<(), String> {
        let client = this.with(|s| s.client.clone());
        client.resend_verification().await.map_err(api_err)
    }

    pub async fn forgot_password(this: Instance<Self>, email: String) -> Result<(), String> {
        let client = this.with(|s| s.client.clone());
        client
            .forgot_password_request(&email)
            .await
            .map_err(api_err)
    }

    pub async fn delete_account(
        this: Instance<Self>,
        confirm_email: String,
    ) -> Result<JsonValue, String> {
        let (client, machine, kv) =
            this.with(|s| (s.client.clone(), s.machine.clone(), s.kv.clone()));
        let user_id = machine.user().map(|u| u.id).ok_or("signed out")?;
        let deletion = client
            .delete_account(&confirm_email)
            .await
            .map_err(api_err)?;
        purge_account_local_data(kv.as_ref(), client.secrets().as_ref(), user_id);
        machine.account_deleted(user_id);
        Ok(json!({
            "userId": user_id,
            "receiptId": deletion.receipt_id,
            "userRowErased": deletion.user_row_erased,
        }))
    }

    pub async fn sessions(this: Instance<Self>) -> Result<JsonValue, String> {
        let client = this.with(|s| s.client.clone());
        let list = client.sessions_list().await.map_err(api_err)?;
        Ok(JsonValue::Array(
            list.iter()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "isCurrent": s.is_current,
                        "device": s.device,
                        "lastSeen": s.last_seen,
                        "createdAt": s.created_at,
                        "deviceId": s.device_id,
                    })
                })
                .collect(),
        ))
    }

    pub async fn devices(this: Instance<Self>) -> Result<JsonValue, String> {
        let client = this.with(|s| s.client.clone());
        let list = client.devices().await.map_err(api_err)?;
        Ok(JsonValue::Array(
            list.iter()
                .map(|d| {
                    json!({
                        "id": d.id,
                        "displayName": d.display_name,
                        "platform": d.platform,
                        "client": d.client,
                        "formFactor": d.form_factor,
                        "appVersion": d.app_version,
                        "lastSeenAt": d.last_seen_at,
                        "isCurrent": d.is_current,
                    })
                })
                .collect(),
        ))
    }

    pub async fn request(
        this: Instance<Self>,
        method: String,
        path: String,
        body: Option<JsonValue>,
    ) -> Result<JsonValue, String> {
        let client = this.with(|s| s.client.clone());
        let reply = match method.to_ascii_uppercase().as_str() {
            "GET" => client.get(&path).await,
            "DELETE" => client.delete(&path).await,
            "POST" => match body {
                Some(body) => client.post(&path, body).await,
                None => client.post_empty(&path).await,
            },
            other => return Err(format!("unsupported method {other}")),
        }
        .map_err(api_err)?;
        Ok(json!({ "status": reply.status, "rotated": reply.rotated, "body": reply.body }))
    }
}
