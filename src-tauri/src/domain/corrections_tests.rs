use super::*;
use crate::{
    domain::{
        Role,
        punch::{Action, Source, apply_punch},
    },
    error::ErrorCode,
    testkit::{TestApp, madrid},
};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Ana trabajó el lunes 21 de 9:00 a 17:00 con una pausa de 30 minutos. Ahora es martes a las 20:00.
fn office() -> Office {
    let app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    let mut office = Office { app, admin, ana };
    office.punch("2026-12-21 09:00", Action::In);
    office.punch("2026-12-21 12:00", Action::BreakStart);
    office.punch("2026-12-21 12:30", Action::BreakEnd);
    office.punch("2026-12-21 17:00", Action::Out);
    office.app.clock.set(madrid("2026-12-22 20:00"));
    office
}

fn wanted(date: &str, from: &str, to: &str, breaks: i32) -> NewCorrection {
    NewCorrection {
        work_date: date.into(),
        clock_in: from.into(),
        clock_out: to.into(),
        break_minutes: breaks,
        reason: "Olvidé fichar".into(),
    }
}

impl Office {
    fn punch(&mut self, when: &str, action: Action) -> ClockEntry {
        self.app.clock.set(madrid(when));
        let (db, clock) = (&mut self.app.db, &self.app.clock);
        apply_punch(db, clock, &self.ana, action, &new_id(), Source::Kiosk)
            .unwrap()
            .entry
            .unwrap()
    }

    fn request(&mut self, wanted: NewCorrection) -> Result<Correction, AppError> {
        request_correction(&mut self.app.db, &self.app.clock, &self.ana, wanted)
    }

    fn review(&mut self, id: &str, decision: Decision) -> Result<Correction, AppError> {
        review_correction(
            &mut self.app.db,
            &self.app.clock,
            &self.admin,
            id,
            decision,
            "",
        )
    }

    fn approve(&mut self, wanted: NewCorrection) -> Result<Correction, AppError> {
        let id = self.request(wanted)?.id;
        self.review(&id, Decision::Aprobado)
    }

    fn day(&self, date: &str) -> ClockEntry {
        entry_on(&self.app.db, "ana", date).unwrap().unwrap()
    }

    fn edit(
        &mut self,
        date: &str,
        from: &str,
        to: Option<&str>,
        breaks: i32,
    ) -> Result<ClockEntry, AppError> {
        self.edit_because(date, from, to, breaks, "Revisado con Ana")
    }

    fn edit_because(
        &mut self,
        date: &str,
        from: &str,
        to: Option<&str>,
        breaks: i32,
        reason: &str,
    ) -> Result<ClockEntry, AppError> {
        let id = self.day(date).id;
        let edit = EntryEdit {
            clock_in: from.into(),
            clock_out: to.map(Into::into),
            break_minutes: breaks,
            reason: reason.into(),
        };
        edit_entry(&mut self.app.db, &self.app.clock, &self.admin, &id, edit)
    }

    fn last_audit(&self, table: &str) -> (Option<String>, String, String) {
        self.app
            .db
            .query_row(
                "select old_data, new_data, actor_id from audit_logs where table_name = ?1
                 order by seq desc limit 1",
                [table],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    }
}

#[track_caller]
fn rejected<T: std::fmt::Debug>(result: Result<T, AppError>, code: ErrorCode, message: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (code, message));
}

#[test]
fn approval_updates_entry_and_audits_old_value() {
    let mut office = office();
    let request = office
        .request(wanted(
            "2026-12-21",
            "2026-12-21T08:00",
            "2026-12-21T18:00",
            60,
        ))
        .unwrap();
    assert_eq!(request.status, RequestStatus::Pendiente);
    assert_eq!(office.day("2026-12-21").total_minutes, Some(450));

    let pending = pending_corrections(&office.app.db).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].full_name, "ana");
    assert_eq!(
        pending[0].current.as_ref().unwrap().total_minutes,
        Some(450)
    );

    let done = office.review(&request.id, Decision::Aprobado).unwrap();
    assert_eq!(done.status, RequestStatus::Aprobado);
    let day = office.day("2026-12-21");
    assert_eq!(
        (day.total_break_minutes, day.total_minutes),
        (60, Some(540))
    );
    assert_eq!(day.clock_in, "2026-12-21T07:00:00.000Z");
    assert_eq!(day.edit_reason.as_deref(), Some("Olvidé fichar"));
    assert!(pending_corrections(&office.app.db).unwrap().is_empty());

    let (old, new, actor) = office.last_audit("clock_entries");
    assert!(old.unwrap().contains("\"total_minutes\":450"));
    assert!(new.contains("\"total_minutes\":540") && new.contains("\"edited_by\":\"admin\""));
    assert_eq!(actor, "admin");
}

#[test]
fn approval_creates_missing_entry() {
    let mut office = office();
    office
        .approve(wanted(
            "2026-12-18",
            "2026-12-18T09:00",
            "2026-12-18T14:00",
            0,
        ))
        .unwrap();
    let day = office.day("2026-12-18");
    assert_eq!((day.status, day.source), (Status::Off, Source::Admin));
    assert_eq!(day.total_minutes, Some(300));
}

