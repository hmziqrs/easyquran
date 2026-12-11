//! End-to-end headless parity tests exercising every testable PARITY.md row
//! against the real NSH engine (`Headless`) and a scripted API backend
//! (`FakeServer`). Keeps all tests fast, deterministic, and isolated in
//! per-test temp directories.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::{Duration, SystemTime},
};

use easyquran::{
    app::{self, Services},
    shell::{
        self, nav,
        routes::{ReaderLink, ReaderScope, ReaderTarget, Route, SettingsSection},
    },
    stores::{consent::ConsentStore, locale},
    ui::{button::button, toast::notify},
};
use eq_core::{
    api::{ApiConfig, AuthPhase, Secret, types::ReportBody},
    device::{DeviceEnv, FormFactor, Platform},
    i18n::Locale,
    kv::{KeyStoreKind, KeyValue, KvError, MemoryKv, SecretStore},
    net::{NetError, NetFuture, Request, Response, Transport},
    quran::{
        meta::meta,
        store::{ArtifactBase, ArtifactState, ArtifactStore, CHUNK_BYTES},
        types::SurahNormalization,
    },
    store::{account_file, bookmarks, preferences, sessions},
};
use nsh_core::{
    geometry::{Points, Size},
    prelude::*,
    time::Clock,
};
use nsh_engine::{Assets, EngineConfig, Root};
use nsh_testing::{DialogAnswer, Headless, StubNetwork, StubResponse};
use serde_json::{Value, json};

const BASE: &str = "https://api.parity.test";
const SESSION: &str = "sess-parity";
const CSRF: &str = "csrf-parity";
const CHALLENGE: &str = "AAECAwQFBgcICQoLDA0ODw";

static SENT: Mutex<Vec<Request>> = Mutex::new(Vec::new());
static SECRETS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
static REQUIRE_TOTP: AtomicBool = AtomicBool::new(false);
static FRESH_AUTH_READY: AtomicBool = AtomicBool::new(false);
static SUITE: Mutex<()> = Mutex::new(());
static DOWNLOAD_STAGE: AtomicU8 = AtomicU8::new(0);
static PASSKEY_SAVED: AtomicBool = AtomicBool::new(false);
#[cfg(debug_assertions)]
static REMINDER_CALLS: Mutex<Vec<Option<easyquran::services::notifications::DailyReminder>>> =
    Mutex::new(Vec::new());
#[cfg(debug_assertions)]
static PUSH_DELIVERIES: AtomicU8 = AtomicU8::new(0);
#[cfg(debug_assertions)]
static PUSH_DELETIONS: AtomicU8 = AtomicU8::new(0);

const ARTIFACT: &str = "simple-clean";
const ARTIFACT_PATH: &str = "/tanzil/arabic/quran-simple-clean.sqlite";
const UPDATE_FEED: &str = "https://github.com/example/parity/releases/latest/download/latest.json";

fn suite() -> MutexGuard<'static, ()> {
    let guard = SUITE.lock().unwrap_or_else(|e| e.into_inner());
    clear_harness();
    DOWNLOAD_STAGE.store(0, Ordering::SeqCst);
    PASSKEY_SAVED.store(false, Ordering::SeqCst);
    guard
}

fn clear_harness() {
    SENT.lock().unwrap().clear();
    SECRETS.lock().unwrap().clear();
    REQUIRE_TOTP.store(false, Ordering::SeqCst);
    FRESH_AUTH_READY.store(false, Ordering::SeqCst);
}

fn sent() -> Vec<Request> {
    SENT.lock().unwrap().clone()
}

fn path(req: &Request) -> &str {
    req.url.strip_prefix(BASE).unwrap_or(&req.url)
}

fn body(req: &Request) -> Value {
    serde_json::from_slice(&req.body).unwrap_or(Value::Null)
}

struct TestSecrets;

impl SecretStore for TestSecrets {
    fn get(&self, key: &str) -> Option<String> {
        SECRETS.lock().unwrap().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        SECRETS
            .lock()
            .unwrap()
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }
    fn remove(&self, key: &str) {
        SECRETS.lock().unwrap().remove(key);
    }
    fn kind(&self) -> KeyStoreKind {
        KeyStoreKind::None
    }
}

fn user_json() -> Value {
    json!({
        "id": 42,
        "name": "Parity Reader",
        "email": "parity@example.com",
        "is_verified": true,
        "is_minor": false,
        "age_declared_at": null,
        "role": "user",
        "two_fa_enabled": false
    })
}

fn reply(status: u16, headers: &[(&str, &str)], body: Value) -> Response {
    Response {
        status,
        headers: headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        body: serde_json::to_vec(&body).unwrap(),
    }
}

fn sync_reply(p: &str, sent: &Value) -> Value {
    let results: Vec<Value> = sent["mutations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let id = m.get("id").or_else(|| m.get("key")).cloned();
            json!({ "id": id, "status": "applied" })
        })
        .collect();
    let mut page = match p {
        "/bookmark/v1/sync" => {
            json!({ "folders": [], "bookmarks": [], "defaultFolderId": null })
        }
        "/reading-session/v1/sync" => json!({ "sessions": [], "progress": [] }),
        _ => json!({ "preferences": [] }),
    };
    page["rev"] = json!(1);
    page["latestRev"] = json!(1);
    page["more"] = json!(false);
    page["serverTime"] = json!(1_700_000_000_000_i64);
    page["syncEpoch"] = json!("epoch-parity");
    page["tombstoneFloor"] = json!(0);
    page["results"] = json!(results);
    page
}

fn translation_range(from: u32, to: u32) -> Value {
    let mut surahs = Vec::new();
    let ayahs: Vec<_> = (from..=to)
        .map(|index| {
            let (surah, ayah) = meta().verse_at_global(index).unwrap();
            if surahs.last() != Some(&surah) {
                surahs.push(surah);
            }
            json!({
                "key": format!("{surah}:{ayah}"),
                "surah": surah,
                "ayah": ayah,
                "globalIndex": index,
                "text": format!("Translation fixture {index}"),
            })
        })
        .collect();
    let normalizations: Vec<_> = surahs
        .into_iter()
        .map(|surah| SurahNormalization::translation("en.sahih", surah))
        .collect();
    json!({ "data": { "ayahs": ayahs, "normalizations": normalizations } })
}

struct FakeServer;

