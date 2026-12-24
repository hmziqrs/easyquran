use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    future::Future,
    rc::Rc,
    task::{Context, Poll, Waker},
};

use serde_json::{Value, json};

use super::{
    ApiClient, ApiConfig, ApiError, AuthMachine, AuthPhase, Secret, SessionProbe, SignInStep,
    TransitionKind,
    session::{CSRF_HEADER, SESSION_HEADER, SESSION_KEY},
};
use crate::{
    clock::ManualClock,
    device::{DeviceEnv, FormFactor, Platform, RegisterOutcome, ensure_device_registered},
    kv::{Flushed, KeyStoreKind, KeyValue, KvError, MemoryKv, SecretStore},
    net::{NetError, NetFuture, Request, Response, Transport},
    sync::transport::SyncPost,
};

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(out) => out,
        Poll::Pending => panic!("fake transport never pends"),
    }
}

#[derive(Default)]
struct MemorySecrets {
    map: RefCell<BTreeMap<String, String>>,
    kind: Option<KeyStoreKind>,
    writes: Cell<u32>,
    failing_flushes: Cell<u32>,
}

impl SecretStore for MemorySecrets {
    fn get(&self, key: &str) -> Option<String> {
        self.map.borrow().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        self.writes.set(self.writes.get() + 1);
        self.map
            .borrow_mut()
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }
    fn flushed(&self) -> Flushed<'_> {
        let left = self.failing_flushes.get();
        self.failing_flushes.set(left.saturating_sub(1));
        let out = match left {
            0 => Ok(()),
            _ => Err(KvError::Write("locked".into())),
        };
        Box::pin(std::future::ready(out))
    }
    fn remove(&self, key: &str) {
        self.map.borrow_mut().remove(key);
    }
    fn kind(&self) -> KeyStoreKind {
        self.kind.unwrap_or(KeyStoreKind::File)
    }
}

#[derive(Default)]
struct Script {
    replies: RefCell<VecDeque<(String, Response)>>,
    sent: RefCell<Vec<Request>>,
    meanwhile: RefCell<Option<Box<dyn FnOnce()>>>,
}

impl Script {
    fn reply(&self, path: &str, status: u16, headers: &[(&str, &str)], body: Value) {
        let body = if body.is_null() {
            Vec::new()
        } else {
            serde_json::to_vec(&body).unwrap()
        };
        self.replies.borrow_mut().push_back((
            path.to_owned(),
            Response {
                status,
                headers: headers
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
                body,
            },
        ));
    }

    fn sent(&self) -> Vec<Request> {
        self.sent.borrow().clone()
    }
}

impl Transport for Script {
    fn send(&self, request: Request) -> NetFuture<'_, Response> {
        let (path, response) = self
            .replies
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| panic!("unscripted request {}", request.url));
        assert!(
            request.url.ends_with(&path),
            "expected {path}, got {}",
            request.url
        );
        self.sent.borrow_mut().push(request);
        let meanwhile = self.meanwhile.borrow_mut().take();
        if let Some(run) = meanwhile {
            run();
        }
        Box::pin(async move {
            if response.status == 0 {
                return Err(NetError::Offline("no network".into()));
            }
            Ok(response)
        })
    }
}

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn setup(kind: KeyStoreKind) -> (Rc<Script>, Rc<MemorySecrets>, Rc<ApiClient>) {
    let script = Rc::new(Script::default());
    let secrets = Rc::new(MemorySecrets {
        kind: Some(kind),
        ..MemorySecrets::default()
    });
    let client = Rc::new(ApiClient::new(
        ApiConfig::local(),
        script.clone(),
        secrets.clone(),
    ));
    (script, secrets, client)
}

fn user(id: i32) -> Value {
    json!({ "id": id, "email": format!("u{id}@example.com"), "is_verified": true })
}

