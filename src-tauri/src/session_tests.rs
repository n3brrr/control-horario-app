use super::*;
use crate::{domain::Role, error::ErrorCode, testkit::TestApp};

fn check(sessions: &Sessions, app: &TestApp) -> Result<Role, ErrorCode> {
    sessions
        .actor(&app.db, &app.clock, Use::Active)
        .map(|actor| actor.role)
        .map_err(|error| error.code)
}

#[test]
fn expired_session_is_rejected() {
    for (kind, limit) in [(SessionKind::Kiosk, 60), (SessionKind::App, 300)] {
        let app = TestApp::new();
        app.user("ana", 1, Role::Employee);
        let sessions = Sessions::default();
        assert_eq!(check(&sessions, &app), Err(ErrorCode::Unauthenticated));

        sessions.start(&app.clock, "ana", kind);
        for _ in 0..3 {
            // Cada uso renueva la sesión.
            app.clock.advance(Duration::from_secs(limit - 1));
            assert_eq!(check(&sessions, &app), Ok(Role::Employee));
        }
        app.clock.advance(Duration::from_secs(limit));
        assert_eq!(check(&sessions, &app), Err(ErrorCode::Unauthenticated));
    }
}

#[test]
fn changing_the_system_clock_does_not_affect_the_session() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Employee);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::Kiosk);
    app.clock.set(crate::testkit::madrid("2020-01-01 00:00"));
    assert!(check(&sessions, &app).is_ok());
    app.clock.advance(Duration::from_secs(60));
    assert!(check(&sessions, &app).is_err());
}

#[test]
fn deactivated_user_loses_session() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Employee);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::App);
    app.db
        .execute("update profiles set active = 0", [])
        .unwrap();
    assert_eq!(check(&sessions, &app), Err(ErrorCode::Unauthenticated));
    app.db
        .execute("update profiles set active = 1", [])
        .unwrap();
    assert_eq!(check(&sessions, &app), Err(ErrorCode::Unauthenticated));
}

#[test]
fn demoted_admin_loses_admin_access() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Admin);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::App);
    assert_eq!(check(&sessions, &app), Ok(Role::Admin));
    app.db
        .execute("update profiles set role = 'employee'", [])
        .unwrap();
    assert_eq!(check(&sessions, &app), Ok(Role::Employee));
}

#[test]
fn closing_the_session_ends_access() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Employee);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::App);
    sessions.end();
    assert!(check(&sessions, &app).is_err());
}

#[test]
fn background_use_does_not_renew_the_session() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Admin);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::App);
    let refresh = || sessions.actor(&app.db, &app.clock, Use::Background).is_ok();
    for _ in 0..19 {
        app.clock.advance(Duration::from_secs(15));
        assert!(refresh());
    }
    app.clock.advance(Duration::from_secs(15));
    assert!(!refresh());
}

#[test]
fn time_with_the_computer_asleep_counts_as_idle() {
    let app = TestApp::new();
    app.user("ana", 1, Role::Employee);
    let sessions = Sessions::default();
    sessions.start(&app.clock, "ana", SessionKind::App);
    // Al suspender, en Linux el reloj interno se para, pero la hora sigue.
    app.clock.set(crate::testkit::madrid("2026-12-22 09:05"));
    assert_eq!(check(&sessions, &app), Err(ErrorCode::Unauthenticated));
}