impl FakeServer {
    fn answer(req: &Request) -> Response {
        let p = path(req);
        match p {
            "/quran/sources/en.sahih/range?from=1&to=300" => {
                reply(200, &[], translation_range(1, 300))
            }
            "/quran/sources/en.sahih/range?from=301&to=301" => {
                reply(200, &[], translation_range(301, 301))
            }
            "/csrf/v1/generate" => reply(200, &[], json!({ "token": CSRF })),
            "/auth/v1/log_in" => {
                if REQUIRE_TOTP.load(Ordering::SeqCst) {
                    reply(
                        200,
                        &[],
                        json!({ "status": "totp_required", "totp_token": "totp-tok-42" }),
                    )
                } else {
                    reply(
                        200,
                        &[("x-eq-session", SESSION), ("x-eq-session-rotated", "1")],
                        user_json(),
                    )
                }
            }
            "/auth/v1/login/totp" => reply(
                200,
                &[("x-eq-session", SESSION), ("x-eq-session-rotated", "1")],
                user_json(),
            ),
            "/auth/v1/log_out" => reply(200, &[("x-eq-session", "")], json!({})),
            "/passkey/v1/login/begin" => reply(
                200,
                &[],
                json!({
                    "state_handle": "login-fixture",
                    "challenge": {"publicKey": {
                        "challenge": CHALLENGE, "rpId": "easyquran.fyi", "userVerification": "required"
                    }}
                }),
            ),
            "/passkey/v1/login/finish" => reply(
                200,
                &[("x-eq-session", SESSION), ("x-eq-session-rotated", "1")],
                user_json(),
            ),
            "/passkey/v1/register/begin" => reply(
                200,
                &[],
                json!({
                    "state_handle": "register-fixture",
                    "challenge": {"publicKey": {
                        "challenge": CHALLENGE,
                        "rp": {"id": "easyquran.fyi", "name": "EasyQuran"},
                        "user": {"id": "Bw", "name": "fixture", "displayName": "Parity Reader"},
                        "pubKeyCredParams": [{"type": "public-key", "alg": -7}],
                        "authenticatorSelection": {"userVerification": "required"}
                    }}
                }),
            ),
            "/passkey/v1/register/finish" => {
                PASSKEY_SAVED.store(true, Ordering::SeqCst);
                reply(200, &[], passkey_fixture())
            }
            "/passkey/v1/list" => {
                let data = PASSKEY_SAVED
                    .load(Ordering::SeqCst)
                    .then(passkey_fixture)
                    .into_iter()
                    .collect::<Vec<_>>();
                reply(200, &[], json!({"data": data}))
            }
            "/passkey/v1/remove" => {
                PASSKEY_SAVED.store(false, Ordering::SeqCst);
                reply(200, &[], json!({}))
            }
            "/user/v1/get" => reply(200, &[], user_json()),
            "/user/v1/update" => {
                let mut u = user_json();
                if let Some(name) = body(req).get("name").and_then(Value::as_str) {
                    u["name"] = json!(name);
                }
                u["email_change_pending"] = json!(false);
                reply(200, &[], u)
            }
            "/user/v1/age/declare" => {
                let mut u = user_json();
                u["age_declared_at"] = json!("2026-11-24T00:00:00Z");
                reply(200, &[], u)
            }
            "/user/v1/identities" => reply(
                200,
                &[],
                json!({
                    "identities": [
                        {
                            "provider": "google",
                            "provider_user_id": "g-42",
                            "created_at": "2026-11-01T00:00:00Z"
                        }
                    ],
                    "has_password": true,
                    "passkey_count": 0,
                    "can_unlink_any": true,
                    "linkable_providers": ["github", "discord"]
                }),
            ),
            "/user/v1/identities/unlink" => reply(
                200,
                &[],
                json!({
                    "identities": [],
                    "has_password": true,
                    "passkey_count": 0,
                    "can_unlink_any": false,
                    "linkable_providers": ["google", "github", "discord"]
                }),
            ),
            "/auth/v1/reauth/status" => reply(
                200,
                &[],
                json!({
                    "ready": FRESH_AUTH_READY.load(Ordering::SeqCst),
                    "has_password": true,
                    "two_fa_enabled": false
                }),
            ),
            "/auth/v1/reauth" => {
                FRESH_AUTH_READY.store(true, Ordering::SeqCst);
                reply(200, &[], json!({ "ready": true }))
            }
            "/auth/v1/2fa/setup" => reply(
                200,
                &[],
                json!({
                    "secret": "JBSWY3DPEHPK3PXP",
                    "otpauth_url": "otpauth://totp/EasyQuran:parity@example.com?secret=JBSWY3DPEHPK3PXP",
                    "backup_codes": ["CODE-1", "CODE-2"]
                }),
            ),
            "/auth/v1/sessions/list" => reply(
                200,
                &[],
                json!({
                    "data": [
                        {
                            "id": 101,
                            "isCurrent": true,
                            "device": "EasyQuran macOS",
                            "ip_address": "127.0.0.1",
                            "last_seen": "2026-11-24T00:00:00Z",
                            "created_at": "2026-11-24T00:00:00Z"
                        },
                        {
                            "id": 102,
                            "isCurrent": false,
                            "device": "Firefox Desktop",
                            "ip_address": "127.0.0.2",
                            "last_seen": "2026-11-23T00:00:00Z",
                            "created_at": "2026-11-23T00:00:00Z"
                        }
                    ]
                }),
            ),
            p if p.starts_with("/auth/v1/sessions/terminate/") => reply(200, &[], json!({})),
            "/device/v1/register" => reply(
                200,
                &[],
                json!({ "registered": true, "device_id": "0190f5c2-0000-7000-8000-000000000042" }),
            ),
            "/device/v1/list" => reply(
                200,
                &[],
                json!({
                    "devices": [
                        {
                            "device_id": "0190f5c2-0000-7000-8000-000000000042",
                            "name": "MacBook",
                            "platform": "macos",
                            "client": "nsh",
                            "form_factor": "desktop",
                            "current": true,
                            "session_count": 1
                        }
                    ]
                }),
            ),
            "/device/v1/rename" => reply(200, &[], json!({ "renamed": true })),
            "/device/v1/delete" => reply(200, &[], json!({ "revoked": true })),
            "/device/v1/token/delete" => reply(200, &[], json!({ "removed": true })),
            "/user/v1/delete" => reply(
                200,
                &[("x-eq-session", "")],
                json!({ "receipt_id": "rcpt-42", "user_row_erased": true }),
            ),
            "/notification/v1/reminder/get" => reply(
                200,
                &[],
                json!({
                    "reminder": {
                        "kind": "goal_daily",
                        "enabled": true,
                        "time_zone": "UTC",
                        "reminder_minute": 480,
                        "quiet_start_minute": 1320,
                        "quiet_end_minute": 420
                    }
                }),
            ),
            "/notification/v1/reminder/set" => reply(200, &[], json!({ "reminder": body(req) })),
            "/user/analytics/v1/events" => reply(200, &[], json!({ "accepted": 1 })),
            "/user/analytics/v1/summary" => reply(
                200,
                &[],
                json!({
                    "totals": { "ayahs": 128, "ms": 600000, "days": 4 },
                    "topSurahs": [{ "surah": 1, "reads": 14, "ms": 60000 }],
                    "topAyahs": [{ "surah": 1, "ayah": 1, "reads": 7, "ms": 15000 }],
                    "days": [{ "day": "2026-11-24", "ayahs": 32, "ms": 120000 }]
                }),
            ),
            p if p.starts_with("/user/analytics/v1/days") => reply(
                200,
                &[],
                json!({
                    "days": [
                        { "day": "2026-11-24", "ayahs": 32, "ms": 120000 }
                    ]
                }),
            ),
            "/appeal/v1/submit" => reply(200, &[], json!({ "received": true })),
            "/report/v1/submit" => reply(200, &[], json!({ "received": true })),
            "/newsletter/v1/confirm" => reply(200, &[], json!({ "confirmed": true })),
            "/newsletter/v1/subscribe" => reply(200, &[], json!({ "subscribed": true })),
            p if p.ends_with("/sync") => reply(200, &[], sync_reply(p, &body(req))),
            _ => reply(404, &[], json!({ "type": "NOT_FOUND", "status": 404 })),
        }
    }
}

