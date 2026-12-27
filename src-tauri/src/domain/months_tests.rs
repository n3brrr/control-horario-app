use super::*;
use crate::{
    domain::{
        Decision,
        corrections::{
            EntryEdit, NewCorrection, edit_entry, request_correction, review_correction,
        },
        overtime::{
            ExtraHours, OvertimeKind, register_overtime, request_overtime, review_overtime,
        },
    },
    error::ErrorCode,
    testkit::{TestApp, madrid},
};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Ana trabajó el 10 de noviembre de 9:00 a 17:00 con 30 minutos de pausa. Ahora es 1 de diciembre.
fn office() -> Office {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    app.day(&ana, "2026-11-10 09:00", "2026-11-10 17:00", 30);
    app.clock.set(madrid("2026-12-01 09:00"));
    Office { app, admin, ana }
}

impl Office {
    fn month(&self, month: &str) -> MonthSummary {
        load_month(&self.app.db, &self.app.clock, "ana", month).unwrap()
    }

    fn state(&self) -> MonthState {
        self.month("2026-11").state
    }

    fn reply(&mut self, agree: bool, comment: &str) -> Result<MonthSummary, AppError> {
        let answer = MonthAnswer {
            month: "2026-11".into(),
            fingerprint: self.month("2026-11").fingerprint,
            agree,
            comment: comment.into(),
        };
        review_month(&mut self.app.db, &self.app.clock, &self.ana, answer)
    }

    fn answer(&mut self, comment: &str) -> Result<MonthSummary, AppError> {
        let (db, clock) = (&mut self.app.db, &self.app.clock);
        answer_month(db, clock, &self.admin, "ana", "2026-11", comment)
    }

    fn edit(&mut self, out: Option<&str>) {
        let id: String = self
            .app
            .db
            .query_row(
                "select id from clock_entries where work_date = '2026-11-10'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let edit = EntryEdit {
            clock_in: "2026-11-10T09:00".into(),
            clock_out: out.map(Into::into),
            break_minutes: 30,
            reason: "Salió antes".into(),
        };
        edit_entry(&mut self.app.db, &self.app.clock, &self.admin, &id, edit).unwrap();
    }

    fn requested(&self) -> Vec<String> {
        months_to_review(&self.app.db, &self.app.clock, "ana").unwrap()
    }
}

fn extra(date: &str) -> ExtraHours {
    ExtraHours {
        work_date: date.into(),
        minutes: 60,
        note: String::new(),
    }
}

#[track_caller]
fn conflict<T: std::fmt::Debug>(result: Result<T, AppError>, message: &str) {
    let error = result.unwrap_err();
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Conflict, message)
    );
}

#[test]
fn totals_only_count_that_month() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-12-01 09:00", "2026-12-01 10:00", 0);
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    for (kind, date) in [
        (OvertimeKind::Extra, "2026-11-30"),
        (OvertimeKind::Extra, "2026-12-01"),
        (OvertimeKind::Compensacion, "2026-11-20"),
    ] {
        register_overtime(db, clock, &office.admin, "ana", kind, extra(date)).unwrap();
    }
    let month = office.month("2026-11");
    assert_eq!(
        (month.totals.days_worked, month.totals.total_minutes),
        (1, 450)
    );
    assert_eq!((month.extra_minutes, month.compensated_minutes), (60, 60));
}

#[test]
fn night_shift_belongs_to_the_month_it_started() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-11-30 22:00", "2026-12-01 06:00", 0);
    office.app.clock.set(madrid("2026-12-01 09:00"));
    assert_eq!(office.month("2026-11").totals.days_worked, 2);
    assert_eq!(office.month("2026-12").state, MonthState::Empty);
}

#[test]
fn night_shift_still_open_blocks_the_review() {
    let mut office = office();
    office.app.clock.set(madrid("2026-11-30 22:00"));
    office.app.punch(&office.ana, punch::Action::In);
    office.app.clock.set(madrid("2026-12-01 01:00"));
    assert_eq!(office.state(), MonthState::Blocked);
    conflict(
        office.reply(true, ""),
        "Hay una jornada sin cerrar en ese mes",
    );
}