#[test]
fn a_night_shift_can_be_corrected() {
    let mut office = office();
    office
        .approve(wanted(
            "2026-12-18",
            "2026-12-18T22:00",
            "2026-12-19T06:00",
            30,
        ))
        .unwrap();
    assert_eq!(office.day("2026-12-18").total_minutes, Some(450));
}

#[test]
fn rejection_changes_nothing_and_keeps_the_note() {
    let mut office = office();
    let before = office.day("2026-12-21");
    let id = office
        .request(wanted(
            "2026-12-21",
            "2026-12-21T08:00",
            "2026-12-21T18:00",
            0,
        ))
        .unwrap()
        .id;
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let done = review_correction(
        db,
        clock,
        &office.admin,
        &id,
        Decision::Rechazado,
        " No consta ",
    )
    .unwrap();
    assert_eq!(done.review_note.as_deref(), Some("No consta"));
    assert_eq!(office.day("2026-12-21"), before);
    let mine = my_corrections(&office.app.db, "ana").unwrap();
    assert_eq!(mine[0].status, RequestStatus::Rechazado);
    assert!(my_corrections(&office.app.db, "admin").unwrap().is_empty());
}

#[test]
fn rejects_without_reason() {
    let mut office = office();
    let mut request = wanted("2026-12-21", "2026-12-21T08:00", "2026-12-21T18:00", 0);
    request.reason = "  ".into();
    let message = "Indica el motivo del cambio";
    rejected(office.request(request), ErrorCode::Invalid, message);
    let edit = office.edit_because("2026-12-21", "2026-12-21T08:00", None, 0, " ");
    rejected(edit, ErrorCode::Invalid, message);
}

#[test]
fn rejects_out_before_in() {
    let mut office = office();
    let message = "La salida debe ser posterior a la entrada";
    for out in ["2026-12-21T07:59", "2026-12-21T08:00"] {
        let request = wanted("2026-12-21", "2026-12-21T08:00", out, 0);
        rejected(office.request(request), ErrorCode::Invalid, message);
        let edit = office.edit("2026-12-21", "2026-12-21T08:00", Some(out), 0);
        rejected(edit, ErrorCode::Invalid, message);
    }
}

#[test]
fn rejects_other_dates_and_future_times() {
    let mut office = office();
    rejected(
        office.request(wanted(
            "2026-12-21",
            "2026-12-20T23:00",
            "2026-12-21T08:00",
            0,
        )),
        ErrorCode::Invalid,
        "La entrada debe ser del mismo día que la jornada",
    );
    rejected(
        office.request(wanted(
            "2026-12-22",
            "2026-12-22T09:00",
            "2026-12-22T20:01",
            0,
        )),
        ErrorCode::Invalid,
        "No se puede registrar una hora futura",
    );
    rejected(
        office.request(wanted("2026-12-22", "", "2026-12-22T20:01", 0)),
        ErrorCode::Invalid,
        "Indica una fecha y una hora válidas",
    );
}

#[test]
fn cannot_review_twice() {
    let mut office = office();
    let id = office
        .request(wanted(
            "2026-12-21",
            "2026-12-21T08:00",
            "2026-12-21T18:00",
            0,
        ))
        .unwrap()
        .id;
    office.review(&id, Decision::Aprobado).unwrap();
    for decision in [Decision::Aprobado, Decision::Rechazado] {
        rejected(
            office.review(&id, decision),
            ErrorCode::Conflict,
            "La solicitud ya está revisada",
        );
    }
}

#[test]
fn reopened_entry_is_working() {
    let mut office = office();
    let day = office
        .edit("2026-12-21", "2026-12-21T09:00", None, 30)
        .unwrap();
    assert_eq!(day.status, Status::Working);
    assert_eq!((day.clock_out, day.total_minutes), (None, None));
    // La jornada reabierta admite pausa y salida como cualquier otra.
    office.punch("2026-12-22 20:00", Action::BreakStart);
    office.punch("2026-12-22 20:10", Action::BreakEnd);
    let closed = office.punch("2026-12-22 20:30", Action::Out);
    assert_eq!(closed.total_break_minutes, 40);
}

#[test]
fn cannot_reopen_with_another_open_entry() {
    let mut office = office();
    office.punch("2026-12-22 20:00", Action::In);
    rejected(
        office.edit("2026-12-21", "2026-12-21T09:00", None, 30),
        ErrorCode::Conflict,
        "Ya hay otra jornada abierta. Ciérrala antes de reabrir esta.",
    );
}

#[test]
fn cannot_reopen_the_day_of_someone_inactive() {
    let mut office = office();
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    rejected(
        office.edit("2026-12-21", "2026-12-21T09:00", None, 30),
        ErrorCode::Conflict,
        "Está de baja: su jornada no se puede reabrir.",
    );
}