fn passkey_fixture() -> Value {
    json!({"id": 1, "credential_id": "-_8", "device_type": "Parity passkey"})
}

impl Transport for FakeServer {
    fn send(&self, request: Request) -> NetFuture<'_, Response> {
        if path(&request) == ARTIFACT_PATH {
            let initial = request
                .headers
                .iter()
                .any(|(key, value)| key == "range" && value == "bytes=0-524287");
            SENT.lock().unwrap().push(request);
            return Box::pin(async move {
                if initial {
                    return Ok(Response {
                        status: 206,
                        headers: Vec::new(),
                        body: vec![0; CHUNK_BYTES as usize],
                    });
                }
                while DOWNLOAD_STAGE.load(Ordering::SeqCst) == 0 {
                    timer(Duration::from_millis(20)).await;
                }
                if DOWNLOAD_STAGE.load(Ordering::SeqCst) == 1 {
                    return Err(NetError::Offline("fixture disconnected".into()));
                }
                Ok(reply(200, &[], Value::Null))
            });
        }
        let response = Self::answer(&request);
        SENT.lock().unwrap().push(request);
        Box::pin(async move { Ok(response) })
    }
}

fn test_data_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("eq-parity-{tag}-{}", std::process::id()))
}

fn artifact_base(tag: &str) -> ArtifactBase {
    let local = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../db/quran");
    if local
        .join("arabic/quran-uthmani-annotated.sqlite")
        .is_file()
    {
        return ArtifactBase::Directory(local);
    }
    ArtifactBase::Directory(test_data_dir(tag).join("artifacts"))
}

fn make_services(tag: &str) -> Services {
    let dir = test_data_dir(tag);
    Services {
        transport: Rc::new(FakeServer),
        kv: Rc::new(MemoryKv::new()) as Rc<dyn KeyValue>,
        secrets: Some(Rc::new(TestSecrets)),
        data_dir: Some(dir),
        api: ApiConfig::new(BASE),
        artifact_base: artifact_base(tag),
        device: DeviceEnv {
            platform: Platform::Macos,
            form_factor: FormFactor::Desktop,
            os_major: Some(15),
            app_version: Some("0.1.0".into()),
            os_id: None,
        },
    }
}

/// Queued command executed on the engine thread when the test presses the
/// hidden driver button (`drive-step`).
#[derive(Clone, Default)]
struct Drive {
    route: Option<Route>,
    toast: Option<String>,
    sign_in_totp: bool,
    submit_totp: bool,
    set_locale: Option<Locale>,
    write_note: bool,
    minor_gate: Option<bool>,
    send_report: bool,
    fetch_insights: bool,
    download: bool,
    read_range: bool,
    sign_out_with_push: bool,
    move_cursor: Option<(u16, u16)>,
    #[cfg(debug_assertions)]
    online: Option<bool>,
}

static PENDING_DRIVE: Mutex<Option<Drive>> = Mutex::new(None);

#[component]
fn ParityApp(props: ParityProps) -> impl IntoElement {
    locale::install();
    let mut services = make_services(&props.tag);
    if props.remote {
        services.artifact_base = ArtifactBase::Remote(BASE.into());
    }
    let stores = app::provide(services);
    shell::install();
    let auth = stores.auth;
    let sync = stores.sync;
    let range = signal(None);
    let run_pending = move || {
        let Some(cmd) = PENDING_DRIVE.lock().unwrap().take() else {
            return;
        };
        if let Some(loc) = cmd.set_locale {
            locale::set_locale(loc);
        }
        if let Some(minor) = cmd.minor_gate {
            ConsentStore::get().set_minor_account(minor);
        }
        if let Some(msg) = cmd.toast {
            notify(msg);
        }
        if let Some(route) = cmd.route {
            nav::open(route);
        }
        if cmd.sign_in_totp {
            spawn(async move {
                let _ = auth
                    .sign_in("parity@example.com".into(), Secret::new("password-123456"))
                    .await;
            });
        }
        if cmd.submit_totp {
            spawn(async move {
                let _ = auth.submit_totp(Secret::new("123456")).await;
            });
        }
        if cmd.write_note {
            sync.write(
                easyquran::stores::sync::Area::Bookmarks,
                |s| bookmarks::toggle(s, 1, 1, None).map(|_| ()),
                |_| {},
            );
            sync.write(
                easyquran::stores::sync::Area::Preferences,
                |s| preferences::set_reading_bookmark(s, 1, 1, None).map(|_| ()),
                |_| {},
            );
        }
        if cmd.send_report
            && let Some(client) = auth.client()
        {
            let body = ReportBody {
                target_kind: "translation".into(),
                target_id: "en.sahih:1:1".into(),
                reason: "other".into(),
                details: Some("Typo check".into()),
                contact_email: None,
            };
            spawn(async move {
                let _ = client.report_submit(&body).await;
            });
        }
        if cmd.fetch_insights {
            spawn(async move {
                let _ = easyquran::stores::insights::fetch_summary().await;
            });
        }
        if cmd.download {
            stores.quran.download(ARTIFACT);
        }
        if cmd.read_range {
            spawn(async move {
                let result = stores.quran.read_source("en.sahih", 1, 301).await;
                range.set(Some(match result {
                    Ok((read, by)) => format!(
                        "{by:?}:{}:{}",
                        read.ayahs.len(),
                        read.ayahs.last().unwrap().text
                    ),
                    Err(error) => error.to_string(),
                }));
            });
        }
        if cmd.sign_out_with_push {
            spawn(async move {
                let _ = auth.sign_out(Some("fixture:fcm-token".into())).await;
            });
        }
        if let Some((surah, ayah)) = cmd.move_cursor {
            sync.write(
                easyquran::stores::sync::Area::Sessions,
                move |s| sessions::cursor(s, i64::from(surah), i64::from(ayah), None),
                |_| {},
            );
        }
        #[cfg(debug_assertions)]
        if let Some(online) = cmd.online {
            easyquran::stores::connectivity::debug_publish(sync, online);
        }
    };
    view()
        .flex_1()
        .direction(locale::layout_direction)
        .child(shell::shell())
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(button("drive-step", run_pending))
                .child(text(move || {
                    let p = match auth.phase() {
                        AuthPhase::SignedIn(_) => "signed-in",
                        AuthPhase::PendingTotp => "pending-totp",
                        AuthPhase::SignedOut { .. } => "signed-out",
                        AuthPhase::Unverified(_) => "unverified",
                        AuthPhase::Banned(_) => "banned",
                        AuthPhase::Unknown => "unknown",
                    };
                    SharedString::from(format!("auth-phase:{p}"))
                }))
                .child(text(move || {
                    SharedString::from(format!(
                        "consent-allowed:{}",
                        ConsentStore::get().analytics_allowed()
                    ))
                }))
                .child(text(move || {
                    SharedString::from(format!("locale-now:{:?}", locale::locale()))
                }))
                .child(text(move || range.get().unwrap_or_default())),
        )
}