#[test]
fn full_native_flow_keeps_rotates_and_clears_the_session() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    let kv: Rc<dyn KeyValue> = Rc::new(MemoryKv::new());
    let machine = AuthMachine::new(client.clone(), kv.clone());
    let kinds: Rc<RefCell<Vec<TransitionKind>>> = Rc::default();
    let seen = kinds.clone();
    machine.on_transition(move |t| seen.borrow_mut().push(t.kind));

    script.reply(
        "/csrf/v1/generate",
        200,
        &[(SESSION_HEADER, "anon0")],
        json!({"token": "csrf0"}),
    );
    script.reply(
        "/auth/v1/log_in",
        200,
        &[(SESSION_HEADER, "sess1"), ("x-eq-session-rotated", "1")],
        user(7),
    );
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "csrf1"}));
    let step = block_on(machine.log_in("u7@example.com", &Secret::new("pw-123456789")));
    assert!(matches!(step, Ok(SignInStep::Done(ref u)) if u.id == 7));
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("sess1"));

    script.reply("/device/v1/list", 200, &[], json!({"devices": []}));
    block_on(client.devices()).unwrap();
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("sess1"));

    let sent = script.sent();
    assert_eq!(
        header(&sent[0], SESSION_HEADER),
        Some(""),
        "empty when none"
    );
    assert_eq!(header(&sent[1], SESSION_HEADER), Some("anon0"));
    assert_eq!(header(&sent[1], CSRF_HEADER), Some("csrf0"));
    assert_eq!(
        header(&sent[2], SESSION_HEADER),
        Some("sess1"),
        "refetch on rotated"
    );
    assert_eq!(header(&sent[3], CSRF_HEADER), Some("csrf1"));
    for req in &sent {
        for banned in [
            "cookie",
            "origin",
            "sec-fetch-site",
            "sec-fetch-mode",
            "sec-fetch-dest",
        ] {
            assert!(
                header(req, banned).is_none(),
                "{banned} sent to {}",
                req.url
            );
        }
        assert!(
            header(req, SESSION_HEADER).is_some(),
            "header on every call"
        );
    }

    script.reply(
        "/device/v1/list",
        401,
        &[],
        json!({"error": {"code": "AUTH_UNAUTHENTICATED"}}),
    );
    let err = block_on(client.devices()).unwrap_err();
    assert!(err.is_session_lost());
    assert_eq!(secrets.get(SESSION_KEY), None);
    assert!(!client.has_csrf());
    assert_eq!(
        machine.phase(),
        AuthPhase::SignedOut {
            session_expired: true
        }
    );
    assert_eq!(
        *kinds.borrow(),
        [
            TransitionKind::Login,
            TransitionKind::CurrentSessionTerminated
        ]
    );
}

#[test]
fn log_out_clears_the_stored_value() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    let machine = AuthMachine::new(client.clone(), Rc::new(MemoryKv::new()));
    secrets.set(SESSION_KEY, "sess1").unwrap();
    script.reply(
        "/auth/v1/login/totp/pending",
        200,
        &[],
        json!({"status": "none"}),
    );
    script.reply("/user/v1/get", 200, &[], user(3));
    block_on(machine.hydrate());
    assert!(matches!(machine.phase(), AuthPhase::SignedIn(_)));

    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
    script.reply(
        "/auth/v1/log_out",
        200,
        &[(SESSION_HEADER, "")],
        json!({"message": "Logged out"}),
    );
    block_on(machine.log_out(None)).unwrap();
    assert_eq!(secrets.get(SESSION_KEY), None);
    assert!(!client.has_csrf());
    assert_eq!(
        machine.phase(),
        AuthPhase::SignedOut {
            session_expired: false
        }
    );
}

