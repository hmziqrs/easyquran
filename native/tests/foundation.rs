use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage};

const START: SystemTime = SystemTime::UNIX_EPOCH;

fn app_with(entries: Arc<MemoryStorage>) -> Headless {
    let config = EngineConfig {
        clock: nsh_core::time::Clock::manual(START),
        storage: Some(entries.clone()),
        ..EngineConfig::new(Root::of::<easyquran::foundation::DemoRoot>())
    };
    Headless::start(config).unwrap()
}

fn returning_storage() -> Arc<MemoryStorage> {
    MemoryStorage::new([(
        "app.first_run_done".to_owned(),
        START.elapsed().unwrap().as_millis().to_string(),
    )])
}

fn open_diagnostics(app: &mut Headless) {
    app.press("role:button[Open Diagnostics]").unwrap();
    app.wait_for("text:/Capabilities/").unwrap();
}

#[test]
fn config_migration_roundtrip() {
    let storage = MemoryStorage::new([
        (
            "app.config".to_owned(),
            r#"{"name":"Ada","dark":true}"#.to_owned(),
        ),
        ("app.first_run_done".to_owned(), "1".to_owned()),
    ]);
    let mut app = app_with(storage.clone());
    app.wait_for("text:Foundation and state").unwrap();
    easyquran::foundation::logging::clear_log();
    open_diagnostics(&mut app);

    app.wait_for("text:Ada").unwrap();
    app.wait_for("text:dark").unwrap();
    app.wait_for("text:v1").unwrap();

    app.wait_for("text:app.config").unwrap();
    assert!(
        easyquran::foundation::logging::log_tail(200)
            .iter()
            .any(|line| line.message == "config saved (app.config) for Ada"),
        "the subscription did not log: {:?}",
        easyquran::foundation::logging::log_tail(200)
    );

    let stored = storage
        .entries()
        .get("app.config")
        .expect("config saved")
        .clone();
    assert!(stored.contains(r#""schema_version":1"#), "stored: {stored}");
    assert!(
        stored.contains(r#""display_name":"Ada""#),
        "stored: {stored}"
    );
    assert!(stored.contains(r#""theme":"dark""#), "stored: {stored}");
}

#[test]
fn migrate_maps_schema_zero_fields() {
    let migrated = easyquran::foundation::config::migrate(r#"{"name":"Bo","dark":false}"#).unwrap();
    assert_eq!(migrated.schema_version, 1);
    assert_eq!(migrated.display_name, "Bo");
    assert_eq!(migrated.theme, "system");
    assert!(migrated.telemetry_enabled);
}

#[test]
fn event_bus_ordering() {
    let mut app = app_with(returning_storage());
    app.wait_for("text:Foundation and state").unwrap();
    open_diagnostics(&mut app);

    app.press("role:button[Publish test events]").unwrap();
    app.wait_for("text:first").unwrap();

    let texts = app.screen().texts();
    let at = |needle: &str| {
        texts
            .iter()
            .position(|text| *text == needle)
            .unwrap_or_else(|| panic!("{needle} not on screen: {texts:?}"))
    };
    let (first, second, third) = (at("first"), at("second"), at("third"));
    assert!(first < second && second < third, "order: {texts:?}");
}

#[test]
fn task_manager_cancel() {
    let mut app = app_with(returning_storage());
    app.wait_for("text:Foundation and state").unwrap();
    open_diagnostics(&mut app);

    app.press("role:button[Start sample task]").unwrap();
    app.wait_for("text:/running/").unwrap();

    app.press("role:button[Cancel]").unwrap();
    app.wait_for("text:/cancelled/").unwrap();

    app.run_for(Duration::from_secs(6)).unwrap();
    let done_rows = app.screen().count("text:/#[0-9]+ (done|running)/").unwrap();
    assert_eq!(done_rows, 0, "task finished despite cancel");
    let cancelled_rows = app.screen().count("text:/#[0-9]+ cancelled/").unwrap();
    assert!(cancelled_rows >= 1, "no cancelled row on screen");
}

#[test]
fn task_manager_runs_to_done_and_drains() {
    let mut app = app_with(returning_storage());
    app.wait_for("text:Foundation and state").unwrap();
    open_diagnostics(&mut app);

    app.press("role:button[Start sample task]").unwrap();
    app.run_for(Duration::from_secs(6)).unwrap();
    app.wait_for("text:done sample").unwrap();

    app.press("role:button[Start sample task]").unwrap();
    app.press("role:button[Start sample task]").unwrap();
    app.press("role:button[Cancel all]").unwrap();
    app.run_for(Duration::from_secs(6)).unwrap();
    let running = app.screen().count("text:/#[0-9]+ running/").unwrap();
    assert_eq!(running, 0, "drain left a task running");
    let cancelled = app.screen().count("text:/#[0-9]+ cancelled/").unwrap();
    assert!(cancelled >= 2, "drain did not cancel both: {cancelled}");
}

#[test]
fn first_run_once_only() {
    let storage = MemoryStorage::new([]);
    let mut app = app_with(storage.clone());
    app.wait_for("text:Welcome to EasyQuran").unwrap();

    app.type_text("id:first-run-name", "Bo").unwrap();
    app.press("role:button[Get started]").unwrap();
    app.wait_for("text:Foundation and state").unwrap();

    let stored = storage.entries();
    let marker = stored
        .get("app.first_run_done")
        .expect("first-run marker saved");
    assert!(marker.starts_with("first-run-"), "marker: {marker}");
    let config = stored.get("app.config").expect("config saved").clone();
    assert!(
        config.contains(r#""display_name":"Bo""#),
        "stored: {config}"
    );

    let mut again = app_with(storage.clone());
    again.wait_for("text:Foundation and state").unwrap();
    assert!(
        !again.screen().shows("Welcome to EasyQuran"),
        "first-run came back"
    );
}

#[test]
fn error_surface_shows_and_dismisses() {
    let mut app = app_with(returning_storage());
    app.wait_for("text:Foundation and state").unwrap();
    open_diagnostics(&mut app);

    app.press("role:button[Send test error]").unwrap();
    app.wait_for("text:Test error from Diagnostics. Dismiss it when read.")
        .unwrap();
    app.wait_for("text:/raised to verify the central surface/")
        .unwrap();

    app.press("role:button[Dismiss]").unwrap();
    app.wait_for_gone(
        "text:/raised to verify the central surface/",
        Duration::from_secs(2),
    )
    .unwrap();

    let recorded = easyquran::services::monitoring::sink().errors();
    assert_eq!(recorded.len(), 1, "monitoring saw the raise: {recorded:?}");
    assert_eq!(recorded[0].error.code, "diagnostic");
}
