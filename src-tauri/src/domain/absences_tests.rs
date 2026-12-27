use super::*;
use crate::{
    domain::Role,
    error::ErrorCode,
    testkit::{TestApp, madrid},
};
use AbsenceType::{AsuntosPropios, AusenciaInjustificada, Baja, PermisoRetribuido, Vacaciones};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Lunes 11 de enero de 2027. Ana tiene 22 días de vacaciones.
fn office() -> Office {
    let app = TestApp::new();
    app.clock.set(madrid("2027-01-11 09:00"));
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    Office { app, admin, ana }
}

fn from_to(kind: AbsenceType, start: &str, end: &str) -> NewAbsence {
    NewAbsence {
        kind,
        start: start.into(),
        end: end.into(),
        start_half: HalfDay::None,
        end_half: HalfDay::None,
        note: "Motivo".into(),
        include_non_working: false,
    }
}

fn half(kind: AbsenceType, day: &str, half: HalfDay) -> NewAbsence {
    NewAbsence {
        start_half: half,
        ..from_to(kind, day, day)
    }
}

impl Office {
    /// Ana pide algo para ella.
    fn ask(&mut self, new: NewAbsence) -> Result<String, AppError> {
        request_absence(&mut self.app.db, &self.app.clock, &self.ana, "ana", new)
    }

    /// El administrador lo registra para Ana.
    fn register(&mut self, new: NewAbsence) -> Result<String, AppError> {
        request_absence(&mut self.app.db, &self.app.clock, &self.admin, "ana", new)
    }

    fn review(&mut self, group: &str, decision: Decision) -> Result<u32, AppError> {
        review_absence(
            &mut self.app.db,
            &self.app.clock,
            &self.admin,
            group,
            decision,
        )
    }

    fn rows(&self, group: &str) -> Vec<Holiday> {
        group_rows(&self.app.db, group).unwrap()
    }

    fn days(&self, group: &str) -> Vec<String> {
        self.rows(group)
            .into_iter()
            .map(|row| row.holiday_date)
            .collect()
    }

    fn balance(&self, year: i32) -> VacationBalance {
        absence_year(&self.app.db, "ana", year).unwrap().balance
    }

    fn holiday(&mut self, date: &str) {
        add_public_holiday(&mut self.app.db, &self.app.clock, &self.admin, date, "").unwrap();
    }
}

#[track_caller]
fn rejected<T: std::fmt::Debug>(result: Result<T, AppError>, code: ErrorCode, message: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (code, message));
}

#[test]
fn employee_types_are_limited() {
    let mut office = office();
    for kind in [
        Baja,
        AbsenceType::MaternidadPaternidad,
        AusenciaInjustificada,
    ] {
        rejected(
            office.ask(from_to(kind, "2027-02-01", "2027-02-01")),
            ErrorCode::Forbidden,
            "No puedes solicitar ese tipo de ausencia",
        );
        office
            .register(from_to(kind, "2027-02-01", "2027-02-01"))
            .unwrap_or_else(|error| {
                // Solo choca con la que acaba de registrar el propio administrador.
                assert_eq!(error.code, ErrorCode::Conflict);
                String::new()
            });
    }
    for new in [
        office.ask(from_to(AbsenceType::Festivo, "2027-03-01", "2027-03-01")),
        office.register(from_to(AbsenceType::Festivo, "2027-03-01", "2027-03-01")),
    ] {
        rejected(
            new,
            ErrorCode::Invalid,
            "Los festivos se gestionan desde el calendario",
        );
    }
}

#[test]
fn nobody_requests_for_someone_else() {
    let mut office = office();
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let new = from_to(Vacaciones, "2027-02-01", "2027-02-01");
    let result = request_absence(db, clock, &office.ana, "admin", new);
    assert_eq!(result.unwrap_err().code, ErrorCode::Forbidden);
    assert_eq!(office.app.count("holidays"), 0);
}

#[test]
fn employee_request_is_pending() {
    let mut office = office();
    let group = office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-02"))
        .unwrap();
    assert!(
        office
            .rows(&group)
            .iter()
            .all(|row| row.status == RequestStatus::Pendiente)
    );
    let pending = pending_absences(&office.app.db).unwrap();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].group_id.as_deref(), Some(group.as_str()));
}

#[test]
fn admin_request_is_approved() {
    let mut office = office();
    let group = office
        .register(from_to(Vacaciones, "2027-02-01", "2027-02-02"))
        .unwrap();
    assert!(
        office
            .rows(&group)
            .iter()
            .all(|row| row.status == RequestStatus::Aprobado)
    );
    assert!(pending_absences(&office.app.db).unwrap().is_empty());
}

#[test]
fn past_dates_are_only_for_the_admin() {
    let mut office = office();
    let past = || from_to(AsuntosPropios, "2027-01-08", "2027-01-08");
    rejected(
        office.ask(past()),
        ErrorCode::Invalid,
        "No puedes solicitar ausencias con fecha pasada",
    );
    office.register(past()).unwrap();
}