#[test]
fn signing_out_offline_drops_the_token_and_revokes_it_later() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    let machine = AuthMachine::new(client.clone(), Rc::new(MemoryKv::new()));
    let lost = Rc::new(RefCell::new(0));
    let seen = lost.clone();
    client.on_session_lost(move || *seen.borrow_mut() += 1);
    secrets.set(SESSION_KEY, "old").unwrap();
    script.reply(
        "/auth/v1/login/totp/pending",
        200,
        &[],
        json!({"status": "none"}),
    );
    script.reply("/user/v1/get", 200, &[], user(3));
    block_on(machine.hydrate());

    script.reply("/csrf/v1/generate", 0, &[], Value::Null);
    block_on(machine.log_out(None)).unwrap();
    assert!(matches!(machine.phase(), AuthPhase::SignedOut { .. }));
    assert_eq!(secrets.get(SESSION_KEY), None);
    assert!(client.has_pending_revocations());

    secrets.set(SESSION_KEY, "new").unwrap();
    script.reply("/csrf/v1/generate", 503, &[], Value::Null);
    assert!(!block_on(client.revoke_pending_sessions()));

    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
    script.reply(
        "/auth/v1/log_out",
        401,
        &[(SESSION_HEADER, "")],
        json!({"error": {"code": "AUTH_UNAUTHENTICATED"}}),
    );
    assert!(block_on(client.revoke_pending_sessions()));
    let revoke = script.sent().pop().unwrap();
    assert_eq!(header(&revoke, SESSION_HEADER), Some("old"));
    assert_eq!(header(&revoke, CSRF_HEADER), Some("c"));
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("new"));
    assert!(!client.has_csrf());
    assert_eq!(*lost.borrow(), 0);
}

#[test]
fn a_session_that_cannot_be_stored_is_retried_then_reported() {
    let (script, secrets, client) = setup(KeyStoreKind::OsKeystore);
    let reports = Rc::new(Cell::new(0));
    let seen = reports.clone();
    client.on_session_unsaved(move || seen.set(seen.get() + 1));

    secrets.failing_flushes.set(1);
    script.reply("/user/v1/get", 200, &[(SESSION_HEADER, "first")], user(3));
    block_on(client.get_user()).unwrap();
    assert!(client.session_saved());
    assert_eq!((secrets.writes.get(), reports.get()), (2, 0));

    secrets.failing_flushes.set(2);
    script.reply("/user/v1/get", 200, &[(SESSION_HEADER, "second")], user(3));
    block_on(client.get_user()).unwrap();
    assert!(!client.session_saved());
    assert_eq!(reports.get(), 1);
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("second"));

    client.clear_session();
    assert!(client.session_saved());
}

#[test]
fn pending_login_needs_the_totp_step() {
    let (script, _secrets, client) = setup(KeyStoreKind::File);
    let machine = AuthMachine::new(client.clone(), Rc::new(MemoryKv::new()));
    script.reply(
        "/csrf/v1/generate",
        200,
        &[(SESSION_HEADER, "a")],
        json!({"token": "c"}),
    );
    script.reply(
        "/auth/v1/log_in",
        200,
        &[(SESSION_HEADER, "a2")],
        json!({"status": "totp_required", "totp_token": "tt"}),
    );
    let step = block_on(machine.log_in("u@example.com", &Secret::new("pw")));
    assert_eq!(step, Ok(SignInStep::TotpRequired));
    assert_eq!(machine.phase(), AuthPhase::PendingTotp);
    assert!(machine.user().is_none(), "not signed in before the code");

    script.reply(
        "/auth/v1/login/totp",
        401,
        &[],
        json!({"type": "AUTH_009", "status": 401}),
    );
    let wrong = block_on(machine.submit_totp(&Secret::new("000000")));
    assert!(wrong.is_err());
    assert_eq!(machine.phase(), AuthPhase::PendingTotp);

    script.reply(
        "/auth/v1/login/totp",
        200,
        &[(SESSION_HEADER, "s"), ("x-eq-session-rotated", "1")],
        user(5),
    );
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c2"}));
    let done = block_on(machine.submit_totp(&Secret::new("123456")));
    assert!(matches!(done, Ok(SignInStep::Done(ref u)) if u.id == 5));
    let sent = script.sent();
    let body: Value = serde_json::from_slice(&sent[3].body).unwrap();
    assert_eq!(body["totp_token"], "tt");
}

