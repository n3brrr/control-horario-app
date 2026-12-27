use std::sync::Arc;

use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

use super::*;
use crate::{clock::FakeClock, error::ErrorCode, testkit::madrid};

/// Dirección interna de la app: Tauri rechaza los comandos de cualquier otra.
const APP_URL: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

const SOURCES: &[&str] = &[
    include_str!("mod.rs"),
    include_str!("absences.rs"),
    include_str!("alerts.rs"),
    include_str!("audit.rs"),
    include_str!("auth.rs"),
    include_str!("backup.rs"),
    include_str!("corrections.rs"),
    include_str!("device.rs"),
    include_str!("months.rs"),
    include_str!("overtime.rs"),
    include_str!("punch.rs"),
    include_str!("reports.rs"),
    include_str!("shifts.rs"),
    include_str!("users.rs"),
];

/// La app real, con sus comandos y permisos, sin abrir una ventana.
struct TestWindow {
    _dir: tempfile::TempDir,
    _app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    clock: Arc<FakeClock>,
}

impl TestWindow {
    fn new() -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        let clock = Arc::new(FakeClock::new(madrid("2026-12-22 09:00")));
        let state = AppState::open(
            &dir.path().join("control-horario.db"),
            Box::new(clock.clone()),
        );
        let app = mock_builder()
            .manage(state)
            .invoke_handler(dispatch())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self {
            _dir: dir,
            _app: app,
            window,
            clock,
        }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, Value> {
        get_ipc_response(
            &self.window,
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: APP_URL.parse().unwrap(),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            },
        )
        .map(|body| body.deserialize().unwrap())
    }

    fn setup(&self) {
        let setup = json!({ "company_name": "E", "company_tax_id": "B0", "full_name": "Admin", "pin": "482913",
            "recovery_code": self.call("new_recovery_code", json!({})).unwrap() });
        self.call("setup_first_admin", json!({ "setup": setup }))
            .unwrap();
        self.login(1, "482913");
        let ana = json!({ "full_name": "Ana", "role": "employee", "pin": "7391" });
        self.call("create_user", json!({ "user": ana })).unwrap();
    }

    fn login(&self, code: u8, pin: &str) {
        self.login_as(code, pin, "app");
    }

    fn login_as(&self, code: u8, pin: &str, kind: &str) {
        let args = json!({ "code": code, "pin": pin, "kind": kind });
        self.call("login", args).unwrap();
    }
}

fn names_with(access: Access) -> impl Iterator<Item = &'static str> {
    ACCESS
        .iter()
        .filter(move |(_, a)| *a == access)
        .map(|(name, _)| *name)
}

#[test]
fn status_reports_schema_and_pending_setup() {
    let app = TestWindow::new();
    let status = app.call("app_status", json!({})).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        status,
        json!({ "version": version, "schema_version": 2, "needs_setup": true })
    );
    app.setup();
    let status = app.call("app_status", json!({})).unwrap();
    assert_eq!(status["needs_setup"], false);
}

#[test]
fn unopened_database_reports_its_reason() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("control-horario.db");
    std::fs::write(&path, "basura que no es una base de datos").unwrap();
    let state = AppState::open(&path, Box::new(FakeClock::new(madrid("2026-12-22 09:00"))));
    let error = state.with_db(|db| read_status(db)).unwrap_err();
    assert_eq!(error.code, ErrorCode::DatabaseCorrupt);
}

#[test]
fn every_command_declares_its_access() {
    let marker = concat!("#[tauri::", "command");
    let written: usize = SOURCES
        .iter()
        .map(|code| code.matches(marker).count())
        .sum();
    assert_eq!(written, ACCESS.len());
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands"))
        .unwrap()
        .count();
    assert_eq!(files, SOURCES.len() + 1, "falta un archivo en SOURCES");
}

#[test]
fn employee_is_rejected_in_every_admin_command() {
    let app = TestWindow::new();
    app.setup();
    app.login(2, "7391");
    for name in names_with(Access::Admin)
        .chain(names_with(Access::AdminWatch))
        .chain(names_with(Access::Rescue))
    {
        let error = app.call(name, json!({})).unwrap_err();
        assert_eq!(error["code"], "forbidden", "{name}");
    }
    assert!(app.call("clock_state", json!({})).is_ok());
}

#[test]
fn nothing_private_works_without_a_session() {
    let app = TestWindow::new();
    app.setup();
    app.call("logout", json!({})).unwrap();
    for name in names_with(Access::Admin)
        .chain(names_with(Access::AdminWatch))
        .chain(names_with(Access::Rescue))
        .chain(names_with(Access::Personal))
        .chain(names_with(Access::Session))
    {
        let error = app.call(name, json!({})).unwrap_err();
        assert_eq!(error["code"], "unauthenticated", "{name}");
    }
    assert_eq!(
        app.call("no_existe", json!({})).unwrap_err()["code"],
        "internal"
    );
}

