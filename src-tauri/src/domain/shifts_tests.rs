use super::*;
use crate::{
    domain::{
        Role,
        punch::{Action, Source, apply_punch},
    },
    error::ErrorCode,
    testkit::{TestApp, madrid},
};
use AdherenceStatus::{EarlyLeave, Excused, Late, Missing, Ok as OnTime, Pending};
use ShiftStatus::{Draft, Published};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Semana del lunes 21 de diciembre de 2026.
const WEEK: &str = "2026-12-21";

fn office() -> Office {
    let app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    Office { app, admin, ana }
}

fn shift(date: &str, start: &str, end: &str, status: ShiftStatus) -> ShiftInput {
    ShiftInput {
        user_id: "ana".into(),
        shift_date: date.into(),
        start_time: start.into(),
        end_time: end.into(),
        break_minutes: 30,
        location: "Tienda".into(),
        notes: String::new(),
        status,
    }
}

impl Office {
    fn save(&mut self, input: ShiftInput) -> Result<Shift, AppError> {
        save_shift(&mut self.app.db, &self.app.clock, &self.admin, None, input)
    }

    fn change(&mut self, id: &str, input: ShiftInput) -> Result<Shift, AppError> {
        save_shift(
            &mut self.app.db,
            &self.app.clock,
            &self.admin,
            Some(id),
            input,
        )
    }

    fn copy(&mut self, week: &str) -> CopyResult {
        copy_week(&mut self.app.db, &self.app.clock, &self.admin, week).unwrap()
    }

    fn week(&self, week: &str) -> Vec<Shift> {
        let end = parse_date(week).unwrap() + Days::new(6);
        list_shifts(&self.app.db, week, &end.to_string()).unwrap()
    }

    fn punch(&mut self, when: &str, action: Action) {
        self.app.clock.set(madrid(when));
        let (db, clock) = (&mut self.app.db, &self.app.clock);
        apply_punch(db, clock, &self.ana, action, &new_id(), Source::Kiosk).unwrap();
    }

    /// Estado, retraso y salida anticipada de cada turno publicado de la semana.
    fn adherence(&self, now: &str) -> Vec<(AdherenceStatus, u32, u32)> {
        self.app.clock.set(madrid(now));
        week_adherence(&self.app.db, &self.app.clock, WEEK)
            .unwrap()
            .into_iter()
            .map(|row| (row.status, row.late_minutes, row.early_leave_minutes))
            .collect()
    }
}

#[track_caller]
fn rejected<T: std::fmt::Debug>(result: Result<T, AppError>, code: ErrorCode, message: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (code, message));
}

#[test]
fn employee_sees_only_own_published() {
    let mut office = office();
    office
        .save(shift("2026-12-21", "09:00", "17:00", Published))
        .unwrap();
    let draft = office
        .save(shift("2026-12-22", "09:00", "17:00", Draft))
        .unwrap();
    let other = ShiftInput {
        user_id: "admin".into(),
        ..shift("2026-12-21", "09:00", "17:00", Published)
    };
    office.save(other).unwrap();
    let mine = |office: &Office| {
        my_shifts(&office.app.db, "ana", WEEK, "2026-12-27")
            .unwrap()
            .len()
    };
    assert_eq!(mine(&office), 1);
    assert_eq!(office.week(WEEK).len(), 3);
    office
        .change(&draft.id, shift("2026-12-22", "09:00", "17:00", Published))
        .unwrap();
    assert_eq!(mine(&office), 2);
}

#[test]
fn a_shift_knows_its_length() {
    let mut office = office();
    let night = office
        .save(shift("2026-12-21", "22:00", "06:00", Draft))
        .unwrap();
    assert_eq!(night.minutes, 450);
    assert_eq!(night.starts_at, "2026-12-21T21:00:00.000Z");
    assert_eq!(night.ends_at, "2026-12-22T05:00:00.000Z");
    // La noche en que se adelanta el reloj dura una hora menos.
    let spring = office
        .save(shift("2027-03-27", "22:00", "06:00", Draft))
        .unwrap();
    assert_eq!(spring.minutes, 390);
}