#[test]
fn a_csrf_refusal_refetches_the_token_and_retries_once() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    secrets.set(SESSION_KEY, "s").unwrap();
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "stale"}));
    script.reply(
        "/bookmark/v1/sync",
        401,
        &[],
        json!({"type": "AUTH_009", "status": 401, "context": {"reason": "mismatch"}}),
    );
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "fresh"}));
    script.reply("/bookmark/v1/sync", 200, &[], json!({"applied": 1}));
    let out = block_on(client.post_json("/bookmark/v1/sync", json!({}))).unwrap();
    assert_eq!(out["applied"], 1);
    assert_eq!(header(&script.sent()[3], CSRF_HEADER), Some("fresh"));
    assert_eq!(
        secrets.get(SESSION_KEY).as_deref(),
        Some("s"),
        "not a lost session"
    );
}

#[test]
fn sync_posts_report_http_failures_with_retry_after() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    secrets.set(SESSION_KEY, "s").unwrap();
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
    script.reply(
        "/bookmark/v1/sync",
        429,
        &[("retry-after", "120")],
        json!({"type": "SRV_004", "status": 429}),
    );
    let err = block_on(client.post_json("/bookmark/v1/sync", json!({}))).unwrap_err();
    assert_eq!(err, NetError::http(429, Some(120), None));
    assert_eq!(header(&script.sent()[1], SESSION_HEADER), Some("s"));
    assert_eq!(header(&script.sent()[1], CSRF_HEADER), Some("c"));
}

#[test]
fn invalid_session_values_are_never_stored() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    secrets.set(SESSION_KEY, "good").unwrap();
    script.reply("/user/v1/get", 200, &[(SESSION_HEADER, "a;b=c")], user(1));
    block_on(client.get_user()).unwrap();
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("good"));
}

#[test]
fn keyed_registration_signs_a_fresh_nonce_and_adopts_the_server_id() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    secrets.set(SESSION_KEY, "s").unwrap();
    let kv = MemoryKv::new();
    let clock = ManualClock::new(1_000);
    let env = DeviceEnv {
        platform: Platform::Linux,
        form_factor: FormFactor::Desktop,
        os_major: Some(6),
        app_version: Some("1.0.0".into()),
        os_id: Some("  ABC  ".into()),
    };
    let nonce = crate::device::keys::b64u_encode(&[9_u8; 32]);
    let salt = crate::device::keys::b64u_encode(&[3_u8; 32]);
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
    script.reply(
        "/device/v1/challenge",
        200,
        &[],
        json!({"nonce": nonce, "salt": salt}),
    );
    script.reply(
        "/device/v1/register",
        409,
        &[],
        json!({"type": "DB_003", "status": 409}),
    );
    script.reply(
        "/device/v1/challenge",
        200,
        &[],
        json!({"nonce": nonce, "salt": salt}),
    );
    script.reply(
        "/device/v1/register",
        200,
        &[],
        json!({"registered": true, "device_id": "server-id"}),
    );
    let profile = crate::api::types::UserProfile::decode(&user(7)).unwrap();
    let out = block_on(ensure_device_registered(
        &client, &kv, &clock, &env, &profile, None,
    ));
    assert_eq!(
        out,
        Ok(RegisterOutcome::Registered {
            device_id: "server-id".into(),
            keyed: true
        })
    );
    let sent = script.sent();
    let first: Value = serde_json::from_slice(&sent[2].body).unwrap();
    let retry: Value = serde_json::from_slice(&sent[4].body).unwrap();
    assert_ne!(first["device_id"], retry["device_id"], "409 mints a new id");
    assert_ne!(first["public_key"], retry["public_key"], "and a new key");
    assert_eq!(retry["client"], "nsh");
    assert_eq!(retry["key_store"], "file");
    let mut members: Vec<&String> = retry["public_key"].as_object().unwrap().keys().collect();
    members.sort();
    assert_eq!(members, ["crv", "kty", "x", "y"]);
    let expected_hint = crate::device::keys::continuity_hint(&[3_u8; 32], "abc");
    assert_eq!(retry["continuity_hint"], expected_hint.as_str());
    assert_eq!(
        kv.get("easyquran.device.id.7").as_deref(),
        Some("server-id")
    );
    let stored = crate::device::register::load_device_key(secrets.as_ref(), 7).unwrap();
    assert_eq!(stored.device_id, "server-id");

    let again = block_on(ensure_device_registered(
        &client, &kv, &clock, &env, &profile, None,
    ));
    assert_eq!(again, Ok(RegisterOutcome::NotDue));
}

