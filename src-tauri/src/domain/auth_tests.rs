use std::time::Duration;

use super::*;
use crate::{
    db,
    error::ErrorCode,
    testkit::{TestApp, madrid},
};

const PIN: &str = "482913";

fn app() -> (TestApp, String) {
    let mut app = TestApp::new();
    let code = new_recovery_code();
    let setup = Setup {
        company_name: "Mi Empresa".into(),
        company_tax_id: "B00000000".into(),
        full_name: "Admin".into(),
        pin: PIN.into(),
        recovery_code: code.clone(),
    };
    setup_first_admin(&mut app.db, &app.clock, setup).unwrap();
    (app, code)
}

fn try_login(app: &mut TestApp, pin: &str) -> Result<Actor, ErrorCode> {
    login(&mut app.db, &app.clock, 1, pin).map_err(|e| e.code)
}

#[test]
fn pin_length_depends_on_role() {
    assert!(validate_pin(Role::Employee, "0000").is_ok());
    assert!(validate_pin(Role::Employee, "000000").is_err());
    assert!(validate_pin(Role::Admin, "000000").is_ok());
    assert!(validate_pin(Role::Admin, "0000").is_err());
    let (app, _) = app();
    let hint = lookup_code(&app.db, 1).unwrap();
    assert_eq!((hint.full_name.as_str(), hint.pin_length), ("Admin", 6));
    assert_eq!(
        lookup_code(&app.db, 50).unwrap_err().code,
        ErrorCode::NotFound
    );
}

#[test]
fn same_pin_gives_different_hashes() {
    let (a, b) = (hash_secret("1234").unwrap(), hash_secret("1234").unwrap());
    assert_ne!(a, b);
    assert!(a.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
}

#[test]
fn locks_after_five_failures() {
    let (mut app, _) = app();
    for _ in 0..4 {
        assert_eq!(
            try_login(&mut app, "000000"),
            Err(ErrorCode::WrongCredentials)
        );
    }
    assert_eq!(try_login(&mut app, "000000"), Err(ErrorCode::Locked));
    // El PIN correcto tampoco entra mientras dura el bloqueo.
    assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::Locked));
}

#[test]
fn lock_survives_reopen() {
    let (mut app, _) = app();
    for _ in 0..5 {
        let _ = try_login(&mut app, "000000");
    }
    app.db = db::open(&app.dir.path().join("control-horario.db")).unwrap();
    assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::Locked));
}

#[test]
fn unlocks_after_five_minutes() {
    let (mut app, _) = app();
    for _ in 0..5 {
        let _ = try_login(&mut app, "000000");
    }
    app.clock.advance(Duration::from_secs(299));
    assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::Locked));
    app.clock.advance(Duration::from_secs(1));
    assert!(try_login(&mut app, PIN).is_ok());
}

#[test]
fn moving_the_clock_back_keeps_the_lock_for_five_minutes() {
    for back in ["2026-12-22 08:59", "2025-01-01 09:00"] {
        let (mut app, _) = app();
        for _ in 0..5 {
            let _ = try_login(&mut app, "000000");
        }
        app.clock.set(madrid(back));
        assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::Locked), "{back}");
        app.clock.advance(Duration::from_secs(299));
        assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::Locked), "{back}");
        // Ni un año de diferencia alarga el bloqueo más de lo previsto.
        app.clock.advance(Duration::from_secs(1));
        assert!(try_login(&mut app, PIN).is_ok(), "{back}");
    }
}

#[test]
fn success_resets_failures() {
    let (mut app, _) = app();
    for _ in 0..3 {
        for _ in 0..4 {
            assert_eq!(
                try_login(&mut app, "000000"),
                Err(ErrorCode::WrongCredentials)
            );
        }
        assert!(try_login(&mut app, PIN).is_ok());
    }
}

#[test]
fn inactive_user_cannot_login() {
    let (mut app, _) = app();
    app.db
        .execute("update profiles set active = 0", [])
        .unwrap();
    assert_eq!(try_login(&mut app, PIN), Err(ErrorCode::NotFound));
    assert!(lookup_code(&app.db, 1).is_err());
}

#[test]
fn setup_only_runs_once() {
    let (mut app, _) = app();
    let again = Setup {
        company_name: "Otra".into(),
        company_tax_id: "B1".into(),
        full_name: "Intruso".into(),
        pin: "111111".into(),
        recovery_code: new_recovery_code(),
    };
    let error = setup_first_admin(&mut app.db, &app.clock, again).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(app.count("profiles"), 1);
}