#[test]
fn clock_change_counts_real_hours() {
    let mut office = office();
    // La noche del 25 de octubre de 2026 tiene una hora más.
    office
        .app
        .day(&office.ana, "2026-10-24 22:00", "2026-10-25 06:00", 0);
    office.app.clock.set(madrid("2026-12-01 09:00"));
    assert_eq!(office.month("2026-10").totals.total_minutes, 540);
}

#[test]
fn only_finished_months_with_entries_can_be_reviewed() {
    let mut office = office();
    office.app.clock.set(madrid("2026-11-30 23:59"));
    assert_eq!(office.state(), MonthState::InProgress);
    conflict(office.reply(true, ""), "Ese mes no ha terminado");
    office.app.clock.set(madrid("2026-12-01 00:00"));
    assert_eq!(office.state(), MonthState::Pending);

    let empty = MonthAnswer {
        month: "2026-10".into(),
        fingerprint: office.month("2026-10").fingerprint,
        agree: true,
        comment: String::new(),
    };
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    conflict(
        review_month(db, clock, &office.ana, empty),
        "Ese mes no tiene jornadas",
    );
    for month in ["2026-13", "2026-1", "2026", "2026-11-01", ""] {
        let error = load_month(&office.app.db, &office.app.clock, "ana", month).unwrap_err();
        assert_eq!(error.code, ErrorCode::Invalid, "{month}");
    }
}

#[test]
fn agreeing_is_saved_and_audited_once() {
    let mut office = office();
    let audited = office.app.count("audit_logs");
    let month = office.reply(true, "").unwrap();
    assert_eq!(month.state, MonthState::Agreed);
    assert_eq!(month.reviews[0].author, "ana");
    assert_eq!(office.app.count("audit_logs"), audited + 1);
    conflict(office.reply(true, ""), "Ya has revisado ese mes");
    assert_eq!(office.app.count("month_reviews"), 1);
}

#[test]
fn a_later_correction_asks_again_and_keeps_the_old_answer() {
    let mut office = office();
    office.reply(true, "").unwrap();
    office.edit(Some("2026-11-10T16:00"));
    let month = office.month("2026-11");
    assert_eq!(month.state, MonthState::Changed);
    assert!(!month.reviews[0].current);
    assert_eq!(office.requested(), ["2026-11"]);
    assert_eq!(
        office.reply(true, "").unwrap().reviews.len(),
        2,
        "la primera respuesta se conserva"
    );
}

#[test]
fn company_name_does_not_change_the_answer() {
    let mut office = office();
    office.reply(true, "").unwrap();
    office
        .app
        .db
        .execute(
            "insert into settings (key, value, updated_at) values ('company_name', 'Otra', '')",
            [],
        )
        .unwrap();
    assert_eq!(office.month("2026-11").company.name, "Otra");
    assert_eq!(office.state(), MonthState::Agreed);
}

/// Si cambia sin querer, todas las revisiones guardadas dejarían de valer.
#[test]
fn fingerprint_format_is_fixed() {
    let day = SignedDay {
        work_date: "2026-11-10",
        clock_in: "2026-11-10T08:00:00.000Z",
        clock_out: None,
        break_minutes: 30,
        total_minutes: None,
    };
    let content = Signed {
        version: 1,
        user_id: "ana",
        month: "2026-11",
        days: vec![day],
        extra_minutes: 60,
        compensated_minutes: 0,
    };
    assert_eq!(
        serde_json::to_string(&content).unwrap(),
        r#"{"version":1,"user_id":"ana","month":"2026-11","days":[{"work_date":"2026-11-10","clock_in":"2026-11-10T08:00:00.000Z","clock_out":null,"break_minutes":30,"total_minutes":null}],"extra_minutes":60,"compensated_minutes":0}"#
    );
}

#[test]
fn an_outdated_screen_cannot_sign() {
    let mut office = office();
    let seen = office.month("2026-11").fingerprint;
    office.edit(Some("2026-11-10T16:00"));
    let answer = MonthAnswer {
        month: "2026-11".into(),
        fingerprint: seen,
        agree: true,
        comment: String::new(),
    };
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    conflict(
        review_month(db, clock, &office.ana, answer),
        "El resumen ha cambiado mientras lo mirabas. Revísalo de nuevo.",
    );
}