#[test]
fn failed_login_closes_the_previous_session() {
    let app = TestWindow::new();
    app.setup();
    let wrong = json!({ "code": 2, "pin": "0000", "kind": "app" });
    assert_eq!(
        app.call("login", wrong).unwrap_err()["code"],
        "wrong_credentials"
    );
    assert_eq!(
        app.call("list_users", json!({})).unwrap_err()["code"],
        "unauthenticated"
    );
}

#[test]
fn a_full_punch_goes_through_the_real_commands() {
    let app = TestWindow::new();
    app.setup();
    app.login(2, "7391");
    let id = crate::domain::new_id();
    // Los datos añadidos por la interfaz se ignoran: ni la hora ni la persona cambian.
    let args = json!({ "action": "in", "clientId": id, "userId": "otro", "occurredAt": "2020-01-01T00:00:00Z" });
    let state = app.call("punch", args).unwrap();
    assert_eq!(state["entry"]["clock_in"], "2026-12-22T08:00:00.000Z");
    assert_eq!(state["entry"]["source"], "app");
    let me = app.call("my_session", json!({})).unwrap();
    assert_eq!(state["entry"]["user_id"], me["profile"]["id"]);
    assert_eq!(app.call("clock_state", json!({})).unwrap(), state);
}

#[test]
fn personal_commands_accept_neither_time_nor_identity() {
    for name in names_with(Access::Public)
        .chain(names_with(Access::Session))
        .chain(names_with(Access::Personal))
    {
        let start = format!("pub fn {name}");
        let code = SOURCES
            .iter()
            .flat_map(|code| code.split(&start).skip(1))
            .find(|code| code.starts_with(['(', '<']))
            .and_then(|code| code.split_once('('))
            .unwrap()
            .1;
        let parameters = code.split_once(") ").map_or(code, |(before, _)| before);
        for forbidden in ["user_id", "actor", "time", "occurred", "date", "now"] {
            assert!(!parameters.contains(forbidden), "{name}: {forbidden}");
        }
    }
}

#[test]
fn kiosk_session_can_only_punch_even_for_an_admin() {
    let app = TestWindow::new();
    app.setup();
    app.login_as(1, "482913", "kiosk");
    for name in names_with(Access::Admin)
        .chain(names_with(Access::AdminWatch))
        .chain(names_with(Access::Rescue))
        .chain(names_with(Access::Personal))
    {
        let error = app.call(name, json!({})).unwrap_err();
        assert_eq!(error["code"], "forbidden", "{name}");
    }
    let args = json!({ "action": "in", "clientId": crate::domain::new_id() });
    assert_eq!(app.call("punch", args).unwrap()["entry"]["source"], "kiosk");
    assert!(app.call("clock_state", json!({})).is_ok());
    assert!(app.call("my_session", json!({})).is_ok());
}

#[test]
fn admin_is_warned_about_a_clock_moved_back() {
    let app = TestWindow::new();
    app.setup();
    app.login(1, "482913");
    assert_eq!(app.call("clock_alerts", json!({})).unwrap(), json!([]));
    let punch = |action: &str| {
        app.call(
            "punch",
            json!({ "action": action, "clientId": crate::domain::new_id() }),
        )
        .unwrap()
    };
    punch("in");
    app.clock.set(madrid("2026-12-22 08:00"));
    punch("out");
    let alerts = app.call("clock_alerts", json!({})).unwrap();
    assert_eq!(alerts.as_array().unwrap().len(), 1);
    assert_eq!(alerts[0]["full_name"], "Admin");
    assert_eq!(alerts[0]["action"], "out");
}

#[test]
fn a_recovery_code_is_not_saved_until_setup_ends() {
    let app = TestWindow::new();
    let first = app.call("new_recovery_code", json!({})).unwrap();
    assert_ne!(first, app.call("new_recovery_code", json!({})).unwrap());
    let status = app.call("app_status", json!({})).unwrap();
    assert_eq!(status["needs_setup"], true);
}

#[test]
fn closing_needs_an_admin_pin_only_when_there_is_an_admin() {
    let app = TestWindow::new();
    let needs_pin = || app.window.state::<AppState>().close_needs_pin();
    assert!(!needs_pin());
    app.setup();
    assert!(needs_pin());
    for (code, pin, error) in [(2, "7391", "forbidden"), (1, "000000", "wrong_credentials")] {
        let args = json!({ "code": code, "pin": pin });
        assert_eq!(app.call("close_app", args).unwrap_err()["code"], error);
    }
    app.call("close_app", json!({ "code": 1, "pin": "482913" }))
        .unwrap();
}