#[derive(Clone, PartialEq, Props)]
struct ParityProps {
    tag: String,
    remote: bool,
}

fn desktop_config(tag: &str, remote: bool) -> EngineConfig {
    let tag = tag.to_owned();
    let mut config = EngineConfig::new(Root::new::<ParityApp>(move || ParityProps {
        tag: tag.clone(),
        remote,
    }));
    config.viewport = Size::new(Points(1280.0), Points(800.0));
    config.clock = Clock::manual(SystemTime::UNIX_EPOCH);
    config
}

struct TestDir(PathBuf);

impl TestDir {
    fn new(tag: &str) -> Self {
        let dir = Self(test_data_dir(tag));
        let _ = std::fs::remove_dir_all(&dir.0);
        dir
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn send_drive(app: &mut Headless, f: impl FnOnce(&mut Drive)) {
    let mut cmd = Drive::default();
    f(&mut cmd);
    *PENDING_DRIVE.lock().unwrap() = Some(cmd);
    app.press("role:button[drive-step]").unwrap();
}

fn start_headless(config: EngineConfig) -> Result<Headless, String> {
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.wait_for("role:button[drive-step]")?;
    Ok(app)
}

#[test]
fn offline_pack_reports_included_when_every_script_is_bundled() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("offline-pack");
    let mut app = start_headless(desktop_config("offline-pack", false))?;
    send_drive(&mut app, |d| d.route = Some(Route::Downloads));
    app.wait_for("text:Offline pack")?;
    app.wait_for("text:Every script comes with the app and reads offline.")?;
    // Nothing is left to download: the bundled set is already on the device,
    // so the web pack's "download everything" toggle must not be offered.
    app.wait_for_gone("text:Download for offline", Duration::from_secs(5))?;
    app.wait_for("text:Included")?;
    Ok(())
}

#[test]
fn quran_fallback_and_interrupted_download() -> Result<(), String> {
    let _suite = suite();
    let dir = TestDir::new("artifacts");
    let mut app = start_headless(desktop_config("artifacts", true))?;
    send_drive(&mut app, |d| d.read_range = true);
    app.wait_for("text:Api:301:Translation fixture 301")?;
    let requests = sent();
    let ranges: Vec<_> = requests
        .iter()
        .map(path)
        .filter(|path| path.starts_with("/quran/sources/"))
        .collect();
    assert_eq!(
        ranges,
        [
            "/quran/sources/en.sahih/range?from=1&to=300",
            "/quran/sources/en.sahih/range?from=301&to=301",
        ]
    );

    let artifact = ArtifactStore::new(dir.0.join("quran"), ArtifactBase::Remote(BASE.into()));
    send_drive(&mut app, |d| d.download = true);
    app.wait_for("text:48%")?;
    app.press("label:Hide download progress")?;
    app.wait_for_gone("label:Hide download progress", Duration::from_secs(5))?;
    send_drive(&mut app, |d| d.route = Some(Route::Downloads));
    app.wait_for("text:/56%.*512/")?;
    assert_eq!(
        artifact.state(ARTIFACT),
        ArtifactState::Partial { bytes: CHUNK_BYTES }
    );
    DOWNLOAD_STAGE.store(1, Ordering::SeqCst);
    app.wait_for("role:button[Retry]")?;
    DOWNLOAD_STAGE.store(2, Ordering::SeqCst);
    app.press("role:button[Retry]")?;
    app.wait_until(
        "wrong-size response discarded",
        Duration::from_secs(5),
        |_| artifact.state(ARTIFACT) == ArtifactState::Absent,
    )?;
    assert_eq!(artifact.state(ARTIFACT), ArtifactState::Absent);
    let requests = sent();
    let ranges: Vec<_> = requests
        .iter()
        .filter(|request| path(request) == ARTIFACT_PATH)
        .filter_map(|request| {
            request
                .headers
                .iter()
                .find(|(key, _)| key == "range")
                .map(|(_, value)| value)
        })
        .collect();
    assert_eq!(ranges.len(), 3);
    assert_eq!(ranges[1], ranges[2]);
    assert!(ranges[2].starts_with("bytes=524288-"));
    Ok(())
}

struct UpdateConfigAsset;

impl Assets for UpdateConfigAsset {
    fn read(&self, uri: &str) -> Result<Vec<u8>, String> {
        if uri != "asset:/nsh-updater.json" {
            return Err(format!("unknown fixture: {uri}"));
        }
        Ok(br#"{"id":"fyi.easyquran.app","version":"1.0.0","github":"example/parity"}"#.to_vec())
    }
}

#[test]
fn app_update_check_shows_new_manifest_version() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("update");
    let mut config = desktop_config("update", false);
    config.assets = Some(Arc::new(UpdateConfigAsset));
    let mut response = StubResponse::default();
    response.status = 200;
    response.body = serde_json::to_vec(&json!({
        "id": "fyi.easyquran.app",
        "version": "2.0.0",
        "platforms": {
            (nsh_updater::platform()): { "url": "app.zip" }
        },
    }))
    .unwrap();
    config.network = Some(Arc::new(StubNetwork::new([(
        UPDATE_FEED.to_owned(),
        response,
    )])));
    let mut app = start_headless(config)?;
    send_drive(&mut app, |d| {
        d.route = Some(Route::Settings(SettingsSection::App))
    });
    app.press("role:button[Check for updates]")?;
    app.wait_for("text:2.0.0")?;
    app.wait_for("text:A new version is ready")?;
    app.press("label:Dismiss update notification")?;
    app.wait_for_gone("text:A new version is ready", Duration::from_secs(5))?;
    assert!(app.shows("2.0.0"));
    Ok(())
}

#[test]
fn account_sign_out_quarantines_and_deletion_purges_local_data() -> Result<(), String> {
    let _suite = suite();
    let dir = TestDir::new("account");
    let config = desktop_config("account", false);
    #[cfg(debug_assertions)]
    let config = {
        use easyquran::services::notifications::DebugReminderScheduler;
        let mut config = config;
        REMINDER_CALLS.lock().unwrap().clear();
        config.context = config.context.with(DebugReminderScheduler {
            schedule: |reminder| REMINDER_CALLS.lock().unwrap().push(Some(reminder.clone())),
            cancel: |_| REMINDER_CALLS.lock().unwrap().push(None),
        });
        config
    };
    let mut app = start_headless(config)?;
    app.wait_for("text:auth-phase:signed-out")?;
    let account = account_file(&dir.0.join("sync"), 42);
    let sign_in = |app: &mut Headless| -> Result<(), String> {
        send_drive(app, |d| d.sign_in_totp = true);
        app.wait_for("text:auth-phase:signed-in")?;
        app.wait_until("account DB attached", Duration::from_secs(5), |_| {
            account.is_file()
        })
    };

    sign_in(&mut app)?;
    #[cfg(debug_assertions)]
    {
        send_drive(&mut app, |d| d.route = Some(Route::Bookmarks));
        send_drive(&mut app, |d| d.online = Some(false));
        let offline = "text:Offline — changes sync when you're back online.";
        app.wait_for(offline)?;
        send_drive(&mut app, |d| d.online = Some(true));
        app.wait_for_gone(offline, Duration::from_secs(5))?;
    }
    send_drive(&mut app, |d| {
        d.route = Some(Route::Settings(SettingsSection::Privacy))
    });
    app.wait_for("label:Goal reminders")?;
    app.wait_until(
        "goal reminders switch on",
        Duration::from_secs(5),
        |screen| {
            screen
                .accessibility_state("label:Goal reminders")
                .is_ok_and(|state| state.checked == Some(nsh_core::Checked::True))
        },
    )?;
    #[cfg(debug_assertions)]
    app.wait_until(
        "synced daily reminder scheduled at 08:00 UTC",
        Duration::from_secs(5),
        |_| {
            REMINDER_CALLS
                .lock()
                .unwrap()
                .iter()
                .flatten()
                .any(|reminder| {
                    reminder.minute == 480
                        && reminder.zone == "UTC"
                        && reminder.quiet == Some((1320, 420))
                })
        },
    )?;
    app.press("label:Goal reminders")?;
    app.wait_until(
        "reminder disabled on server",
        Duration::from_secs(5),
        |_| {
            sent().iter().any(|r| {
                path(r) == "/notification/v1/reminder/set"
                    && body(r)["enabled"] == false
                    && body(r)["reminder_minute"] == 480
            })
        },
    )?;
    #[cfg(debug_assertions)]
    app.wait_until("local reminder cancelled", Duration::from_secs(5), |_| {
        REMINDER_CALLS.lock().unwrap().last() == Some(&None)
    })?;
    send_drive(&mut app, |d| d.sign_out_with_push = true);
    app.wait_for("text:auth-phase:signed-out")?;
    assert!(
        account.is_file(),
        "ordinary sign-out must keep quarantined rows"
    );
    let requests = sent();
    let remove = requests
        .iter()
        .position(|r| path(r) == "/device/v1/token/delete")
        .unwrap();
    let logout = requests
        .iter()
        .position(|r| path(r) == "/auth/v1/log_out")
        .unwrap();
    assert!(remove < logout);
    assert_eq!(
        body(&requests[remove]),
        json!({"expected_user_id": 42, "token": "fixture:fcm-token"})
    );
    assert!(
        !SECRETS
            .lock()
            .unwrap()
            .values()
            .any(|value| value == SESSION)
    );

    sign_in(&mut app)?;
    send_drive(&mut app, |d| d.route = Some(Route::Account));
    app.wait_for("label:Type your email to confirm")?;
    app.type_text("label:Type your email to confirm", "parity@example.com")?;
    app.press("role:button[Delete account]")?;
    app.wait_for("text:auth-phase:signed-out")?;
    app.wait_until("erased account DB removed", Duration::from_secs(5), |_| {
        !account.exists()
    })?;
    let requests = sent();
    let delete = requests
        .iter()
        .find(|r| path(r) == "/user/v1/delete")
        .unwrap();
    assert_eq!(body(delete)["confirmEmail"], "parity@example.com");
    assert!(
        !SECRETS
            .lock()
            .unwrap()
            .values()
            .any(|value| value == SESSION)
    );
    Ok(())
}

#[cfg(debug_assertions)]
#[test]
fn push_registers_delivers_opens_and_withdraws_before_logout() -> Result<(), String> {
    use easyquran::services::push::{self, DebugPush, Event};
    use nsh_core::notifications::NotificationPermission;

    let _suite = suite();
    let _dir = TestDir::new("push");
    PUSH_DELIVERIES.store(0, Ordering::SeqCst);
    PUSH_DELETIONS.store(0, Ordering::SeqCst);
    let mut config = desktop_config("push", false);
    config.context = config.context.with(DebugPush {
        token: || Some("fixture:fcm-token".into()),
        permission: || NotificationPermission::Granted,
        delivery: || {
            PUSH_DELIVERIES.fetch_add(1, Ordering::SeqCst);
        },
        deleted: |known| {
            if known {
                PUSH_DELETIONS.fetch_add(1, Ordering::SeqCst);
            }
        },
    });
    let mut app = start_headless(config)?;
    app.wait_for("text:auth-phase:signed-out")?;
    send_drive(&mut app, |d| d.sign_in_totp = true);
    app.wait_for("text:auth-phase:signed-in")?;
    app.wait_until(
        "FCM token sent to device registration",
        Duration::from_secs(5),
        |_| {
            sent().iter().any(|r| {
                path(r) == "/device/v1/register" && body(r)["token"] == "fixture:fcm-token"
            })
        },
    )?;
    push::emit(Event::Message);
    app.wait_until(
        "foreground public notification requested",
        Duration::from_secs(5),
        |_| PUSH_DELIVERIES.load(Ordering::SeqCst) == 1,
    )?;
    push::emit(Event::PushPress);
    app.wait_for("text:Parity Reader")?;
    app.press("role:button[Sign out] >> nth=0")?;
    app.wait_for("text:auth-phase:signed-out")?;
    app.wait_until("provider token deleted", Duration::from_secs(5), |_| {
        PUSH_DELETIONS.load(Ordering::SeqCst) == 1
    })?;
    let requests = sent();
    let drop = requests
        .iter()
        .position(|r| path(r) == "/device/v1/token/delete")
        .unwrap();
    let logout = requests
        .iter()
        .position(|r| path(r) == "/auth/v1/log_out")
        .unwrap();
    assert!(drop < logout);
    assert_eq!(body(&requests[drop])["token"], "fixture:fcm-token");
    push::emit(Event::Message);
    push::emit(Event::PushPress);
    app.run_for(Duration::from_millis(100))?;
    assert_eq!(PUSH_DELIVERIES.load(Ordering::SeqCst), 1);
    assert!(!app.shows("Parity Reader"));
    Ok(())
}

#[cfg(debug_assertions)]
#[test]
fn settings_privacy_notifications_toggle_disables_and_enables_push() -> Result<(), String> {
    use easyquran::services::push::DebugPush;
    use nsh_core::notifications::NotificationPermission;

    let _suite = suite();
    let _dir = TestDir::new("push_toggle");
    PUSH_DELETIONS.store(0, Ordering::SeqCst);
    let mut config = desktop_config("push_toggle", false);
    config.context = config.context.with(DebugPush {
        token: || Some("fixture:fcm-toggle-token".into()),
        permission: || NotificationPermission::Granted,
        delivery: || {},
        deleted: |known| {
            if known {
                PUSH_DELETIONS.fetch_add(1, Ordering::SeqCst);
            }
        },
    });
    let mut app = start_headless(config)?;
    app.wait_for("text:auth-phase:signed-out")?;
    send_drive(&mut app, |d| d.sign_in_totp = true);
    app.wait_for("text:auth-phase:signed-in")?;
    app.wait_until("FCM token registered", Duration::from_secs(5), |_| {
        sent().iter().any(|r| {
            path(r) == "/device/v1/register" && body(r)["token"] == "fixture:fcm-toggle-token"
        })
    })?;
    send_drive(&mut app, |d| {
        d.route = Some(Route::Settings(SettingsSection::Privacy));
    });
    app.wait_for("text:On — you'll receive notifications.")?;
    app.press("role:button[Disable]")?;
    app.wait_for("text:Off.")?;
    app.wait_until("token deleted on disable", Duration::from_secs(5), |_| {
        sent().iter().any(|r| path(r) == "/device/v1/token/delete")
            && PUSH_DELETIONS.load(Ordering::SeqCst) >= 1
    })?;
    let register_count_before = sent()
        .iter()
        .filter(|r| {
            path(r) == "/device/v1/register" && body(r)["token"] == "fixture:fcm-toggle-token"
        })
        .count();
    app.press("role:button[Enable]")?;
    app.wait_for("text:On — you'll receive notifications.")?;
    app.wait_until(
        "token re-registered on enable",
        Duration::from_secs(5),
        |_| {
            sent()
                .iter()
                .filter(|r| {
                    path(r) == "/device/v1/register"
                        && body(r)["token"] == "fixture:fcm-toggle-token"
                })
                .count()
                > register_count_before
        },
    )?;
    Ok(())
}

#[cfg(debug_assertions)]
#[test]
fn passkey_sign_in_register_list_and_remove() -> Result<(), String> {
    use easyquran::services::passkeys::DebugAuthenticator;
    use eq_core::passkey::{Assertion, Attestation, Bytes, UserVerification};

    let _suite = suite();
    let _dir = TestDir::new("passkeys");
    fn client_data(kind: &str) -> Bytes {
        json!({
            "type": kind,
            "challenge": CHALLENGE,
            "origin": "https://easyquran.fyi",
        })
        .to_string()
        .into_bytes()
        .into()
    }
    let mut config = desktop_config("passkeys", false);
    config.context = config.context.with(DebugAuthenticator {
        assert: |options| {
            assert_eq!(options.rp_id, "easyquran.fyi");
            assert_eq!(options.user_verification, UserVerification::Required);
            Ok(Assertion {
                credential_id: vec![251, 255].into(),
                client_data_json: client_data("webauthn.get"),
                authenticator_data: vec![1, 2].into(),
                signature: vec![3, 4].into(),
                user_handle: Some(vec![7; 16].into()),
            })
        },
        register: |options| {
            assert_eq!(options.rp_id, "easyquran.fyi");
            assert_eq!(options.algorithms, [-7]);
            Ok(Attestation {
                credential_id: vec![251, 255].into(),
                client_data_json: client_data("webauthn.create"),
                attestation_object: vec![5, 6].into(),
                transports: vec!["internal".into()],
            })
        },
    });
    let mut app = start_headless(config)?;
    app.wait_for("text:auth-phase:signed-out")?;
    send_drive(&mut app, |d| d.route = Some(Route::Login));
    app.press("role:button[Continue with passkey]")?;
    app.wait_for("text:auth-phase:signed-in")?;

    send_drive(&mut app, |d| d.route = Some(Route::Account));
    app.press("role:button[Add a passkey]")?;
    app.wait_for("text:Parity passkey")?;
    send_drive(&mut app, |d| d.route = Some(Route::Home));
    send_drive(&mut app, |d| d.route = Some(Route::Account));
    app.wait_for("text:Parity passkey")?;
    app.press("role:button[Remove]")?;
    app.wait_for_gone("text:Parity passkey", Duration::from_secs(5))?;

    let requests = sent();
    let finish = |route| body(requests.iter().find(|r| path(r) == route).unwrap());
    let login = finish("/passkey/v1/login/finish");
    assert_eq!(login["state_handle"], "login-fixture");
    assert_eq!(login["credential"]["response"]["signature"], "AwQ");
    let register = finish("/passkey/v1/register/finish");
    assert_eq!(register["state_handle"], "register-fixture");
    assert_eq!(
        register["credential"]["response"]["attestationObject"],
        "BQY"
    );
    assert_eq!(register["transports"], json!(["internal"]));
    assert_eq!(finish("/passkey/v1/remove")["credential_id"], "-_8");
    assert!(!PASSKEY_SAVED.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn search_finds_arabic_and_translation_text() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("search-text");
    let mut app = start_headless(desktop_config("search-text", false))?;
    send_drive(&mut app, |d| d.route = Some(Route::Search));
    let query = "label:Search query";

    // Arabic text: the query normalises onto Al-Fatihah 1:1's bismillah.
    app.type_text(query, "بسم")?;
    app.wait_for("text:Arabic")?;
    app.wait_for("role:button[Al-Fatihah 1:1]")?;

    // Translation text: "mercy" comes from the shipped Saheeh International.
    // Its section is headed by the translation's name; the first ranked
    // verse is not 1:1, so only a card shape is asserted.
    app.clear(query)?;
    app.type_text(query, "mercy")?;
    app.wait_for("text:Saheeh International")?;
    app.wait_for("role:button[/\\d+:\\d+/]")?;
    Ok(())
}

#[test]
fn search_suggestions_recents_and_note_library_follow_reader() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("search");
    let mut app = start_headless(desktop_config("search", false))?;
    send_drive(&mut app, |d| d.route = Some(Route::Search));
    let query = "label:Search query";
    app.type_text(query, "amma")?;
    app.wait_for("role:button[Juz 30]")?;
    app.clear(query)?;
    // Cleared: the recorded query is a recents chip (the nav chip is
    // gone); pressing it replays the query.
    app.wait_for("text:Recent searches")?;
    app.wait_for_gone("role:button[Juz 30]", Duration::from_secs(5))?;
    app.press("role:button[amma]")?;
    app.wait_for("text:amma")?;
    app.wait_for("role:button[Juz 30]")?;
    app.clear(query)?;
    app.type_text(query, "fatiha")?;
    app.wait_for("text:1. Al-Fatihah")?;
    app.clear(query)?;
    app.type_text(query, "1:1")?;
    app.wait_for("role:button[Al-Fatihah 1:1]")?;
    app.press("role:button[Al-Fatihah 1:1]")?;
    app.wait_for("label:Your note >> nth=0")?;
    app.press("label:Your note >> nth=0")?;
    app.wait_for("text:Write a reflection…")?;
    app.type_text(
        "text:Write a reflection…",
        "Reflection saved through the verse editor",
    )?;
    app.back()?;
    send_drive(&mut app, |d| d.route = Some(Route::Yours));
    app.wait_for("role:button[View all notes]")?;
    app.press("role:button[View all notes]")?;
    app.wait_for("text:Reflection saved through the verse editor")?;
    Ok(())
}

#[test]
fn parity_full_app_exercise() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("suite");
    let mut app = start_headless(desktop_config("suite", false))?;
    app.wait_for("text:auth-phase:signed-out")?;