#[test]
fn ios_without_secure_hardware_registers_keyless() {
    let (script, secrets, client) = setup(KeyStoreKind::None);
    secrets.set(SESSION_KEY, "s").unwrap();
    let env = DeviceEnv {
        platform: Platform::Ios,
        form_factor: FormFactor::Phone,
        os_major: Some(19),
        app_version: None,
        os_id: None,
    };
    script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
    script.reply(
        "/device/v1/register",
        200,
        &[],
        json!({"registered": true, "device_id": "d"}),
    );
    let profile = crate::api::types::UserProfile::decode(&user(2)).unwrap();
    let out = block_on(ensure_device_registered(
        &client,
        &MemoryKv::new(),
        &ManualClock::new(0),
        &env,
        &profile,
        None,
    ));
    assert!(matches!(
        out,
        Ok(RegisterOutcome::Registered { keyed: false, .. })
    ));
    let body: Value = serde_json::from_slice(&script.sent()[1].body).unwrap();
    assert_eq!(body["client"], "nsh");
    assert_eq!(body["key_store"], "none");
    assert!(body.get("public_key").is_none() && body.get("nonce").is_none());
}

#[test]
fn secrets_never_show_in_debug_or_display() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    secrets.set(SESSION_KEY, "SESSION-VALUE-xyz").unwrap();
    script.reply(
        "/csrf/v1/generate",
        200,
        &[],
        json!({"token": "CSRF-TOKEN-xyz"}),
    );
    script.reply(
        "/auth/v1/2fa/setup",
        200,
        &[],
        json!({
            "secret": "TOTPSECRETxyz", "otpauth_url": "otpauth://xyz", "backup_codes": ["BACKUPxyz"]
        }),
    );
    let setup = block_on(client.twofa_setup(None)).unwrap();
    let machine = AuthMachine::new(client.clone(), Rc::new(MemoryKv::new()));
    script.reply(
        "/auth/v1/log_in",
        200,
        &[],
        json!({"status": "totp_required", "totp_token": "TOTPTOKENxyz"}),
    );
    let _ = block_on(machine.log_in("a@b.c", &Secret::new("PASSWORDxyz")));
    let outcome = crate::api::types::SignInOutcome::decode(
        &json!({"status": "totp_required", "totp_token": "TOTPTOKENxyz"}),
    )
    .unwrap();
    let key = crate::device::DeviceKey::generate();
    let error = ApiError::Http(Box::new(crate::api::HttpError::decode(
        401,
        &json!({"type":"AUTH_001"}),
        None,
    )));
    let shown = [
        format!("{client:?}"),
        format!("{machine:?}"),
        format!("{setup:?}"),
        format!("{outcome:?}"),
        format!("{key:?}"),
        format!("{error:?}"),
        format!("{error}"),
        format!("{:?}", Secret::new("PASSWORDxyz")),
    ]
    .join("\n");
    for secret in [
        "SESSION-VALUE",
        "CSRF-TOKEN",
        "TOTPSECRET",
        "otpauth://",
        "BACKUP",
        "TOTPTOKEN",
        "PASSWORD",
        key.to_secret().expose(),
    ] {
        assert!(!shown.contains(secret), "{secret} leaked:\n{shown}");
    }
}