#[test]
fn pending_requests_block_until_reviewed() {
    let mut office = office();
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let correction = NewCorrection {
        work_date: "2026-11-11".into(),
        clock_in: "2026-11-11T09:00".into(),
        clock_out: "2026-11-11T10:00".into(),
        break_minutes: 0,
        reason: "Olvido".into(),
    };
    let correction = request_correction(db, clock, &office.ana, correction).unwrap();
    let hours = request_overtime(db, clock, &office.ana, extra("2026-11-10")).unwrap();
    conflict(
        office.reply(true, ""),
        "Hay una corrección de ese mes por revisar",
    );
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let no = Decision::Rechazado;
    review_correction(db, clock, &office.admin, &correction.id, no, "").unwrap();
    conflict(
        office.reply(true, ""),
        "Hay horas extra de ese mes por revisar",
    );
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    review_overtime(db, clock, &office.admin, &hours.id, no).unwrap();
    assert_eq!(office.reply(true, "").unwrap().state, MonthState::Agreed);
}

#[test]
fn a_dispute_needs_a_reason_and_the_admin_closes_it() {
    let mut office = office();
    let error = office.reply(false, "  ").unwrap_err();
    assert_eq!(error.message, "Explica con qué no estás conforme");
    conflict(
        office.answer("Todo bien"),
        "Ese mes no tiene ninguna disconformidad por responder",
    );

    let month = office.reply(false, "Falta una hora").unwrap();
    assert_eq!(month.state, MonthState::Disputed);
    assert_eq!(
        office.answer(" ").unwrap_err().message,
        "Escribe la respuesta"
    );
    let month = office.answer("Se revisó la cámara").unwrap();
    assert_eq!(month.state, MonthState::Answered);
    let said: Vec<_> = month.reviews.iter().map(|r| r.comment.as_deref()).collect();
    assert_eq!(said, [Some("Falta una hora"), Some("Se revisó la cámara")]);
    assert!(office.requested().is_empty());
    assert_eq!(office.reply(true, "").unwrap().state, MonthState::Agreed);
}

#[test]
fn an_employee_cannot_close_a_dispute() {
    let mut office = office();
    office.reply(false, "Falta una hora").unwrap();
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let error = answer_month(db, clock, &office.ana, "ana", "2026-11", "Vale").unwrap_err();
    assert_eq!(error.code, ErrorCode::Forbidden);
}

#[test]
fn only_the_last_two_finished_months_are_requested() {
    let mut office = office();
    for month in ["09", "10"] {
        let day = |hour: &str| format!("2026-{month}-05 {hour}");
        office.app.day(&office.ana, &day("09:00"), &day("10:00"), 0);
    }
    office.app.clock.set(madrid("2026-12-01 09:00"));
    assert_eq!(office.requested(), ["2026-10", "2026-11"]);
    assert_eq!(office.month("2026-09").state, MonthState::Pending);
    office.app.clock.set(madrid("2027-01-01 00:00"));
    assert_eq!(office.requested(), ["2026-11"], "también al cambiar de año");
}

#[test]
fn an_old_month_already_reviewed_is_requested_again_if_it_changes() {
    let mut office = office();
    office.reply(true, "").unwrap();
    office.app.clock.set(madrid("2027-06-01 09:00"));
    assert!(office.requested().is_empty());
    office.edit(Some("2026-11-10T16:00"));
    assert_eq!(office.requested(), ["2026-11"]);
}

#[test]
fn overview_lists_who_worked_even_if_they_left() {
    let mut office = office();
    office.app.user("berto", 3, Role::Employee);
    office.reply(false, "Falta una hora").unwrap();
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    let people = months_overview(&office.app.db, &office.app.clock, "2026-11").unwrap();
    assert_eq!(people.len(), 1, "sin jornadas no hay nada que revisar");
    assert_eq!(
        (people[0].user_id.as_str(), people[0].active),
        ("ana", false)
    );
    assert_eq!(people[0].comment.as_deref(), Some("Falta una hora"));
}

#[test]
fn reviews_cannot_be_changed_or_deleted() {
    let mut office = office();
    office.reply(true, "").unwrap();
    for sql in [
        "update month_reviews set kind = 'no_conforme', comment = 'x'",
        "delete from month_reviews",
    ] {
        assert!(office.app.db.execute(sql, []).is_err(), "{sql}");
    }
}