    // --- A4: Marketing / static pages (About, FAQ, Contact, Privacy, Terms) ---
    for (route, needle) in [
        (
            Route::About,
            "text:easyquran is a free Qur'an reader with no ads.",
        ),
        (Route::Faq, "text:Is easyquran free?"),
        (Route::Contact, "text:support@easyquran.fyi"),
        (Route::Privacy, "text:1. What we collect"),
        (Route::Terms, "text:Terms"),
    ] {
        send_drive(&mut app, move |d| d.route = Some(route));
        app.wait_for(needle)?;
    }

    // --- A7: Keyboard shortcuts (`/`, `mod+,`) ---
    app.press_key("/")?;
    app.wait_for("text:Go to")?;
    app.press_key("Escape")?;
    app.wait_for_gone("text:Go to", Duration::from_secs(5))?;
    app.press_key("mod+,")?;
    app.wait_for("role:button[Appearance]")?;

    // --- A8: Toast host ---
    send_drive(&mut app, |d| d.toast = Some("Parity toast live".into()));
    app.wait_for("text:Parity toast live")?;

    // --- J2-J8 & N1-N3 & O2: Every Settings section + consent + locale switch ---
    for section in SettingsSection::ALL {
        send_drive(&mut app, move |d| d.route = Some(Route::Settings(section)));
        app.run_for(Duration::from_millis(50))?;
    }
    // Privacy section: analytics toggle + consent gating (N1, N2, N3, J6)
    send_drive(&mut app, |d| {
        d.route = Some(Route::Settings(SettingsSection::Privacy));
    });
    app.wait_for("text:Analytics")?;
    app.wait_for("text:consent-allowed:false")?;
    app.press("label:Analytics")?;
    app.wait_for("text:consent-allowed:true")?;
    // Minor gate (I13) forces analytics off even when stored preference is on.
    send_drive(&mut app, |d| d.minor_gate = Some(true));
    app.wait_for("text:consent-allowed:false")?;
    send_drive(&mut app, |d| d.minor_gate = Some(false));
    app.wait_for("text:consent-allowed:true")?;
    app.press("label:Analytics")?;
    app.wait_for("text:consent-allowed:false")?;

