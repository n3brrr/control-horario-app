use super::*;
use crate::{error::ErrorCode, testkit::TestApp};

fn new_user(name: &str, role: Role, pin: &str) -> NewUser {
    NewUser {
        full_name: name.into(),
        role,
        pin: pin.into(),
    }
}

#[test]
fn assigns_lowest_free_code() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("tres", 3, Role::Employee);

    let ana = create_user(
        &mut app.db,
        &app.clock,
        &admin,
        new_user("  Ana ", Role::Employee, "1234"),
    )
    .unwrap();
    let luis = create_user(
        &mut app.db,
        &app.clock,
        &admin,
        new_user("Luis", Role::Employee, "1234"),
    )
    .unwrap();

    assert_eq!((ana.user_code, luis.user_code), (2, 4));
    assert_eq!(ana.full_name, "Ana");
    assert_eq!(app.count("audit_logs"), 2);
}

#[test]
fn fails_when_no_codes_left() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    for code in 2..=99 {
        app.user(&format!("u{code}"), code, Role::Employee);
    }
    let error = create_user(
        &mut app.db,
        &app.clock,
        &admin,
        new_user("Uno más", Role::Employee, "1234"),
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(app.count("profiles"), 99);
}

#[test]
fn rejects_blank_name_and_wrong_pin() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    for (name, role, pin) in [
        ("  ", Role::Employee, "1234"),
        ("Ana", Role::Employee, "123456"),
        ("Ana", Role::Admin, "1234"),
        ("Ana", Role::Employee, "12a4"),
        ("Ana", Role::Employee, "١٢٣٤"),
    ] {
        let error =
            create_user(&mut app.db, &app.clock, &admin, new_user(name, role, pin)).unwrap_err();
        assert_eq!(error.code, ErrorCode::Invalid, "{name} {pin}");
    }
    assert_eq!(app.count("profiles"), 1);
}

#[test]
fn cannot_remove_last_admin() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);

    let off = set_user_active(&mut app.db, &app.clock, &admin, "admin", false).unwrap_err();
    let demoted = set_user_role(
        &mut app.db,
        &app.clock,
        &admin,
        "admin",
        Role::Employee,
        "1234",
    )
    .unwrap_err();
    assert_eq!(
        (off.code, demoted.code),
        (ErrorCode::Conflict, ErrorCode::Conflict)
    );

    app.user("otro", 2, Role::Admin);
    set_user_active(&mut app.db, &app.clock, &admin, "otro", false).unwrap();
    // El otro administrador está de baja, así que no cuenta.
    assert!(set_user_active(&mut app.db, &app.clock, &admin, "admin", false).is_err());
}

#[test]
fn cannot_deactivate_with_open_entry() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("ana", 2, Role::Employee);
    app.db
        .execute_batch(
            "insert into clock_entries (id, user_id, work_date, clock_in, source, created_at, updated_at)
             values ('e', 'ana', '2026-12-22', 'x', 'kiosk', 'x', 'x')",
        )
        .unwrap();
    let error = set_user_active(&mut app.db, &app.clock, &admin, "ana", false).unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);

    app.db
        .execute_batch("update clock_entries set status = 'off', clock_out = 'y'")
        .unwrap();
    assert!(
        !set_user_active(&mut app.db, &app.clock, &admin, "ana", false)
            .unwrap()
            .active
    );
}

#[test]
fn reactivation_gets_new_code_if_taken() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("ana", 2, Role::Employee);
    set_user_active(&mut app.db, &app.clock, &admin, "ana", false).unwrap();
    let back = set_user_active(&mut app.db, &app.clock, &admin, "ana", true).unwrap();
    assert_eq!(back.user_code, 2);

    set_user_active(&mut app.db, &app.clock, &admin, "ana", false).unwrap();
    app.user("luis", 2, Role::Employee);
    let back = set_user_active(&mut app.db, &app.clock, &admin, "ana", true).unwrap();
    assert_eq!((back.active, back.user_code), (true, 3));
}

#[test]
fn deactivation_keeps_records() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("ana", 2, Role::Employee);
    app.db
        .execute_batch(
            "insert into clock_entries (id, user_id, work_date, clock_in, clock_out, status, source, created_at, updated_at)
             values ('e', 'ana', '2026-12-21', 'x', 'y', 'off', 'kiosk', 'x', 'x')",
        )
        .unwrap();
    set_user_active(&mut app.db, &app.clock, &admin, "ana", false).unwrap();
    assert_eq!(app.count("clock_entries where user_id = 'ana'"), 1);
    assert_eq!(app.count("profiles"), 2);
}

#[test]
fn role_change_requires_matching_new_pin() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("ana", 2, Role::Employee);
    let error =
        set_user_role(&mut app.db, &app.clock, &admin, "ana", Role::Admin, "1234").unwrap_err();
    assert_eq!(error.code, ErrorCode::Invalid);
    let ana = set_user_role(
        &mut app.db,
        &app.clock,
        &admin,
        "ana",
        Role::Admin,
        "123456",
    )
    .unwrap();
    assert_eq!(ana.role, Role::Admin);
}

#[test]
fn updates_only_work_settings() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    app.user("ana", 2, Role::Employee);
    let mut settings = UserSettings {
        full_name: "Ana Ruiz".into(),
        vacation_days_year: 23.5,
        flexible_hours: true,
        weekly_hours: 37.5,
        daily_hours: 7.5,
        overtime_enabled: false,
    };
    let ana = update_user(&mut app.db, &app.clock, &admin, "ana", settings.clone()).unwrap();
    assert_eq!(
        (ana.weekly_hours, ana.vacation_days_year, ana.role),
        (37.5, 23.5, Role::Employee)
    );

    settings.weekly_hours = 61.0;
    let error = update_user(&mut app.db, &app.clock, &admin, "ana", settings).unwrap_err();
    assert_eq!(error.code, ErrorCode::Invalid);
    let missing = set_user_pin(&mut app.db, &app.clock, &admin, "nadie", "1234").unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    assert_eq!(list_users(&app.db).unwrap().len(), 2);
}