#[test]
fn native_oauth_link_endpoints_send_session_and_csrf_and_decode_identities() {
    let (script, secrets, client) = setup(KeyStoreKind::None);
    secrets.set(SESSION_KEY, "sess-link").unwrap();
    script.reply("/csrf/v1/generate", 200, &[], json!({ "token": "csrf-1" }));
    let summary = json!({
        "identities": [
            { "provider": "google", "provider_user_id": "g-1", "created_at": "2026-11-24T00:00:00Z" }
        ],
        "has_password": true,
        "passkey_count": 0,
        "can_unlink_any": true,
        "linkable_providers": ["github", "discord"]
    });
    script.reply("/auth/google/v1/token/link", 200, &[], summary.clone());
    script.reply("/auth/github/v1/native/link", 200, &[], summary);

    let google = block_on(client.oauth_token_link(
        crate::api::types::OAuthProvider::Google,
        &crate::api::types::ProviderToken::Google {
            id_token: Secret::new("id-tok"),
            access_token: None,
        },
    ))
    .expect("google link");
    assert_eq!(google.identities.len(), 1);
    assert_eq!(google.identities[0].provider, "google");

    let github = block_on(client.oauth_native_link(
        crate::api::types::OAuthProvider::Github,
        &Secret::new("code-1"),
        &Secret::new("verifier-1"),
        "https://easyquran.fyi/api/auth/github/v1/native/relay",
    ))
    .expect("github link");
    assert_eq!(github.linkable_providers, vec!["github", "discord"]);

    let sent = script.sent();
    assert_eq!(sent.len(), 3);
    for req in &sent[1..] {
        assert!(
            req.headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("x-eq-session") && v == "sess-link")
        );
        assert!(
            req.headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("csrf-token") && v == "csrf-1")
        );
    }
}

#[test]
fn passkey_login_sends_opaque_handle_and_signed_response_on_the_native_session() {
    use crate::passkey::{Assertion, RequestOptions};

    let (script, _, client) = setup(KeyStoreKind::File);
    script.reply(
        "/csrf/v1/generate",
        200,
        &[(SESSION_HEADER, "anon-passkey")],
        json!({"token": "csrf"}),
    );
    script.reply(
        "/passkey/v1/login/begin",
        200,
        &[],
        json!({
            "state_handle": "opaque-server-state",
            "challenge": {"publicKey": {
                "challenge": "AAECAwQFBgcICQoLDA0ODw",
                "rpId": "easyquran.fyi",
                "allowCredentials": [],
                "userVerification": "required"
            }}
        }),
    );
    let totp = "a".repeat(64);
    script.reply(
        "/passkey/v1/login/finish",
        200,
        &[],
        json!({
            "status": "totp_required",
            "totp_token": totp
        }),
    );

    let begin = block_on(client.passkey_login_begin()).unwrap();
    let options = RequestOptions::decode(&begin.challenge).unwrap();
    let data = json!({
        "type": "webauthn.get",
        "challenge": "AAECAwQFBgcICQoLDA0ODw",
        "origin": "https://easyquran.fyi"
    });
    let assertion = Assertion {
        credential_id: vec![251, 255].into(),
        client_data_json: data.to_string().into_bytes().into(),
        authenticator_data: vec![1, 2].into(),
        signature: vec![3, 4].into(),
        user_handle: Some(vec![7; 16].into()),
    };
    assertion.validate(&options.challenge).unwrap();
    let outcome =
        block_on(client.passkey_login_finish(assertion.credential(), &begin.state_handle));
    assert!(matches!(
        outcome,
        Ok(crate::api::types::SignInOutcome::TotpRequired(_))
    ));
    let sent = script.sent();
    let finish: Value = serde_json::from_slice(&sent[2].body).unwrap();
    assert_eq!(header(&sent[2], SESSION_HEADER), Some("anon-passkey"));
    assert_eq!(finish["state_handle"], "opaque-server-state");
    assert_eq!(finish["credential"]["id"], "-_8");
    assert_eq!(finish["credential"]["rawId"], "-_8");
    assert_eq!(finish["credential"]["response"]["authenticatorData"], "AQI");
    assert_eq!(finish["credential"]["response"]["signature"], "AwQ");
    assert_eq!(
        finish["credential"]["response"]["userHandle"],
        "BwcHBwcHBwcHBwcHBwcHBw"
    );
    assert_eq!(finish.as_object().unwrap().len(), 2);
}