#[test]
fn rejects_overlap_across_midnight() {
    let mut office = office();
    let night = office
        .save(shift("2026-12-21", "22:00", "06:00", Draft))
        .unwrap();
    let message = "Se solapa con su turno del 21/12/2026 de 22:00 a 06:00";
    rejected(
        office.save(shift("2026-12-22", "05:59", "12:00", Draft)),
        ErrorCode::Conflict,
        message,
    );
    let morning = office
        .save(shift("2026-12-22", "06:00", "12:00", Draft))
        .unwrap();
    rejected(
        office.change(&morning.id, shift("2026-12-22", "05:00", "12:00", Draft)),
        ErrorCode::Conflict,
        message,
    );
    // Un turno no choca consigo mismo ni con el de otra persona.
    office
        .change(&night.id, shift("2026-12-21", "21:00", "06:00", Draft))
        .unwrap();
    let other = ShiftInput {
        user_id: "admin".into(),
        ..shift("2026-12-21", "22:00", "06:00", Draft)
    };
    office.save(other).unwrap();
}

#[test]
fn rejects_invalid_shifts() {
    let mut office = office();
    let mut long_break = shift("2026-12-21", "09:00", "10:00", Draft);
    long_break.break_minutes = 61;
    rejected(
        office.save(long_break),
        ErrorCode::Invalid,
        "La pausa no puede durar más que el turno",
    );
    rejected(
        office.save(shift("2026-12-21", "", "10:00", Draft)),
        ErrorCode::Invalid,
        "Indica una hora de inicio y de fin válidas",
    );
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    rejected(
        office.save(shift("2026-12-21", "09:00", "10:00", Draft)),
        ErrorCode::Conflict,
        "Está de baja: no se le pueden asignar turnos",
    );
    assert_eq!(office.app.count("shifts"), 0);
}

#[test]
fn copy_week_creates_drafts() {
    let mut office = office();
    office
        .save(shift("2026-12-14", "09:00", "17:00", Published))
        .unwrap();
    office
        .save(shift("2026-12-20", "22:00", "06:00", Published))
        .unwrap();
    office
        .save(shift("2026-12-13", "09:00", "17:00", Published))
        .unwrap();
    assert_eq!(
        office.copy(WEEK),
        CopyResult {
            created: 2,
            skipped: 0
        }
    );
    let copied = office.week(WEEK);
    let dates: Vec<_> = copied
        .iter()
        .map(|shift| shift.shift_date.as_str())
        .collect();
    assert_eq!(dates, ["2026-12-21", "2026-12-27"]);
    assert!(copied.iter().all(|shift| shift.status == Draft));
    assert_eq!(copied[0].location.as_deref(), Some("Tienda"));
}

#[test]
fn copy_week_twice_does_not_duplicate() {
    let mut office = office();
    office
        .save(shift("2026-12-14", "09:00", "17:00", Published))
        .unwrap();
    office
        .save(shift("2026-12-15", "09:00", "17:00", Published))
        .unwrap();
    office.copy(WEEK);
    assert_eq!(
        office.copy(WEEK),
        CopyResult {
            created: 0,
            skipped: 2
        }
    );
    assert_eq!(office.week(WEEK).len(), 2);
    let error = copy_week(
        &mut office.app.db,
        &office.app.clock,
        &office.admin,
        "2026-12-22",
    );
    rejected(error, ErrorCode::Invalid, "La semana debe empezar en lunes");
}

#[test]
fn publish_week_changes_only_drafts() {
    let mut office = office();
    office
        .save(shift("2026-12-21", "09:00", "17:00", Published))
        .unwrap();
    office
        .save(shift("2026-12-27", "09:00", "17:00", Draft))
        .unwrap();
    office
        .save(shift("2026-12-28", "09:00", "17:00", Draft))
        .unwrap();
    let audits = office.app.count("audit_logs");
    let publish = |office: &mut Office| {
        publish_week(&mut office.app.db, &office.app.clock, &office.admin, WEEK).unwrap()
    };
    assert_eq!(publish(&mut office), 1);
    assert_eq!(office.app.count("audit_logs"), audits + 1);
    assert_eq!(publish(&mut office), 0);
    assert!(
        office
            .week(WEEK)
            .iter()
            .all(|shift| shift.status == Published)
    );
    assert_eq!(office.week("2026-12-28")[0].status, Draft);
}