    // Locale switch English -> Arabic -> English (O2)
    send_drive(&mut app, |d| d.set_locale = Some(Locale::Ar));
    app.wait_for("text:locale-now:Ar")?;
    send_drive(&mut app, |d| d.set_locale = Some(Locale::En));
    app.wait_for("text:locale-now:En")?;

    // --- K2 / B5: Downloads screen ---
    send_drive(&mut app, |d| d.route = Some(Route::Downloads));
    app.wait_for("text:Downloads")?;

    // --- C3 / C8 / C11: Page, Juz, Hizb readers + mode toggle + typography ---
    for scope in [
        ReaderScope::Page(1),
        ReaderScope::Juz(1),
        ReaderScope::Hizb(1),
    ] {
        let link = ReaderLink::new(ReaderTarget::arabic(scope));
        send_drive(&mut app, move |d| d.route = Some(Route::Reader(link)));
        app.wait_for("text:Page 1 · Juz 1 · Hizb 1")?;
    }
    // Switch reader mode Ayahs -> Reading -> Ayahs and adjust font size (C8).
    // Headless cannot press the reader's native settings button, so drive the
    // same controls from Settings > Reading, over the same ReaderStore.
    send_drive(&mut app, |d| {
        d.route = Some(Route::Settings(SettingsSection::Reading))
    });
    app.wait_for("label:Mode")?;
    app.press("label:Mode >> text:Reading")?;
    app.press("label:Mode >> text:Ayah-by-Ayah")?;
    app.press("label:Larger Arabic text")?;
    app.press("label:Smaller Arabic text")?;
    app.run_for(Duration::from_millis(50))?;