#[test]
fn tokenless_device_refresh_keeps_the_token_needed_for_sign_out() {
    use crate::device::register::{REGISTER_INTERVAL_MS, registered_token};

    let (script, secrets, client) = setup(KeyStoreKind::None);
    secrets.set(SESSION_KEY, "signed-in").unwrap();
    let kv = Rc::new(MemoryKv::new());
    let machine = AuthMachine::new(client.clone(), kv.clone());
    script.reply(
        "/auth/v1/login/totp/pending",
        200,
        &[],
        json!({"status":"none"}),
    );
    script.reply("/user/v1/get", 200, &[], user(7));
    block_on(machine.hydrate());
    let profile = machine.user().unwrap();

    let env = DeviceEnv {
        platform: Platform::Ios,
        form_factor: FormFactor::Phone,
        os_major: None,
        app_version: None,
        os_id: None,
    };
    let clock = ManualClock::new(1000);
    script.reply("/csrf/v1/generate", 200, &[], json!({"token":"csrf"}));
    for _ in 0..2 {
        script.reply(
            "/device/v1/register",
            200,
            &[],
            json!({"registered":true,"device_id":"server-device"}),
        );
    }
    let token = "fcm:token-1";
    block_on(ensure_device_registered(
        &client,
        kv.as_ref(),
        &clock,
        &env,
        &profile,
        Some(token),
    ))
    .unwrap();
    clock.advance(REGISTER_INTERVAL_MS);
    block_on(ensure_device_registered(
        &client,
        kv.as_ref(),
        &clock,
        &env,
        &profile,
        None,
    ))
    .unwrap();
    assert_eq!(registered_token(kv.as_ref(), 7).as_deref(), Some(token));

    script.reply("/device/v1/token/delete", 200, &[], json!({"removed":true}));
    script.reply(
        "/auth/v1/log_out",
        200,
        &[],
        json!({"message":"Logged out"}),
    );
    let stored = registered_token(kv.as_ref(), 7);
    block_on(machine.log_out(stored.as_deref())).unwrap();
    assert_eq!(registered_token(kv.as_ref(), 7), None);

    let sent = script.sent();
    let body = |index: usize| serde_json::from_slice::<Value>(&sent[index].body).unwrap();
    assert_eq!(body(3)["token"], token);
    assert!(body(4).get("token").is_none());
    assert_eq!(body(5), json!({"expected_user_id":7,"token":token}));
}

