use super::*;
use crate::{
    domain::{Role, corrections, users::set_user_active},
    testkit::{TestApp, madrid},
};

/// Tres personas, una jornada con pausa, una nocturna, una abierta y una baja.
fn sample() -> TestApp {
    let mut app = TestApp::new();
    let admin = app.user("Admin", 1, Role::Admin);
    let ana = app.user("Ana", 2, Role::Employee);
    let berto = app.user("Berto", 3, Role::Employee);
    app.day(&ana, "2026-12-01 09:00", "2026-12-01 17:00", 30);
    app.day(&berto, "2026-12-01 22:00", "2026-12-02 06:00", 0);
    app.day(&ana, "2026-12-02 09:00", "2026-12-02 14:15", 15);
    app.clock.set(madrid("2026-12-03 09:00"));
    app.punch(&ana, Action::In);
    app.punch(&ana, Action::BreakStart);
    app.clock.set(madrid("2026-12-03 09:20"));
    app.punch(&ana, Action::BreakEnd);
    set_user_active(&mut app.db, &app.clock, &admin, "Berto", false).unwrap();
    app
}

fn december(app: &TestApp, user: Option<&str>) -> Report {
    load_report(&app.db, &app.clock, "2026-12-01", "2026-12-31", user).unwrap()
}

#[test]
fn totals_match_entries() {
    let app = sample();
    for user in [None, Some("Ana"), Some("Berto"), Some("Admin")] {
        let report = december(&app, user);
        let sql: (u32, u32, u32) = app
            .db
            .query_row(
                "select count(*), coalesce(sum(total_minutes), 0), coalesce(sum(total_break_minutes), 0)
                 from clock_entries where clock_out is not null and (?1 is null or user_id = ?1)",
                [user],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        let totals = &report.totals;
        assert_eq!(
            (
                totals.days_worked,
                totals.total_minutes,
                totals.break_minutes
            ),
            sql
        );
        let sum = |pick: fn(&Totals) -> u32| -> u32 {
            report.by_employee.iter().map(|e| pick(&e.totals)).sum()
        };
        assert_eq!(sum(|t| t.total_minutes), totals.total_minutes);
        assert_eq!(sum(|t| t.break_minutes), totals.break_minutes);
        assert_eq!(sum(|t| t.days_worked), totals.days_worked);
    }
    assert_eq!(december(&app, None).totals.total_minutes, 450 + 480 + 300);
}

#[test]
fn open_entries_do_not_count() {
    let app = sample();
    let report = december(&app, Some("Ana"));
    assert_eq!(report.rows.len(), 3);
    let expected = Totals {
        days_worked: 2,
        total_minutes: 750,
        break_minutes: 45,
        open_days: 1,
    };
    assert_eq!(report.totals, expected);
    let record = load_work_record(&app.db, &app.clock, "Ana", 2026).unwrap();
    assert_eq!(record.content.totals, expected);
}

#[test]
fn includes_inactive_users() {
    let app = sample();
    let report = december(&app, None);
    assert!(report.rows.iter().any(|row| row.full_name == "Berto"));
    assert_eq!(december(&app, Some("Berto")).rows.len(), 1);
    let record = load_work_record(&app.db, &app.clock, "Berto", 2026).unwrap();
    assert_eq!(record.content.days.len(), 1);
}

#[test]
fn year_uses_madrid_date() {
    let mut app = TestApp::new();
    let ana = app.user("Ana", 2, Role::Employee);
    // 23:30 UTC del 31 de diciembre: en Madrid ya es 2027.
    app.day(&ana, "2027-01-01 00:30", "2027-01-01 03:30", 0);
    app.day(&ana, "2027-12-31 22:00", "2028-01-01 06:00", 0);
    let load = |year| {
        load_work_record(&app.db, &app.clock, "Ana", year)
            .unwrap()
            .content
    };
    assert!(load(2026).days.is_empty() && load(2026).events.is_empty());
    assert_eq!((load(2027).days.len(), load(2027).events.len()), (2, 4));
    assert!(load(2028).days.is_empty() && load(2028).events.is_empty());
}

#[test]
fn every_year_with_data_can_be_chosen() {
    let mut app = TestApp::new();
    let ana = app.user("Ana", 2, Role::Employee);
    app.user("Berto", 3, Role::Employee);
    app.day(&ana, "2015-03-02 09:00", "2015-03-02 10:00", 0);
    app.day(&ana, "2024-03-04 09:00", "2024-03-04 10:00", 0);
    app.clock.set(madrid("2026-12-22 09:00"));
    let years = |user| {
        load_work_record(&app.db, &app.clock, user, 2026)
            .unwrap()
            .years
    };
    assert_eq!(years("Ana"), [2026, 2024, 2015]);
    assert_eq!(years("Berto"), [2026]);
}

#[test]
fn fingerprint_changes_only_with_the_content() {
    let mut app = sample();
    let admin = crate::domain::Actor {
        user_id: "Admin".into(),
        role: Role::Admin,
    };
    let load = |app: &TestApp| load_work_record(&app.db, &app.clock, "Ana", 2026).unwrap();
    let first = load(&app);
    assert_eq!(first.fingerprint.len(), 64);
    app.clock.advance(std::time::Duration::from_secs(3600));
    let later = load(&app);
    assert_ne!(first.generated_at, later.generated_at);
    assert_eq!(first.fingerprint, later.fingerprint);

    let edit = corrections::EntryEdit {
        clock_in: "2026-12-01T09:01".into(),
        clock_out: Some("2026-12-01T17:00".into()),
        break_minutes: 30,
        reason: "Olvido".into(),
    };
    let id = &first.content.days[0].entry.id;
    corrections::edit_entry(&mut app.db, &app.clock, &admin, id, edit).unwrap();
    assert_ne!(load(&app).fingerprint, first.fingerprint);
}

#[test]
fn rejects_a_range_backwards() {
    let app = TestApp::new();
    let error = load_report(&app.db, &app.clock, "2026-12-02", "2026-12-01", None).unwrap_err();
    assert_eq!(error.code, crate::error::ErrorCode::Invalid);
}