    // C9's share-image card is rendered by eq_core::share::render_verse_card,
    // unit-tested in share::tests::render_verse_card_emits_valid_png_with_painted_glyphs.
    // The dialog sits behind the row's More menu, which the headless macOS run
    // does not open (a native menu), so it is not driven here.

    // --- C11: Moved cursor -> resume pill -> Start over ---
    // Open the surah first so the cursor write lands on *its* thread, then
    // leave it by opening another surah; tapping it again resumes at 1:5.
    let fatiha_first = ReaderLink::new(ReaderTarget::arabic(ReaderScope::Surah(1)));
    send_drive(&mut app, move |d| {
        d.route = Some(Route::Reader(fatiha_first));
    });
    app.wait_for("text:Al-Fatihah")?;
    send_drive(&mut app, |d| d.move_cursor = Some((1, 5)));
    app.run_for(Duration::from_millis(100))?;
    let baqarah = ReaderLink::new(ReaderTarget::arabic(ReaderScope::Surah(2)));
    send_drive(&mut app, move |d| d.route = Some(Route::Reader(baqarah)));
    app.wait_for("text:Al-Baqarah")?;
    let fatiha_resume = ReaderLink::new(ReaderTarget::arabic(ReaderScope::Surah(1)));
    send_drive(&mut app, move |d| {
        d.route = Some(Route::Reader(fatiha_resume));
    });
    app.wait_for("text:Picked up where you left off")?;
    app.press("role:button[Start over]")?;
    app.wait_for_gone("text:Picked up where you left off", Duration::from_secs(5))?;

    // --- E2 / E4: Search page ---
    send_drive(&mut app, |d| d.route = Some(Route::Search));
    app.wait_for("text:Search")?;

