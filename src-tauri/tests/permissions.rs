//! Matriz de permisos: cada comando, con las cuatro formas de llamarlo.
//!
//! Se llama a la app real, con sus comandos, sobre una copia de los mismos datos.

use std::{collections::BTreeSet, path::Path};

use chrono::{TimeZone, Utc};
use control_horario_lib::{
    clock::FakeClock,
    commands,
    domain::{auth::new_recovery_code, months},
    state::AppState,
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

const ADMIN_PIN: &str = "482913";
const ANA_PIN: &str = "7391";
const BERTO_PIN: &str = "8264";
/// Texto que solo está en los datos de Berto.
const BERTO_SECRET: &str = "asunto-privado-de-berto";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Caller {
    Nobody,
    /// Ana, sobre lo suyo.
    Own,
    /// Ana, con los identificadores de Berto.
    Other,
    /// El administrador, sobre lo de Ana.
    Admin,
}
use Caller::{Admin, Nobody, Other, Own};

/// Resultado esperado con Nobody, Own, Other y Admin.
type Expected = [&'static str; 4];
const PUBLIC: Expected = ["ok"; 4];
const NEVER: Expected = ["wrong_credentials"; 4];
/// No recibe identificadores: si se le envía uno ajeno, lo ignora.
const PERSONAL: Expected = ["unauthenticated", "ok", "ok", "ok"];
/// Recibe el identificador de algo que tiene dueño.
const OWNED: Expected = ["unauthenticated", "ok", "not_found", "ok"];
const ONLY_ADMIN: Expected = ["unauthenticated", "forbidden", "forbidden", "ok"];

/// Lo que tiene cada persona en los datos de prueba.
struct Person {
    code: u8,
    user: String,
    entry: String,
    correction: String,
    absence: String,
    overtime: String,
    shift: String,
    /// Huella de su resumen de noviembre.
    month: String,
}

struct Case<'a> {
    caller: Caller,
    /// De quién son los identificadores que se envían.
    target: &'a Person,
    public_holiday: &'a str,
}

type Args = fn(&Case) -> Value;

/// Un comando nuevo tiene que aparecer aquí o la prueba falla.
const MATRIX: &[(&str, Args, Expected)] = &[
    ("app_status", |_| json!({}), PUBLIC),
    ("new_recovery_code", |_| json!({}), PUBLIC),
    (
        "setup_first_admin",
        |_| {
            json!({ "setup": { "company_name": "E", "company_tax_id": "B0",
        "full_name": "Intruso", "pin": "192837", "recovery_code": new_recovery_code() } })
        },
        ["conflict"; 4],
    ),
    ("lookup_code", |c| json!({ "code": c.target.code }), PUBLIC),
    (
        "login",
        |c| json!({ "code": c.target.code, "pin": ANA_PIN, "kind": "app" }),
        ["ok", "ok", "wrong_credentials", "ok"],
    ),
    ("logout", |_| json!({}), PUBLIC),
    (
        "check_recovery",
        |_| json!({ "code": 1, "recoveryCode": "AAAA-BBBB-CCCC-DDDD", "newPin": "192837" }),
        NEVER,
    ),
    (
        "recover_admin",
        |_| {
            json!({ "code": 1, "recoveryCode": "AAAA-BBBB-CCCC-DDDD", "newPin": "192837",
        "nextCode": "AAAA-BBBB-CCCC-DDDD" })
        },
        NEVER,
    ),
    (
        "close_app",
        |c| {
            if c.caller == Admin {
                json!({ "code": 1, "pin": ADMIN_PIN })
            } else {
                json!({ "code": 2, "pin": ANA_PIN })
            }
        },
        ["forbidden", "forbidden", "forbidden", "ok"],
    ),
    // Sin ventana que cerrar de verdad: aquí solo se comprueba que cualquiera puede pedirlo.
    ("request_close", |_| json!({}), PUBLIC),
    ("my_session", |_| json!({}), PERSONAL),
    (
        "punch",
        |_| json!({ "action": "in", "clientId": "3f1c1f0e-6a55-4a53-9f0c-0d5f4c1b2a39" }),
        PERSONAL,
    ),
    ("clock_state", |_| json!({}), PERSONAL),
    ("my_months_to_review", |_| json!({}), PERSONAL),
    (
        "change_own_pin",
        |c| {
            if c.caller == Admin {
                json!({ "currentPin": ADMIN_PIN, "newPin": "192837" })
            } else {
                json!({ "currentPin": ANA_PIN, "newPin": "1928" })
            }
        },
        PERSONAL,
    ),
    (
        "my_entries",
        |_| json!({ "from": "2026-01-01", "to": "2026-12-31" }),
        PERSONAL,
    ),
    (
        "request_correction",
        |_| {
            json!({ "correction": { "work_date": "2026-12-18", "clock_in": "2026-12-18T09:00",
        "clock_out": "2026-12-18T10:00", "break_minutes": 0, "reason": "Olvido" } })
        },
        PERSONAL,
    ),
    ("my_corrections", |_| json!({}), PERSONAL),
    ("my_absences", |_| json!({ "year": 2027 }), PERSONAL),
    (
        "request_absence",
        |_| json!({ "absence": absence() }),
        PERSONAL,
    ),
    (
        "cancel_absence",
        |c| json!({ "groupId": c.target.absence }),
        OWNED,
    ),
    ("my_overtime", |_| json!({}), PERSONAL),
    (
        "request_overtime",
        |_| json!({ "hours": hours() }),
        PERSONAL,
    ),
    (
        "my_shifts",
        |_| json!({ "from": "2026-01-01", "to": "2027-12-31" }),
        PERSONAL,
    ),
    ("my_month", |_| json!({ "month": "2026-11" }), PERSONAL),
    (
        "review_my_month",
        |c| {
            json!({ "answer": { "month": "2026-11", "fingerprint": c.target.month, "agree": true,
        "comment": "" } })
        },
        // Con la huella de otra persona no se firma nada, tampoco siendo administrador.
        ["unauthenticated", "ok", "conflict", "conflict"],
    ),
    ("my_work_record", |_| json!({ "year": 2026 }), PERSONAL),
    // Aquí no hay ventana, así que los diálogos responden como si se cancelaran.
    (
        "export_my_work_record",
        |_| json!({ "year": 2026 }),
        PERSONAL,
    ),
    (
        "save_export",
        |_| json!({ "bytes": b"%PDF-1.7", "suggestedName": "a.pdf" }),
        PERSONAL,
    ),
    ("list_users", |_| json!({}), ONLY_ADMIN),
    (
        "create_user",
        |_| json!({ "user": { "full_name": "Eva", "role": "employee", "pin": "5028" } }),
        ONLY_ADMIN,
    ),
    (
        "update_user",
        |_| {
            json!({ "settings": { "full_name": "Otra", "vacation_days_year": 60, "flexible_hours": true,
        "weekly_hours": 10, "daily_hours": 2, "overtime_enabled": true } })
        },
        ONLY_ADMIN,
    ),
    (
        "set_user_active",
        |_| json!({ "active": false }),
        ONLY_ADMIN,
    ),
    (
        "set_user_role",
        |_| json!({ "role": "admin", "pin": "192837" }),
        ONLY_ADMIN,
    ),
    ("set_user_pin", |_| json!({ "pin": "1928" }), ONLY_ADMIN),
    ("pending_corrections", |_| json!({}), ONLY_ADMIN),
    (
        "review_correction",
        |c| json!({ "id": c.target.correction, "decision": "aprobado", "note": "" }),
        ONLY_ADMIN,
    ),
    ("list_entries", |_| json!({}), ONLY_ADMIN),
    (
        "edit_entry",
        |c| {
            json!({ "id": c.target.entry, "edit": { "clock_in": "2026-12-21T09:00",
        "clock_out": "2026-12-21T10:00", "break_minutes": 0, "reason": "Olvido" } })
        },
        ONLY_ADMIN,
    ),
    ("user_absences", |_| json!({ "year": 2027 }), ONLY_ADMIN),
    (
        "team_absences",
        |_| json!({ "from": "2026-01-01", "to": "2027-12-31" }),
        ONLY_ADMIN,
    ),
    ("pending_absences", |_| json!({}), ONLY_ADMIN),
    (
        "register_absence",
        |_| json!({ "absence": absence() }),
        ONLY_ADMIN,
    ),
    (
        "review_absence",
        |c| json!({ "groupId": c.target.absence, "decision": "aprobado" }),
        ONLY_ADMIN,
    ),
    (
        "add_public_holiday",
        |_| json!({ "date": "2027-01-06", "name": "Reyes" }),
        ONLY_ADMIN,
    ),
    (
        "remove_public_holiday",
        |c| json!({ "id": c.public_holiday }),
        ONLY_ADMIN,
    ),
    ("pending_overtime", |_| json!({}), ONLY_ADMIN),
    (
        "review_overtime",
        |c| json!({ "id": c.target.overtime, "decision": "aprobado" }),
        ONLY_ADMIN,
    ),
    (
        "register_overtime",
        |_| json!({ "kind": "extra", "hours": hours() }),
        ONLY_ADMIN,
    ),
    ("weekly_excess", |_| json!({}), ONLY_ADMIN),
    (
        "list_shifts",
        |_| json!({ "from": "2026-01-01", "to": "2027-12-31" }),
        ONLY_ADMIN,
    ),
    (
        "save_shift",
        |c| json!({ "id": c.target.shift, "shift": shift(&c.target.user, "13:00", "") }),
        ONLY_ADMIN,
    ),
    (
        "delete_shift",
        |c| json!({ "id": c.target.shift }),
        ONLY_ADMIN,
    ),
    (
        "copy_week",
        |_| json!({ "weekStart": "2026-12-28" }),
        ONLY_ADMIN,
    ),
    (
        "publish_week",
        |_| json!({ "weekStart": "2026-12-21" }),
        ONLY_ADMIN,
    ),
    (
        "week_adherence",
        |_| json!({ "weekStart": "2026-12-21" }),
        ONLY_ADMIN,
    ),
    ("load_month", |_| json!({ "month": "2026-11" }), ONLY_ADMIN),
    (
        "months_overview",
        |_| json!({ "month": "2026-11" }),
        ONLY_ADMIN,
    ),
    (
        "answer_month",
        |_| json!({ "month": "2026-10", "comment": "Revisado" }),
        ONLY_ADMIN,
    ),
    ("audit_page", |_| json!({ "page": 0 }), ONLY_ADMIN),
    ("verify_records", |_| json!({}), ONLY_ADMIN),
    (
        "load_report",
        |_| json!({ "from": "2026-01-01", "to": "2026-12-31" }),
        ONLY_ADMIN,
    ),
    ("load_work_record", |_| json!({ "year": 2026 }), ONLY_ADMIN),
    (
        "export_report",
        |_| json!({ "from": "2026-01-01", "to": "2026-12-31", "format": "csv" }),
        ONLY_ADMIN,
    ),
    (
        "export_work_record",
        |_| json!({ "year": 2026 }),
        ONLY_ADMIN,
    ),
    ("back_up_now", |_| json!({}), ONLY_ADMIN),
    ("export_everything", |_| json!({}), ONLY_ADMIN),
    ("backup_status", |_| json!({}), ONLY_ADMIN),
    ("choose_backup_folder", |_| json!({}), ONLY_ADMIN),
    ("list_backups", |_| json!({}), ONLY_ADMIN),
    ("choose_backup", |_| json!({}), ONLY_ADMIN),
    (
        "restore_backup",
        |_| json!({ "code": 1, "pin": ADMIN_PIN }),
        // Al administrador le falta elegir antes una copia.
        ["unauthenticated", "forbidden", "forbidden", "invalid"],
    ),
    ("autostart_enabled", |_| json!({}), ONLY_ADMIN),
    ("set_autostart", |_| json!({ "enabled": true }), ONLY_ADMIN),
    ("team_status", |_| json!({}), ONLY_ADMIN),
    ("clock_alerts", |_| json!({}), ONLY_ADMIN),
    ("attention", |_| json!({}), ONLY_ADMIN),
];

fn absence() -> Value {
    json!({ "type": "vacaciones", "start": "2027-03-01", "end": "2027-03-02", "start_half": "none",
        "end_half": "none", "note": "", "include_non_working": false })
}

fn hours() -> Value {
    json!({ "work_date": "2026-12-21", "minutes": 30, "note": "" })
}

fn shift(user: &str, end: &str, notes: &str) -> Value {
    json!({ "user_id": user, "shift_date": "2026-12-23", "start_time": "09:00", "end_time": end,
        "break_minutes": 0, "location": "", "notes": notes, "status": "published" })
}

struct App {
    window: WebviewWindow<MockRuntime>,
    _app: tauri::App<MockRuntime>,
}

impl App {
    fn open(db: &Path, day: u32, hour: u32) -> Self {
        let clock = FakeClock::new(Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap());
        let app = mock_builder()
            .manage(AppState::open(db, Box::new(clock)))
            .invoke_handler(commands::dispatch())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self { window, _app: app }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, Value> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        get_ipc_response(&self.window, request).map(|body| body.deserialize().unwrap())
    }

    fn run(&self, command: &str, args: Value) -> Value {
        self.call(command, args)
            .unwrap_or_else(|error| panic!("{command}: {error}"))
    }

    fn login(&self, code: u8, pin: &str) {
        self.run("login", json!({ "code": code, "pin": pin, "kind": "app" }));
    }
}

/// Ana y Berto con una jornada cerrada, solicitudes pendientes y un turno cada uno.
fn prepare(db: &Path) {
    let app = App::open(db, 21, 8);
    let recovery = app.run("new_recovery_code", json!({}));
    app.run(
        "setup_first_admin",
        json!({ "setup": { "company_name": "E", "company_tax_id": "B0", "full_name": "Admin",
            "pin": ADMIN_PIN, "recovery_code": recovery } }),
    );
    for (code, name, pin, note) in [
        (2, "Ana", ANA_PIN, "nota de Ana"),
        (3, "Berto", BERTO_PIN, BERTO_SECRET),
    ] {
        app.login(1, ADMIN_PIN);
        let user = json!({ "full_name": name, "role": "employee", "pin": pin });
        let user = app.run("create_user", json!({ "user": user }));
        let user = user["id"].as_str().unwrap();
        app.run(
            "save_shift",
            json!({ "id": null, "shift": shift(user, "12:00", note) }),
        );
        app.login(code, pin);
        for (action, id) in [("in", 1), ("out", 2)] {
            let id = format!("3f1c1f0e-6a55-4a53-9f0c-0000000000{code}{id}");
            app.run("punch", json!({ "action": action, "clientId": id }));
        }
        let mut request = absence();
        request["start"] = json!("2027-02-01");
        request["end"] = json!("2027-02-02");
        request["note"] = json!(note);
        app.run("request_absence", json!({ "absence": request }));
        let mut extra = hours();
        extra["note"] = json!(note);
        app.run("request_overtime", json!({ "hours": extra }));
        app.run(
            "request_correction",
            json!({ "correction": { "work_date": "2026-12-17", "clock_in": "2026-12-17T09:00",
                "clock_out": "2026-12-17T10:00", "break_minutes": 0, "reason": note } }),
        );
    }
    app.login(1, ADMIN_PIN);
    app.run(
        "add_public_holiday",
        json!({ "date": "2026-12-25", "name": "Navidad" }),
    );
}

/// Una jornada en octubre, con la que no está conforme, y otra en noviembre sin revisar.
fn past_months(db: &Connection, user: &str, note: &str) {
    for day in ["2026-10-05", "2026-11-05"] {
        db.execute(
            "insert into clock_entries (id, user_id, work_date, clock_in, clock_out, total_minutes,
               status, source, created_at, updated_at)
             values (?1 || ?2, ?1, ?2, ?2 || 'T08:00:00.000Z', ?2 || 'T09:00:00.000Z', 60, 'off',
               'kiosk', ?2, ?2)",
            [user, day],
        )
        .unwrap();
    }
    db.execute(
        "insert into month_reviews (id, user_id, month, kind, comment, fingerprint, created_by,
           created_at)
         values (?1, ?1, '2026-10', 'no_conforme', ?2, ?3, ?1, '2026-11-01T08:00:00.000Z')",
        [user, note, &fingerprint(db, user, "2026-10")],
    )
    .unwrap();
}