#[test]
fn some_types_need_a_reason() {
    let mut office = office();
    let without = |kind| NewAbsence {
        note: " ".into(),
        ..from_to(kind, "2027-02-01", "2027-02-01")
    };
    rejected(
        office.ask(without(PermisoRetribuido)),
        ErrorCode::Invalid,
        "Indica el motivo o la justificación de la ausencia",
    );
    office.ask(without(Vacaciones)).unwrap();
}

#[test]
fn skips_weekends_and_holidays() {
    let mut office = office();
    office.holiday("2027-02-08");
    let group = office
        .ask(from_to(Vacaciones, "2027-02-05", "2027-02-09"))
        .unwrap();
    assert_eq!(office.days(&group), ["2027-02-05", "2027-02-09"]);
    rejected(
        office.ask(from_to(Vacaciones, "2027-02-06", "2027-02-08")),
        ErrorCode::Invalid,
        "El rango no contiene días laborables",
    );
    // Solo el administrador puede contar también los días no laborables.
    let all = || NewAbsence {
        include_non_working: true,
        ..from_to(AsuntosPropios, "2027-02-06", "2027-02-08")
    };
    assert!(office.ask(all()).is_err());
    let group = office.register(all()).unwrap();
    assert_eq!(office.days(&group).len(), 3);
}

#[test]
fn sick_leave_includes_weekends() {
    let mut office = office();
    let group = office
        .register(from_to(Baja, "2027-02-05", "2027-02-08"))
        .unwrap();
    assert_eq!(office.days(&group).len(), 4);
}

#[test]
fn accepts_60_day_difference_and_rejects_61() {
    let mut office = office();
    rejected(
        office.register(from_to(Baja, "2027-02-01", "2027-04-03")),
        ErrorCode::Invalid,
        "El rango no puede superar 60 días",
    );
    let group = office
        .register(from_to(Baja, "2027-02-01", "2027-04-02"))
        .unwrap();
    assert_eq!(office.days(&group).len(), 61);
    rejected(
        office.register(from_to(Baja, "2027-05-02", "2027-05-01")),
        ErrorCode::Invalid,
        "La fecha de fin no puede ser anterior al inicio",
    );
}

#[test]
fn half_days_apply_to_the_first_and_last_working_day() {
    let mut office = office();
    // De sábado a miércoles: el primer día laborable es el lunes.
    let new = NewAbsence {
        start_half: HalfDay::Pm,
        end_half: HalfDay::Am,
        ..from_to(Vacaciones, "2027-02-06", "2027-02-10")
    };
    let group = office.ask(new).unwrap();
    let halves: Vec<_> = office
        .rows(&group)
        .into_iter()
        .map(|row| row.half_day)
        .collect();
    assert_eq!(halves, [HalfDay::Pm, HalfDay::None, HalfDay::Am]);
    assert_eq!(office.balance(2027).pending, 2.0);
}

#[test]
fn am_and_pm_can_share_day() {
    let mut office = office();
    office
        .ask(half(Vacaciones, "2027-02-01", HalfDay::Am))
        .unwrap();
    office
        .ask(half(AsuntosPropios, "2027-02-01", HalfDay::Pm))
        .unwrap();
    rejected(
        office.ask(half(Vacaciones, "2027-02-01", HalfDay::Pm)),
        ErrorCode::Conflict,
        "Ya hay una ausencia el 01/02/2027 en ese tramo",
    );
}

#[test]
fn full_day_blocks_half_day() {
    let mut office = office();
    office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    office
        .ask(half(Vacaciones, "2027-02-02", HalfDay::Am))
        .unwrap();
    for blocked in [
        half(AsuntosPropios, "2027-02-01", HalfDay::Am),
        from_to(AsuntosPropios, "2027-02-02", "2027-02-02"),
    ] {
        assert_eq!(office.ask(blocked).unwrap_err().code, ErrorCode::Conflict);
    }
}

#[test]
fn rejected_does_not_block() {
    let mut office = office();
    let group = office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    office.review(&group, Decision::Rechazado).unwrap();
    office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    assert_eq!(office.balance(2027).pending, 1.0);
}

#[test]
fn vacation_must_stay_in_one_year() {
    let mut office = office();
    rejected(
        office.ask(from_to(Vacaciones, "2027-12-30", "2028-01-03")),
        ErrorCode::Invalid,
        "Las vacaciones deben estar dentro del mismo año",
    );
    office
        .ask(from_to(AsuntosPropios, "2027-12-30", "2028-01-03"))
        .unwrap();
}

#[test]
fn balance_counts_pending_and_half_days() {
    let mut office = office();
    office
        .register(from_to(Vacaciones, "2027-02-01", "2027-02-12"))
        .unwrap();
    office
        .ask(half(Vacaciones, "2027-03-01", HalfDay::Am))
        .unwrap();
    office
        .ask(from_to(AsuntosPropios, "2027-03-02", "2027-03-02"))
        .unwrap();
    assert_eq!(
        office.balance(2027),
        VacationBalance {
            allowance: 22.0,
            approved: 10.0,
            pending: 0.5,
            remaining: 11.5
        }
    );
    assert_eq!(office.balance(2028).remaining, 22.0);
    // Quedan 11,5: caben 11 días, pero no 12.
    rejected(
        office.ask(from_to(Vacaciones, "2027-04-05", "2027-04-20")),
        ErrorCode::Conflict,
        "No hay saldo de vacaciones suficiente: quedan 11,5 días y pides 12",
    );
    office
        .ask(from_to(Vacaciones, "2027-04-05", "2027-04-19"))
        .unwrap();
}