    // --- I2 / I3 / I8 / F4 / J9: Sign in with TOTP pending_login -> device register + sync ---
    REQUIRE_TOTP.store(true, Ordering::SeqCst);
    send_drive(&mut app, |d| d.sign_in_totp = true);
    app.wait_for("text:auth-phase:pending-totp")?;
    send_drive(&mut app, |d| d.route = Some(Route::Totp));
    app.run_for(Duration::from_millis(50))?;
    send_drive(&mut app, |d| d.submit_totp = true);
    app.wait_for("text:auth-phase:signed-in")?;
    app.wait_until(
        "device registered and sync ran",
        Duration::from_secs(5),
        |_| {
            let reqs = sent();
            reqs.iter().any(|r| path(r) == "/device/v1/register")
                && reqs.iter().any(|r| path(r).ends_with("/sync"))
        },
    )?;

    // Verify os_major was included in device registration (I8).
    let reg = sent()
        .into_iter()
        .find(|r| path(r) == "/device/v1/register")
        .expect("register request");
    assert_eq!(body(&reg)["os_major"], json!(15));

    // --- F1 / F3 / F4: Write bookmark + reading place -> sync pushes ---
    send_drive(&mut app, |d| d.write_note = true);
    app.run_for(Duration::from_secs(3))?;

    // --- G3 / G4 / G5 / G6 / G7 / F2: Yours hub (insights, goals, notes, cards, reminders) ---
    send_drive(&mut app, |d| {
        d.route = Some(Route::Yours);
        d.fetch_insights = true;
    });
    app.wait_for("text:Your cards")?;
    app.wait_for("text:Add card")?;
    app.wait_until("personal insights fetched", Duration::from_secs(5), |_| {
        sent()
            .iter()
            .any(|r| path(r) == "/user/analytics/v1/summary")
    })?;
    app.wait_until("goal reminder loaded", Duration::from_secs(5), |_| {
        sent()
            .iter()
            .any(|r| path(r) == "/notification/v1/reminder/get")
    })?;

    // --- I3 / I4 / I6 / I7 / I9 / I13: Account page ---
    send_drive(&mut app, |d| d.route = Some(Route::Account));
    app.wait_until(
        "account endpoints fetched (devices, sessions, identities, reauth)",
        Duration::from_secs(5),
        |_| {
            let reqs = sent();
            reqs.iter().any(|r| path(r) == "/device/v1/list")
                && reqs.iter().any(|r| path(r) == "/auth/v1/sessions/list")
                && reqs.iter().any(|r| path(r) == "/user/v1/identities")
                && reqs.iter().any(|r| path(r) == "/auth/v1/reauth/status")
        },
    )?;
    app.wait_for("text:Parity Reader")?;
    app.wait_for("text:Google")?;
    // Connected accounts unlink confirm flow (I4): phones ask in the
    // system alert, desktops turn the row's buttons into Confirm / Cancel.
    app.answer_dialogs_myself();
    app.press("role:button[Unlink]")?;
    app.run_for(Duration::from_millis(50))?;
    if app.pending_dialog().is_some() {
        app.answer_dialog(DialogAnswer::Press("Unlink".into()))?;
    } else {
        app.press("role:button[Confirm unlink]")?;
    }
    app.wait_until("identity unlinked", Duration::from_secs(5), |_| {
        sent()
            .iter()
            .any(|r| path(r) == "/user/v1/identities/unlink")
    })?;

    // --- I10: Appeal route ---
    let valid_token = "a".repeat(64);
    send_drive(&mut app, move |d| {
        d.route = Some(Route::Appeal(Some(valid_token)));
    });
    app.wait_for("text:Your statement")?;

    // --- I11: Report content endpoint ---
    send_drive(&mut app, |d| d.send_report = true);
    app.wait_until("report submitted", Duration::from_secs(5), |_| {
        sent().iter().any(|r| path(r) == "/report/v1/submit")
    })?;

    // --- I12: Newsletter confirm route ---
    send_drive(&mut app, |d| {
        d.route = Some(Route::NewsletterConfirm {
            email: "parity@example.com".into(),
            token: "confirm-tok-1".into(),
        });
    });
    app.wait_until("newsletter confirmed", Duration::from_secs(5), |_| {
        sent().iter().any(|r| path(r) == "/newsletter/v1/confirm")
    })?;

    Ok(())
}

#[test]
fn report_screen_validates_and_submits() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("report");
    let mut app = start_headless(desktop_config("report", false))?;
    app.wait_for("text:auth-phase:signed-out")?;
    send_drive(&mut app, |d| d.sign_in_totp = true);
    app.wait_for("text:auth-phase:signed-in")?;

    send_drive(&mut app, |d| d.route = Some(Route::Report));
    app.wait_for("text:Tell us what is wrong. You do not need an account.")?;

    let submit = "role:button[Send report]";
    app.press(submit)?;
    app.wait_for("text:Enter a valid item ID.")?;
    assert!(
        !sent().iter().any(|r| path(r) == "/report/v1/submit"),
        "an invalid target must not reach the server"
    );

    app.type_text("label:Item ID", "123")?;
    app.press(submit)?;
    app.wait_for("text:Thanks. Your report was received.")?;

    let requests = sent();
    let reports = requests
        .iter()
        .filter(|r| path(r) == "/report/v1/submit")
        .collect::<Vec<_>>();
    assert_eq!(reports.len(), 1, "one submit, one request");
    let submitted = body(reports[0]);
    assert_eq!(submitted["target_id"], json!("123"));
    assert_eq!(submitted["target_kind"], json!("post"));
    assert_eq!(submitted["reason"], json!("spam"));
    Ok(())
}

#[test]
fn pin_verse_shows_in_the_pins_drawer_and_removes() -> Result<(), String> {
    let _suite = suite();
    let _dir = TestDir::new("pins");
    let mut app = start_headless(desktop_config("pins", false))?;

    // C9: the verse row's pin button is device-local, no sign-in.
    let fatiha = ReaderLink::new(ReaderTarget::arabic(ReaderScope::Surah(1)));
    send_drive(&mut app, move |d| d.route = Some(Route::Reader(fatiha)));
    app.wait_for("text:Al-Fatihah")?;
    let pin = "label:1:1 >> label:Pin verse";
    app.wait_for(pin)?;
    app.press(pin)?;

    // The drawer's trigger appears only above zero, and its count reads 1.
    app.wait_for("label:Pinned verses")?;
    app.wait_for("label:Pinned verses (1)")?;

    // The drawer shows the title, the pinned 1:1 row and its remove action.
    app.press("label:Pinned verses")?;
    app.wait_for("text:Pinned verses")?;
    app.wait_for("text:1:1")?;
    app.wait_for("label:Remove pin")?;

    // Remove it from the drawer: the row goes, then the trigger with it.
    app.press("label:Remove pin")?;
    app.wait_for_gone("label:Remove pin", Duration::from_secs(5))?;
    app.press_key("Escape")?;
    app.wait_for_gone("text:Pinned verses", Duration::from_secs(5))?;
    app.wait_for_gone("label:Pinned verses", Duration::from_secs(5))?;
    Ok(())
}