#[test]
fn an_admin_turns_the_automatic_start_on_and_off() {
    let app = TestWindow::new();
    app.setup();
    app.login(1, "482913");
    let changes = || {
        let page = app.call("audit_page", json!({ "page": 0 })).unwrap();
        let entries = page["entries"].as_array().unwrap().clone();
        let is_change = |entry: &&Value| entry["table_name"] == "settings";
        entries
            .iter()
            .filter(is_change)
            .cloned()
            .collect::<Vec<_>>()
    };
    let before = changes().len();
    assert_eq!(app.call("autostart_enabled", json!({})).unwrap(), false);
    // Repetirlo no es un cambio, así que solo se audita una vez.
    for _ in 0..2 {
        app.call("set_autostart", json!({ "enabled": true }))
            .unwrap();
        assert_eq!(app.call("autostart_enabled", json!({})).unwrap(), true);
        assert_eq!(changes().len(), before + 1);
    }
    assert_eq!(changes()[0]["actor_name"], "Admin");
    assert_eq!(changes()[0]["old_data"], r#"{"autostart":false}"#);
    assert_eq!(changes()[0]["new_data"], r#"{"autostart":true}"#);
    app.call("set_autostart", json!({ "enabled": false }))
        .unwrap();
    assert_eq!(app.call("autostart_enabled", json!({})).unwrap(), false);
    assert_eq!(changes().len(), before + 2);
}

/// El sistema no deja cambiar el arranque automático.
struct BrokenAutostart;

impl crate::autostart::Autostart for BrokenAutostart {
    fn enabled(&self) -> Result<bool, AppError> {
        Ok(false)
    }
    fn set(&self, _: bool) -> Result<(), AppError> {
        Err(crate::autostart::failed("sin permiso"))
    }
}

#[test]
fn a_failed_automatic_start_is_not_audited() {
    let mut app = crate::testkit::TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let error = crate::autostart::change(&mut app.db, &app.clock, &admin, &BrokenAutostart, true)
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::File);
    assert_eq!(app.count("audit_logs"), 0);
}

#[test]
fn a_broken_database_does_not_trap_the_user() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("control-horario.db");
    std::fs::write(&path, "basura que no es una base de datos").unwrap();
    let state = AppState::open(&path, Box::new(FakeClock::new(madrid("2026-12-22 09:00"))));
    assert!(!state.close_needs_pin());
}

#[test]
fn watching_the_team_does_not_renew_the_session() {
    let app = TestWindow::new();
    app.setup();
    app.login(1, "482913");
    for _ in 0..19 {
        app.clock.advance(std::time::Duration::from_secs(15));
        for name in names_with(Access::AdminWatch) {
            assert!(app.call(name, json!({})).is_ok(), "{name}");
        }
    }
    app.clock.advance(std::time::Duration::from_secs(15));
    let error = app.call("team_status", json!({})).unwrap_err();
    assert_eq!(error["code"], "unauthenticated");
}

#[test]
fn employee_gets_only_own_report() {
    let app = TestWindow::new();
    app.setup();
    let punch = |action: &str| {
        let id = crate::domain::new_id();
        app.call("punch", json!({ "action": action, "clientId": id }))
            .unwrap()
    };
    punch("in");
    let admin = app.call("my_session", json!({})).unwrap()["profile"]["id"].clone();
    app.login(2, "7391");
    punch("in");
    let args = json!({ "year": 2026, "userId": admin });
    let record = app.call("my_work_record", args.clone()).unwrap();
    assert_eq!(record["content"]["employee"], "Ana");
    assert_eq!(record["content"]["days"].as_array().unwrap().len(), 1);
    assert_ne!(record["content"]["days"][0]["entry"]["user_id"], admin);
    let range = json!({ "from": "2026-01-01", "to": "2026-12-31" });
    for (name, args) in [("load_work_record", args), ("load_report", range)] {
        let error = app.call(name, args).unwrap_err();
        assert_eq!(error["code"], "forbidden", "{name}");
    }
}

#[test]
fn the_interface_can_only_save_pdf_files() {
    let app = TestWindow::new();
    app.setup();
    for (bytes, name) in [("MZ", "a.pdf"), ("%PDF-1.7", "a.exe")] {
        let args = json!({ "bytes": bytes.as_bytes(), "suggestedName": name });
        assert_eq!(
            app.call("save_export", args).unwrap_err()["code"],
            "invalid"
        );
    }
}

#[test]
fn my_entries_only_returns_own_days_in_range() {
    let app = TestWindow::new();
    app.setup();
    let punch = |action: &str| {
        let id = crate::domain::new_id();
        app.call("punch", json!({ "action": action, "clientId": id }))
            .unwrap()
    };
    punch("in");
    app.login(2, "7391");
    punch("in");
    punch("out");
    let list = |from: &str, to: &str| {
        let days = app.call("my_entries", json!({ "from": from, "to": to }));
        days.unwrap().as_array().unwrap().clone()
    };
    let me = app.call("my_session", json!({})).unwrap();
    let days = list("2026-12-01", "2026-12-31");
    assert_eq!(days.len(), 1);
    assert_eq!(days[0]["user_id"], me["profile"]["id"]);
    assert_eq!(list("2026-12-22", "2026-12-22").len(), 1);
    assert!(list("2026-12-23", "2026-12-31").is_empty());
    assert!(list("2026-12-01", "2026-12-21").is_empty());
}