#[test]
fn approval_rechecks_balance() {
    let mut office = office();
    let group = office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-12"))
        .unwrap();
    office
        .app
        .db
        .execute(
            "update profiles set vacation_days_year = 9 where id = 'ana'",
            [],
        )
        .unwrap();
    rejected(
        office.review(&group, Decision::Aprobado),
        ErrorCode::Conflict,
        "No hay saldo de vacaciones suficiente: quedan 9 días y pide 10",
    );
    assert_eq!(office.balance(2027).pending, 10.0);
    office.review(&group, Decision::Rechazado).unwrap();
}

#[test]
fn cannot_review_twice() {
    let mut office = office();
    let group = office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    assert_eq!(office.review(&group, Decision::Aprobado).unwrap(), 1);
    rejected(
        office.review(&group, Decision::Rechazado),
        ErrorCode::Conflict,
        "La solicitud ya está revisada",
    );
    assert_eq!(
        office.review("nada", Decision::Aprobado).unwrap_err().code,
        ErrorCode::NotFound
    );
}

#[test]
fn employee_cancels_only_pending() {
    let mut office = office();
    let approved = office
        .register(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    let pending = office
        .ask(from_to(Vacaciones, "2027-02-02", "2027-02-03"))
        .unwrap();
    let other = {
        let (db, clock) = (&mut office.app.db, &office.app.clock);
        let new = from_to(Vacaciones, "2027-02-01", "2027-02-01");
        request_absence(db, clock, &office.admin, "admin", new).unwrap()
    };
    let cancel = |office: &mut Office, group: &str, admin: bool| {
        let actor = if admin { &office.admin } else { &office.ana };
        cancel_absence(&mut office.app.db, &office.app.clock, actor, group)
    };
    rejected(
        cancel(&mut office, &approved, false),
        ErrorCode::Conflict,
        "Solo puedes retirar solicitudes pendientes",
    );
    assert_eq!(
        cancel(&mut office, &other, false).unwrap_err().code,
        ErrorCode::NotFound
    );
    assert_eq!(cancel(&mut office, &pending, false).unwrap(), 2);
    assert_eq!(cancel(&mut office, &approved, true).unwrap(), 1);
    let deleted: i64 = office
        .app
        .db
        .query_row(
            "select count(*) from audit_logs where action = 'DELETE' and old_data is not null
               and new_data is null",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(deleted, 3);
}

#[test]
fn failed_range_saves_nothing() {
    let mut office = office();
    office
        .ask(from_to(AsuntosPropios, "2027-02-04", "2027-02-04"))
        .unwrap();
    let audits = office.app.count("audit_logs");
    // Los tres primeros días están libres; el cuarto, no.
    let result = office.ask(from_to(Vacaciones, "2027-02-01", "2027-02-05"));
    assert_eq!(result.unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(office.app.count("holidays"), 1);
    assert_eq!(office.app.count("audit_logs"), audits);
}

#[test]
fn employee_sees_own_absences_and_public_holidays() {
    let mut office = office();
    office.holiday("2027-01-06");
    office
        .ask(from_to(Vacaciones, "2027-02-01", "2027-02-01"))
        .unwrap();
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let other = from_to(Baja, "2027-02-02", "2027-02-02");
    request_absence(db, clock, &office.admin, "admin", other).unwrap();
    let seen = absence_year(&office.app.db, "ana", 2027).unwrap().days;
    let seen: Vec<_> = seen.iter().map(|row| row.holiday_date.as_str()).collect();
    assert_eq!(seen, ["2027-01-06", "2027-02-01"]);
    let team = team_absences(&office.app.db, "2027-02-01", "2027-02-28").unwrap();
    assert_eq!(team.len(), 2);
}

#[test]
fn public_holidays_are_unique_and_removable() {
    let mut office = office();
    office.holiday("2027-02-08");
    let (db, clock, admin) = (&mut office.app.db, &office.app.clock, &office.admin);
    rejected(
        add_public_holiday(db, clock, admin, "2027-02-08", "Otro"),
        ErrorCode::Conflict,
        "Ese día ya es festivo",
    );
    let id = absence_year(db, "ana", 2027).unwrap().days[0].id.clone();
    remove_public_holiday(db, clock, admin, &id).unwrap();
    let own = request_absence(
        db,
        clock,
        admin,
        "ana",
        from_to(Baja, "2027-02-08", "2027-02-08"),
    );
    let own = group_rows(db, &own.unwrap()).unwrap()[0].id.clone();
    // Una ausencia no se puede borrar por esta vía.
    let error = remove_public_holiday(db, clock, admin, &own).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}