#[test]
fn recovery_code_works_once() {
    let (mut app, code) = app();
    assert_eq!(code.len(), 24, "{code}"); // 5 grupos de 4 y 4 guiones
    let next = new_recovery_code();
    let recover = |app: &mut TestApp, code: &str, pin: &str, next: &str| {
        recover_admin(&mut app.db, &app.clock, 1, code, pin, next).map_err(|e| e.code)
    };
    let wrong = recover(&mut app, "AAAA-AAAA-AAAA-AAAA-AAAA", "111111", &next);
    assert_eq!(wrong, Err(ErrorCode::WrongCredentials));

    let typed = code.to_lowercase().replace('-', " ");
    recover(&mut app, &typed, "222222", &next).unwrap();

    assert!(try_login(&mut app, "222222").is_ok());
    assert!(try_login(&mut app, PIN).is_err());
    let last = new_recovery_code();
    assert!(recover(&mut app, &code, "333333", &last).is_err());
    assert!(recover(&mut app, &next, "333333", &last).is_ok());
}

#[test]
fn an_unfinished_recovery_changes_nothing() {
    let (mut app, code) = app();
    let wrong = check_recovery(&app.db, 1, "AAAA-AAAA-AAAA-AAAA-AAAA", "222222");
    assert_eq!(wrong.unwrap_err().code, ErrorCode::WrongCredentials);
    check_recovery(&app.db, 1, &code, "222222").unwrap();
    assert!(recover_admin(&mut app.db, &app.clock, 1, &code, "222222", "AAAA").is_err());

    assert!(try_login(&mut app, PIN).is_ok());
    let next = new_recovery_code();
    assert!(recover_admin(&mut app.db, &app.clock, 1, &code, "222222", &next).is_ok());
}

#[test]
fn recovery_unlocks_and_only_serves_admins() {
    let (mut app, code) = app();
    app.user("ana", 2, Role::Employee);
    let next = new_recovery_code();
    assert!(recover_admin(&mut app.db, &app.clock, 2, &code, "222222", &next).is_err());
    for _ in 0..5 {
        let _ = try_login(&mut app, "000000");
    }
    recover_admin(&mut app.db, &app.clock, 1, &code, "222222", &next).unwrap();
    assert!(try_login(&mut app, "222222").is_ok());
}

#[test]
fn changing_own_pin_requires_the_current_one() {
    let (mut app, _) = app();
    let me = try_login(&mut app, PIN).unwrap();
    let wrong = change_own_pin(&mut app.db, &app.clock, &me, "000000", "222222").unwrap_err();
    assert_eq!(wrong.code, ErrorCode::WrongCredentials);
    change_own_pin(&mut app.db, &app.clock, &me, PIN, "222222").unwrap();
    assert!(try_login(&mut app, "222222").is_ok());
}

#[test]
fn setup_rejects_a_weak_recovery_code_and_saves_nothing() {
    for weak in [
        "",
        "AAAA",
        "AAAA-AAAA-AAAA-AAAA-AAA",
        "0000-IIII-OOOO-1111-0000",
    ] {
        let mut app = TestApp::new();
        let setup = Setup {
            company_name: "E".into(),
            company_tax_id: "B0".into(),
            full_name: "Admin".into(),
            pin: PIN.into(),
            recovery_code: weak.into(),
        };
        let error = setup_first_admin(&mut app.db, &app.clock, setup).unwrap_err();
        assert_eq!(error.code, ErrorCode::Invalid, "{weak}");
        assert_eq!((app.count("profiles"), app.count("settings")), (0, 0));
    }
}

#[test]
fn only_an_admin_pin_is_accepted_to_close() {
    let (mut app, _) = app();
    app.user("ana", 2, Role::Employee);
    let mut check =
        |code, pin| verify_admin(&mut app.db, &app.clock, code, pin).map_err(|error| error.code);
    assert_eq!(check(1, PIN).map(drop), Ok(()));
    assert_eq!(check(1, "000000"), Err(ErrorCode::WrongCredentials));
    assert_eq!(check(2, PIN), Err(ErrorCode::Forbidden));
    assert_eq!(check(50, PIN), Err(ErrorCode::NotFound));
}