fn fingerprint(db: &Connection, user: &str, month: &str) -> String {
    let clock = FakeClock::new(Utc.with_ymd_and_hms(2026, 12, 22, 9, 0, 0).unwrap());
    months::load_month(db, &clock, user, month)
        .unwrap()
        .fingerprint
}

fn text(db: &Connection, query: &str, value: &str) -> String {
    db.query_row(query, [value], |row| row.get(0)).unwrap()
}

fn person(db: &Connection, code: u8, name: &str) -> Person {
    let user = text(db, "select id from profiles where full_name = ?1", name);
    let id = |table: &str| {
        text(
            db,
            &format!("select id from {table} where user_id = ?1"),
            &user,
        )
    };
    Person {
        code,
        entry: text(
            db,
            "select id from clock_entries where user_id = ?1 and work_date = '2026-12-21'",
            &user,
        ),
        month: fingerprint(db, &user, "2026-11"),
        correction: id("correction_requests"),
        absence: text(
            db,
            "select group_id from holidays where user_id = ?1 limit 1",
            &user,
        ),
        overtime: id("overtime_records"),
        shift: id("shifts"),
        user,
    }
}

/// Todo lo guardado sobre una persona, salvo los intentos de PIN.
fn belongings(db: &Connection, user: &str) -> Vec<String> {
    let mut all = Vec::new();
    for (table, owner) in [
        ("profiles", "id"),
        ("clock_entries", "user_id"),
        ("punch_events", "user_id"),
        ("holidays", "user_id"),
        ("correction_requests", "user_id"),
        ("overtime_records", "user_id"),
        ("shifts", "user_id"),
        ("month_reviews", "user_id"),
    ] {
        let mut statement = db
            .prepare(&format!(
                "select * from {table} where {owner} = ?1 order by 1"
            ))
            .unwrap();
        let columns: Vec<String> = statement.column_names().map(Into::into).collect();
        let mut rows = statement.query([user]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for (i, column) in columns.iter().enumerate() {
                if !matches!(column.as_str(), "failed_attempts" | "updated_at") {
                    let value: rusqlite::types::Value = row.get(i).unwrap();
                    all.push(format!("{table}.{column}={value:?}"));
                }
            }
        }
    }
    all
}

