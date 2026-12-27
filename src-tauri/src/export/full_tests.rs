use serde_json::Value;

use super::*;
use crate::{
    domain::{
        Role,
        auth::{self, Setup, new_recovery_code},
        users::{NewUser, create_user},
    },
    testkit::TestApp,
};

const RECOVERY_CSV: &str = "recovery_hash;(no se exporta);";

/// Empresa configurada con PIN de verdad y una persona con un nombre peligroso.
fn exported() -> (TestApp, PathBuf) {
    let mut app = TestApp::new();
    let setup = Setup {
        company_name: "Empresa".into(),
        company_tax_id: "B0".into(),
        full_name: "Admin".into(),
        pin: "482913".into(),
        recovery_code: new_recovery_code(),
    };
    auth::setup_first_admin(&mut app.db, &app.clock, setup).unwrap();
    let admin = auth::login(&mut app.db, &app.clock, 1, "482913").unwrap();
    let new = NewUser {
        full_name: "=1+1".into(),
        role: Role::Employee,
        pin: "7391".into(),
    };
    let person = create_user(&mut app.db, &app.clock, &admin, new).unwrap();
    let person = crate::domain::Actor {
        user_id: person.id,
        role: Role::Employee,
    };
    app.day(&person, "2026-12-21 09:00", "2026-12-21 17:00", 30);
    let folder = export(&app.db, &app.clock, app.dir.path()).unwrap();
    (app, folder)
}

fn manifest(folder: &Path) -> Value {
    serde_json::from_slice(&fs::read(folder.join("manifiesto.json")).unwrap()).unwrap()
}

#[test]
fn manifest_matches_files() {
    let (_app, folder) = exported();
    let manifest = manifest(&folder);
    let listed = manifest["archivos"].as_object().unwrap();
    // Todo lo que hay, menos el propio manifiesto.
    assert_eq!(fs::read_dir(&folder).unwrap().count(), listed.len() + 1);
    assert_eq!(listed.len(), 1 + 11);
    for (name, print) in listed {
        let path = folder.join(name);
        assert_eq!(print["bytes"], fs::metadata(&path).unwrap().len());
        assert_eq!(print["sha256"], backup::file_hash(&path).unwrap());
    }
}

#[test]
fn csv_has_no_pin_or_recovery_data() {
    let (_app, folder) = exported();
    for file in fs::read_dir(&folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "csv") {
            let text = fs::read_to_string(&path).unwrap();
            assert!(!text.contains("$argon2") && !text.contains("pin_hash"));
        }
    }
    let settings = fs::read_to_string(folder.join("settings.csv")).unwrap();
    assert!(settings.contains(RECOVERY_CSV), "{settings}");
    let profiles = fs::read_to_string(folder.join("profiles.csv")).unwrap();
    assert!(profiles.contains(";'=1+1;employee;"), "{profiles}");
}

#[test]
fn row_counts_match_database() {
    let (app, folder) = exported();
    let manifest = manifest(&folder);
    let rows = manifest["filas"].as_object().unwrap();
    assert_eq!(rows.len(), 11);
    for (table, count) in rows {
        assert_eq!(*count, app.count(table), "{table}");
        let csv = ::csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_path(folder.join(format!("{table}.csv")))
            .unwrap()
            .into_records()
            .count();
        assert_eq!(*count, csv, "{table}.csv");
    }
    assert_eq!(rows["punch_events"], 4);
}

#[test]
fn a_failed_export_leaves_nothing_behind() {
    let (app, _) = exported();
    let parent = app.dir.path().join("destino");
    let error = export(&app.db, &app.clock, &parent).unwrap_err();
    assert_eq!(error.code, crate::error::ErrorCode::File);
    assert!(!parent.exists());

    fs::create_dir(&parent).unwrap();
    app.db.execute_batch("drop table shifts").unwrap();
    app.db
        .execute_batch("create table shifts (hash); pragma ignore_check_constraints = 1")
        .unwrap();
    export(&app.db, &app.clock, &parent).unwrap();
    // Con el mismo nombre no se pisa la anterior.
    assert!(export(&app.db, &app.clock, &parent).is_err());
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
}
