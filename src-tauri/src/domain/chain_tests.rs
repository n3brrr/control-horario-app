use serde_json::json;

use super::*;
use crate::{
    domain::{
        Role, audit, new_id,
        punch::{Action, Source, apply_punch},
    },
    testkit::TestApp,
};

fn app_with_audit(rows: usize) -> TestApp {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let tx = app.db.transaction().unwrap();
    for i in 0..rows {
        audit::record(
            &tx,
            &app.clock,
            Some(&admin),
            "INSERT",
            "shifts",
            Some(&i.to_string()),
            None,
            Some(json!({ "n": i })),
        )
        .unwrap();
    }
    tx.commit().unwrap();
    app
}

#[test]
fn chain_is_valid_after_many_events() {
    let app = app_with_audit(200);
    let report = verify_chain(&app.db).unwrap();
    assert_eq!(report.audit_logs.rows, 200);
    assert_eq!(report.audit_logs.first_invalid, None);
    assert_eq!(report.audit_logs.last_hash.len(), 64);
    assert_eq!(report.punch_events.rows, 0);
}

#[test]
fn chain_reports_first_altered_row() {
    for sql in [
        "update audit_logs set new_data = '{\"n\":999}' where seq = 7",
        "update audit_logs set created_at = 'x' where seq = 7",
        "update audit_logs set actor_id = null where seq = 7",
        "update audit_logs set hash = 'x' where seq = 7",
        "delete from audit_logs where seq = 7",
    ] {
        let app = app_with_audit(20);
        app.db
            .execute_batch("drop trigger audit_logs_no_update; drop trigger audit_logs_no_delete;")
            .unwrap();
        app.db.execute_batch(sql).unwrap();

        let report = verify_chain(&app.db).unwrap();

        let expected = if sql.starts_with("delete") { 8 } else { 7 };
        assert_eq!(report.audit_logs.first_invalid, Some(expected), "{sql}");
    }
}

#[test]
fn chain_reports_first_altered_punch() {
    for (sql, expected) in [
        (
            "update punch_events set occurred_at = '2026-01-01T00:00:00.000Z' where seq = 7",
            7,
        ),
        ("update punch_events set action = 'in' where seq = 7", 7),
        ("update punch_events set user_id = 'otro' where seq = 7", 7),
        ("update punch_events set clock_suspect = 1 where seq = 7", 7),
        ("update punch_events set break_id = null where seq = 7", 7),
        ("delete from punch_events where seq = 7", 8),
    ] {
        let mut app = TestApp::new();
        let ana = app.user("ana", 1, Role::Employee);
        app.user("otro", 2, Role::Employee);
        for _ in 0..4 {
            for action in [
                Action::In,
                Action::BreakStart,
                Action::BreakEnd,
                Action::Out,
            ] {
                apply_punch(
                    &mut app.db,
                    &app.clock,
                    &ana,
                    action,
                    &new_id(),
                    Source::Kiosk,
                )
                .unwrap();
                app.clock.advance(std::time::Duration::from_secs(6 * 3600));
            }
        }
        assert_eq!(
            verify_chain(&app.db).unwrap().punch_events.first_invalid,
            None
        );
        app.db
            .execute_batch(
                "drop trigger punch_events_no_update; drop trigger punch_events_no_delete;",
            )
            .unwrap();
        app.db.execute_batch(sql).unwrap();
        let report = verify_chain(&app.db).unwrap();
        assert_eq!(report.punch_events.first_invalid, Some(expected), "{sql}");
    }
}