#[test]
fn every_command_is_in_the_matrix() {
    let declared: BTreeSet<_> = commands::names().collect();
    let covered: BTreeSet<_> = MATRIX.iter().map(|(name, ..)| *name).collect();
    assert_eq!(declared, covered);
    assert_eq!(MATRIX.len(), covered.len(), "comando repetido");
}

#[test]
fn each_caller_gets_only_what_belongs_to_them() {
    let dir = tempfile::TempDir::new().unwrap();
    let original = dir.path().join("original.db");
    prepare(&original);
    let base = Connection::open(&original).unwrap();
    for (name, note) in [("Ana", "nota de Ana"), ("Berto", BERTO_SECRET)] {
        let user = text(&base, "select id from profiles where full_name = ?1", name);
        past_months(&base, &user, note);
    }
    let (ana, berto) = (person(&base, 2, "Ana"), person(&base, 3, "Berto"));
    let public_holiday = text(
        &base,
        "select id from holidays where holiday_date = ?1",
        "2026-12-25",
    );
    let untouched = belongings(&base, &berto.user);
    assert!(
        untouched
            .iter()
            .filter(|v| v.contains(BERTO_SECRET))
            .count()
            >= 5
    );

    let mut wrong = Vec::new();
    for (index, (command, args, expected)) in MATRIX.iter().enumerate() {
        for (caller, expected) in [Nobody, Own, Other, Admin].into_iter().zip(expected) {
            let copy = dir.path().join(format!("{index}-{caller:?}.db"));
            base.execute("vacuum into ?1", [copy.to_str().unwrap()])
                .unwrap();
            let app = App::open(&copy, 22, 9);
            match caller {
                Nobody => {}
                Own | Other => app.login(2, ANA_PIN),
                Admin => app.login(1, ADMIN_PIN),
            }
            let case = Case {
                caller,
                target: if caller == Other { &berto } else { &ana },
                public_holiday: &public_holiday,
            };
            let mut args = args(&case);
            // Siempre se envía, también a los comandos que no lo esperan.
            args["userId"] = json!(case.target.user);
            let (result, answer) = match app.call(command, args) {
                Ok(answer) => ("ok".to_owned(), answer),
                Err(error) => match error["code"].as_str() {
                    Some(code) => (code.to_owned(), error),
                    None => (format!("error sin código: {error}"), error),
                },
            };
            if result != *expected {
                wrong.push(format!(
                    "{command} / {caller:?}: {result}, no {expected}: {answer}"
                ));
            }
            if caller != Admin {
                let answer = answer.to_string();
                if answer.contains(&berto.user) || answer.contains(BERTO_SECRET) {
                    wrong.push(format!("{command} / {caller:?}: enseña datos de Berto"));
                }
                if belongings(&Connection::open(&copy).unwrap(), &berto.user) != untouched {
                    wrong.push(format!("{command} / {caller:?}: cambia datos de Berto"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