#[test]
fn deleting_a_shift_is_audited() {
    let mut office = office();
    let id = office
        .save(shift("2026-12-21", "09:00", "17:00", Draft))
        .unwrap()
        .id;
    delete_shift(&mut office.app.db, &office.app.clock, &office.admin, &id).unwrap();
    assert_eq!(office.app.count("shifts"), 0);
    let error = delete_shift(&mut office.app.db, &office.app.clock, &office.admin, &id);
    assert_eq!(error.unwrap_err().code, ErrorCode::NotFound);
    let last: String = office
        .app
        .db
        .query_row(
            "select action from audit_logs order by seq desc limit 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(last, "DELETE");
}

#[test]
fn adherence_detects_late_early_missing() {
    let mut office = office();
    for day in ["21", "22", "23", "24", "25"] {
        office
            .save(shift(
                &format!("2026-12-{day}"),
                "09:00",
                "17:00",
                Published,
            ))
            .unwrap();
    }
    office
        .save(shift("2026-12-26", "09:00", "17:00", Draft))
        .unwrap();
    office.punch("2026-12-21 09:10", Action::In);
    office.punch("2026-12-21 17:00", Action::Out);
    office.punch("2026-12-22 08:55", Action::In);
    office.punch("2026-12-22 16:45", Action::Out);
    office.punch("2026-12-24 09:00", Action::In);
    let expected = [
        (Late, 10, 0),
        (EarlyLeave, 0, 15),
        (Missing, 0, 0),
        (OnTime, 0, 0),
        (Pending, 0, 0),
    ];
    assert_eq!(office.adherence("2026-12-24 12:00"), expected);
}

#[test]
fn adherence_follows_a_night_shift_past_midnight() {
    let mut office = office();
    office
        .save(shift("2026-12-21", "22:00", "06:00", Published))
        .unwrap();
    office
        .save(shift("2026-12-22", "22:00", "06:00", Published))
        .unwrap();
    // La segunda noche llega pasadas las doce: la jornada es ya del día 23.
    office.punch("2026-12-21 21:58", Action::In);
    office.punch("2026-12-22 06:01", Action::Out);
    office.punch("2026-12-23 00:05", Action::In);
    office.punch("2026-12-23 05:30", Action::Out);
    let expected = [(OnTime, 0, 0), (Late, 125, 30)];
    assert_eq!(office.adherence("2026-12-23 12:00"), expected);
}

#[test]
fn a_punch_from_another_part_of_the_day_is_not_the_shift() {
    let mut office = office();
    office
        .save(shift("2026-12-21", "22:00", "06:00", Published))
        .unwrap();
    office.punch("2026-12-21 08:00", Action::In);
    office.punch("2026-12-21 14:00", Action::Out);
    office.punch("2026-12-22 09:00", Action::In);
    assert_eq!(office.adherence("2026-12-22 12:00"), [(Missing, 0, 0)]);
}

#[test]
fn an_approved_absence_is_not_a_missing_shift() {
    let mut office = office();
    for day in ["21", "22", "23"] {
        office
            .save(shift(
                &format!("2026-12-{day}"),
                "09:00",
                "17:00",
                Published,
            ))
            .unwrap();
    }
    for (day, half, status) in [
        ("21", "none", "aprobado"),
        ("22", "none", "pendiente"),
        ("23", "am", "aprobado"),
    ] {
        office
            .app
            .db
            .execute(
                "insert into holidays (id, holiday_date, name, type, status, user_id, half_day,
                   created_at)
                 values (?1, '2026-12-' || ?1, 'Baja', 'baja', ?3, 'ana', ?2, '')",
                [day, half, status],
            )
            .unwrap();
    }
    let states: Vec<_> = office
        .adherence("2026-12-24 09:00")
        .into_iter()
        .map(|(status, ..)| status)
        .collect();
    assert_eq!(states, [Excused, Missing, Missing]);
}