#[test]
fn days_of_one_person_cannot_overlap() {
    let mut office = office();
    let message = "Se solapa con otra jornada de la misma persona";
    rejected(
        office.approve(wanted(
            "2026-12-20",
            "2026-12-20T22:00",
            "2026-12-21T09:01",
            0,
        )),
        ErrorCode::Conflict,
        message,
    );
    office
        .approve(wanted(
            "2026-12-20",
            "2026-12-20T22:00",
            "2026-12-21T09:00",
            0,
        ))
        .unwrap();
}

#[test]
fn break_cannot_exceed_shift() {
    let mut office = office();
    let message = "La pausa no puede durar más que la jornada";
    rejected(
        office.request(wanted(
            "2026-12-21",
            "2026-12-21T09:00",
            "2026-12-21T10:00",
            61,
        )),
        ErrorCode::Invalid,
        message,
    );
    rejected(
        office.edit(
            "2026-12-21",
            "2026-12-21T09:00",
            Some("2026-12-21T10:00"),
            61,
        ),
        ErrorCode::Invalid,
        message,
    );
    rejected(
        office.edit(
            "2026-12-21",
            "2026-12-21T09:00",
            Some("2026-12-21T10:00"),
            -1,
        ),
        ErrorCode::Invalid,
        "La pausa no puede ser negativa",
    );
    let day = office.edit(
        "2026-12-21",
        "2026-12-21T09:00",
        Some("2026-12-21T10:00"),
        60,
    );
    assert_eq!(day.unwrap().total_minutes, Some(0));
}

#[test]
fn closing_a_paused_day_also_closes_its_break() {
    let mut office = office();
    office.punch("2026-12-22 08:00", Action::In);
    office.punch("2026-12-22 12:00", Action::BreakStart);
    office.app.clock.set(madrid("2026-12-22 20:00"));
    // Editar sin cerrarla la deja como estaba.
    let day = office
        .edit("2026-12-22", "2026-12-22T07:30", None, 0)
        .unwrap();
    assert_eq!(day.status, Status::Paused);
    office
        .edit(
            "2026-12-22",
            "2026-12-22T08:00",
            Some("2026-12-22T15:00"),
            20,
        )
        .unwrap();
    let ended: String = office
        .app
        .db
        .query_row(
            "select ended_at from breaks order by started_at desc limit 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ended, "2026-12-22T14:00:00.000Z");
    // Reabierta, se puede volver a pausar: no queda ninguna pausa a medias.
    office
        .edit("2026-12-22", "2026-12-22T08:00", None, 20)
        .unwrap();
    office.punch("2026-12-22 20:01", Action::BreakStart);
}

#[test]
fn an_untouched_time_keeps_its_seconds() {
    let mut office = office();
    office.punch("2026-12-22 08:00", Action::In);
    office
        .app
        .db
        .execute(
            "update clock_entries set clock_in = '2026-12-22T07:00:42.123Z' where work_date = '2026-12-22'",
            [],
        )
        .unwrap();
    office.app.clock.set(madrid("2026-12-22 20:00"));
    let day = office
        .edit(
            "2026-12-22",
            "2026-12-22T08:00",
            Some("2026-12-22T15:00"),
            0,
        )
        .unwrap();
    assert_eq!(day.clock_in, "2026-12-22T07:00:42.123Z");
}

#[test]
fn punch_events_unchanged_after_correction() {
    let mut office = office();
    let events = |office: &Office| -> Vec<String> {
        let mut statement = office
            .app
            .db
            .prepare("select seq || occurred_at || action || hash from punch_events order by seq")
            .unwrap();
        let rows = statement.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let before = events(&office);
    assert_eq!(before.len(), 4);
    office
        .approve(wanted(
            "2026-12-21",
            "2026-12-21T08:00",
            "2026-12-21T18:00",
            0,
        ))
        .unwrap();
    office
        .edit(
            "2026-12-21",
            "2026-12-21T09:00",
            Some("2026-12-21T17:00"),
            0,
        )
        .unwrap();
    assert_eq!(events(&office), before);
    let report = crate::domain::chain::verify_chain(&office.app.db).unwrap();
    assert_eq!(report.audit_logs.first_invalid, None);
    assert_eq!(report.punch_events.first_invalid, None);
}

#[test]
fn entries_can_be_filtered_by_person_and_date() {
    let mut office = office();
    office.punch("2026-12-22 20:00", Action::In);
    let list = |user: Option<&str>, from: Option<&str>, to: Option<&str>| {
        list_entries(&office.app.db, user, from, to)
            .unwrap()
            .into_iter()
            .map(|e| e.work_date)
            .collect::<Vec<_>>()
    };
    assert_eq!(list(None, None, None), ["2026-12-22", "2026-12-21"]);
    assert_eq!(list(Some("ana"), None, Some("2026-12-21")), ["2026-12-21"]);
    assert_eq!(list(Some("ana"), Some("2026-12-22"), None), ["2026-12-22"]);
    assert!(list(Some("admin"), None, None).is_empty());
}
