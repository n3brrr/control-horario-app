//! Ni el registro local ni la auditoría pueden contener un PIN, su huella o el código
//! de recuperación. Vive en su propio proceso porque captura el registro global.

use std::sync::Mutex;

use chrono::{TimeZone, Utc};
use control_horario_lib::{
    clock::FakeClock,
    db,
    domain::{
        Role,
        auth::{self, Setup},
        users::{self, NewUser},
    },
};
use serde_json::Value;

static LOG: Mutex<String> = Mutex::new(String::new());

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        LOG.lock()
            .unwrap()
            .push_str(&format!("{}\n", record.args()));
    }
    fn flush(&self) {}
}

fn contains_secret(value: &Value, secrets: &[String]) -> bool {
    match value {
        Value::String(text) => text.contains("$argon2") || secrets.contains(text),
        Value::Array(items) => items.iter().any(|item| contains_secret(item, secrets)),
        Value::Object(map) => {
            map.contains_key("pin_hash") || map.values().any(|item| contains_secret(item, secrets))
        }
        _ => false,
    }
}

#[test]
fn pins_never_reach_the_log_or_the_audit() {
    log::set_logger(&Capture).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let dir = tempfile::TempDir::new().unwrap();
    let mut db = db::open(&dir.path().join("control-horario.db")).unwrap();
    let clock = FakeClock::new(Utc.with_ymd_and_hms(2026, 12, 22, 8, 0, 0).unwrap());

    let recovery = auth::new_recovery_code();
    let setup = Setup {
        company_name: "E".into(),
        company_tax_id: "B0".into(),
        full_name: "Admin".into(),
        pin: "482913".into(),
        recovery_code: recovery.clone(),
    };
    auth::setup_first_admin(&mut db, &clock, setup).unwrap();
    let admin = auth::login(&mut db, &clock, 1, "482913").unwrap();
    let ana = NewUser {
        full_name: "Ana".into(),
        role: Role::Employee,
        pin: "7391".into(),
    };
    let ana = users::create_user(&mut db, &clock, &admin, ana).unwrap();
    users::set_user_pin(&mut db, &clock, &admin, &ana.id, "8264").unwrap();
    users::set_user_role(&mut db, &clock, &admin, &ana.id, Role::Admin, "918273").unwrap();
    auth::change_own_pin(&mut db, &clock, &admin, "482913", "564738").unwrap();
    for _ in 0..6 {
        auth::login(&mut db, &clock, 2, "102938").unwrap_err();
    }
    let next = auth::new_recovery_code();
    auth::recover_admin(&mut db, &clock, 1, &recovery, "675849", &next).unwrap();
    // Un error interno con el detalle más comprometido posible.
    db.execute_batch("update profiles set pin_hash = 'dañada' where user_code = 1")
        .unwrap();
    auth::login(&mut db, &clock, 1, "675849").unwrap_err();

    let secrets: Vec<String> = [
        "482913", "7391", "8264", "918273", "564738", "102938", "675849", &recovery, &next,
    ]
    .map(Into::into)
    .into();
    let log = LOG.lock().unwrap();
    assert!(
        !log.is_empty(),
        "la prueba debe haber registrado algún error"
    );
    for secret in secrets.iter().map(String::as_str).chain(["$argon2"]) {
        assert!(!log.contains(secret), "{secret} en el registro: {log}");
    }

    let mut statement = db
        .prepare("select coalesce(old_data, 'null'), coalesce(new_data, 'null') from audit_logs")
        .unwrap();
    let rows: Vec<(String, String)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(rows.len() >= 7);
    for data in rows.iter().flat_map(|(old, new)| [old, new]) {
        let value: Value = serde_json::from_str(data).unwrap();
        assert!(!contains_secret(&value, &secrets), "{data}");
    }
}