#[test]
fn a_late_reply_to_a_replaced_session_leaves_the_new_one_stored() {
    let unauthenticated = json!({"error": {"code": "AUTH_UNAUTHENTICATED"}});
    for (status, header, body) in [
        (200, Some(""), json!({"devices": []})),
        (200, Some("old-rotated"), json!({"devices": []})),
        (401, Some(""), unauthenticated.clone()),
        (401, None, unauthenticated.clone()),
    ] {
        let (script, secrets, client) = setup(KeyStoreKind::File);
        secrets.set(SESSION_KEY, "old").unwrap();
        let lost = Rc::new(RefCell::new(0));
        let seen = lost.clone();
        client.on_session_lost(move || *seen.borrow_mut() += 1);
        script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c"}));
        block_on(client.refresh_csrf()).unwrap();
        let headers: Vec<(&str, &str)> = header.map(|v| (SESSION_HEADER, v)).into_iter().collect();
        script.reply("/device/v1/list", status, &headers, body);
        let signed_in_again = secrets.clone();
        *script.meanwhile.borrow_mut() = Some(Box::new(move || {
            signed_in_again.set(SESSION_KEY, "new").unwrap();
        }));
        let _ = block_on(client.devices());
        assert_eq!(
            secrets.get(SESSION_KEY).as_deref(),
            Some("new"),
            "{status} {header:?}"
        );
        assert_eq!(*lost.borrow(), 0, "{status} {header:?}");
    }
}

#[test]
fn a_late_probe_neither_signs_out_nor_brings_back_the_old_account() {
    for (status, body) in [
        (401, json!({"error": {"code": "AUTH_UNAUTHENTICATED"}})),
        (403, Value::Null),
        (200, user(1)),
    ] {
        let (script, secrets, client) = setup(KeyStoreKind::File);
        let machine = AuthMachine::new(client.clone(), Rc::new(MemoryKv::new()));
        secrets.set(SESSION_KEY, "old").unwrap();
        script.reply(
            "/auth/v1/login/totp/pending",
            200,
            &[],
            json!({"status": "none"}),
        );
        script.reply("/user/v1/get", 200, &[], user(1));
        block_on(machine.hydrate());

        script.reply("/user/v1/get", status, &[], body);
        script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c1"}));
        script.reply(
            "/auth/v1/log_out",
            200,
            &[(SESSION_HEADER, "")],
            json!({"message": "Logged out"}),
        );
        script.reply(
            "/csrf/v1/generate",
            200,
            &[(SESSION_HEADER, "anon")],
            json!({"token": "c2"}),
        );
        script.reply(
            "/auth/v1/log_in",
            200,
            &[(SESSION_HEADER, "new"), ("x-eq-session-rotated", "1")],
            user(2),
        );
        script.reply("/csrf/v1/generate", 200, &[], json!({"token": "c3"}));
        let switching = machine.clone();
        *script.meanwhile.borrow_mut() = Some(Box::new(move || {
            block_on(switching.log_out(None)).unwrap();
            block_on(switching.log_in("u2@example.com", &Secret::new("pw-123456789"))).unwrap();
        }));
        assert_eq!(block_on(machine.refresh_user()), SessionProbe::Unknown);
        assert_eq!(machine.user().map(|u| u.id), Some(2), "{status}");
        assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("new"), "{status}");
    }
}

#[test]
fn a_401_for_a_rotated_session_keeps_the_user_signed_in() {
    let (script, secrets, client) = setup(KeyStoreKind::File);
    let machine = AuthMachine::new(client, Rc::new(MemoryKv::new()));
    secrets.set(SESSION_KEY, "old").unwrap();
    script.reply(
        "/auth/v1/login/totp/pending",
        200,
        &[],
        json!({"status": "none"}),
    );
    script.reply("/user/v1/get", 200, &[], user(1));
    block_on(machine.hydrate());

    script.reply(
        "/user/v1/get",
        401,
        &[(SESSION_HEADER, "")],
        json!({"error": {"code": "AUTH_UNAUTHENTICATED"}}),
    );
    let rotating = secrets.clone();
    *script.meanwhile.borrow_mut() = Some(Box::new(move || {
        rotating.set(SESSION_KEY, "rotated").unwrap();
    }));
    assert_eq!(block_on(machine.refresh_user()), SessionProbe::Unknown);
    assert_eq!(machine.user().map(|u| u.id), Some(1));
    assert_eq!(secrets.get(SESSION_KEY).as_deref(), Some("rotated"));
}
