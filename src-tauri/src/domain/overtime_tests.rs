use super::*;
use crate::{
    domain::Role,
    error::ErrorCode,
    testkit::{TestApp, madrid},
};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Martes 22 de diciembre de 2026. Ana trabaja 40 horas a la semana.
fn office() -> Office {
    let app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    Office { app, admin, ana }
}

fn hours(date: &str, minutes: i32) -> ExtraHours {
    ExtraHours {
        work_date: date.into(),
        minutes,
        note: "Inventario".into(),
    }
}

impl Office {
    fn ask(&mut self, hours: ExtraHours) -> Result<OvertimeRecord, AppError> {
        request_overtime(&mut self.app.db, &self.app.clock, &self.ana, hours)
    }

    fn register(
        &mut self,
        kind: OvertimeKind,
        hours: ExtraHours,
    ) -> Result<OvertimeRecord, AppError> {
        register_overtime(
            &mut self.app.db,
            &self.app.clock,
            &self.admin,
            "ana",
            kind,
            hours,
        )
    }

    fn review(&mut self, id: &str, decision: Decision) -> Result<OvertimeRecord, AppError> {
        review_overtime(&mut self.app.db, &self.app.clock, &self.admin, id, decision)
    }

    fn balance(&self) -> i32 {
        overtime_summary(&self.app.db, "ana")
            .unwrap()
            .balance_minutes
    }

    fn worked(&self, date: &str, minutes: u32) {
        self.app
            .db
            .execute(
                "insert into clock_entries (id, user_id, work_date, clock_in, clock_out,
                   total_minutes, status, source, created_at, updated_at)
                 values (?1, 'ana', ?1, ?1, ?1, ?2, 'off', 'kiosk', ?1, ?1)",
                (date, minutes),
            )
            .unwrap();
    }

    fn excess(&self) -> Vec<(String, u32, u32)> {
        weekly_excess(&self.app.db, &self.app.clock)
            .unwrap()
            .into_iter()
            .map(|week| (week.week_start, week.worked_minutes, week.excess_minutes))
            .collect()
    }
}

#[track_caller]
fn rejected<T: std::fmt::Debug>(result: Result<T, AppError>, code: ErrorCode, message: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (code, message));
}

#[test]
fn employee_creates_only_pending_extra() {
    let mut office = office();
    let record = office.ask(hours("2026-12-21", 60)).unwrap();
    assert_eq!(record.status, RequestStatus::Pendiente);
    assert_eq!(record.kind, OvertimeKind::Extra);
    assert_eq!(record.user_id, "ana");
    assert_eq!(office.balance(), 0);
    let pending = pending_overtime(&office.app.db).unwrap();
    assert_eq!((pending.len(), pending[0].full_name.as_str()), (1, "ana"));
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let own = register_overtime(
        db,
        clock,
        &office.ana,
        "ana",
        OvertimeKind::Extra,
        hours("2026-12-21", 60),
    );
    assert_eq!(own.unwrap_err().code, ErrorCode::Forbidden);
}

#[test]
fn balance_uses_approved_only() {
    let mut office = office();
    let approved = office.ask(hours("2026-12-21", 60)).unwrap();
    let rejected = office.ask(hours("2026-12-21", 45)).unwrap();
    office.ask(hours("2026-12-21", 30)).unwrap();
    office.review(&approved.id, Decision::Aprobado).unwrap();
    office.review(&rejected.id, Decision::Rechazado).unwrap();
    assert_eq!(office.balance(), 60);
    assert_eq!(
        overtime_summary(&office.app.db, "ana")
            .unwrap()
            .records
            .len(),
        3
    );
    assert_eq!(
        overtime_summary(&office.app.db, "admin")
            .unwrap()
            .records
            .len(),
        0
    );
}

#[test]
fn compensation_subtracts() {
    let mut office = office();
    office
        .register(OvertimeKind::Extra, hours("2026-12-21", 120))
        .unwrap();
    let record = office
        .register(OvertimeKind::Compensacion, hours("2026-12-22", 30))
        .unwrap();
    assert_eq!(record.status, RequestStatus::Aprobado);
    assert_eq!(office.balance(), 90);
}

#[test]
fn rejects_zero_minutes() {
    let mut office = office();
    for minutes in [0, -5] {
        let message = "La duración debe ser mayor que cero";
        rejected(
            office.ask(hours("2026-12-21", minutes)),
            ErrorCode::Invalid,
            message,
        );
        let result = office.register(OvertimeKind::Compensacion, hours("2026-12-21", minutes));
        rejected(result, ErrorCode::Invalid, message);
    }
    assert_eq!(
        office.ask(hours("2026-13-01", 5)).unwrap_err().code,
        ErrorCode::Invalid
    );
    assert_eq!(office.app.count("overtime_records"), 0);
}

#[test]
fn cannot_request_when_disabled() {
    let mut office = office();
    office
        .app
        .db
        .execute("update profiles set overtime_enabled = 0", [])
        .unwrap();
    rejected(
        office.ask(hours("2026-12-21", 60)),
        ErrorCode::Forbidden,
        "No tienes activadas las horas extra",
    );
}

#[test]
fn cannot_review_twice() {
    let mut office = office();
    let id = office.ask(hours("2026-12-21", 60)).unwrap().id;
    office.review(&id, Decision::Rechazado).unwrap();
    rejected(
        office.review(&id, Decision::Aprobado),
        ErrorCode::Conflict,
        "La solicitud ya está revisada",
    );
    assert_eq!(office.balance(), 0);
}

#[test]
fn weekly_excess_uses_monday_to_sunday() {
    let mut office = office();
    // Semana del 14 al 20: 41 horas contando el domingo.
    office.worked("2026-12-14", 1200);
    office.worked("2026-12-16", 1200);
    office.worked("2026-12-20", 60);
    // El lunes 21 ya es otra semana, y el domingo 13, la anterior.
    office.worked("2026-12-21", 1200);
    office.worked("2026-12-13", 1200);
    assert_eq!(office.excess(), [("2026-12-14".into(), 2460, 60)]);

    // Lo ya registrado esa semana no se vuelve a ofrecer; lo rechazado, sí.
    office
        .register(OvertimeKind::Extra, hours("2026-12-14", 40))
        .unwrap();
    office
        .register(OvertimeKind::Extra, hours("2026-12-21", 15))
        .unwrap();
    assert_eq!(office.excess(), [("2026-12-14".into(), 2460, 20)]);
    let id = office.ask(hours("2026-12-20", 20)).unwrap().id;
    assert!(office.excess().is_empty());
    office.review(&id, Decision::Rechazado).unwrap();
    assert_eq!(office.excess().len(), 1);

    office.app.clock.set(madrid("2027-03-01 09:00"));
    assert!(office.excess().is_empty());
}
