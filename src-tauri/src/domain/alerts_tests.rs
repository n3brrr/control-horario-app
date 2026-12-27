use super::*;
use crate::{
    domain::{
        Actor, Role,
        months::{MonthAnswer, MonthState, answer_month, load_month, review_month},
        overtime::{ExtraHours, OvertimeKind, register_overtime, request_overtime},
        punch::Action,
        shifts::{ShiftInput, ShiftStatus, save_shift},
    },
    testkit::{TestApp, madrid},
};

struct Office {
    app: TestApp,
    admin: Actor,
    ana: Actor,
}

/// Martes 22 de diciembre de 2026 a las 9:00.
fn office() -> Office {
    let app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let ana = app.user("ana", 2, Role::Employee);
    Office { app, admin, ana }
}

impl Office {
    fn at(&self, now: &str) -> Attention {
        self.app.clock.set(madrid(now));
        attention(&self.app.db, &self.app.clock).unwrap()
    }

    fn shift(&mut self, date: &str, start: &str, end: &str, status: ShiftStatus) {
        let input = ShiftInput {
            user_id: "ana".into(),
            shift_date: date.into(),
            start_time: start.into(),
            end_time: end.into(),
            break_minutes: 0,
            location: String::new(),
            notes: String::new(),
            status,
        };
        save_shift(&mut self.app.db, &self.app.clock, &self.admin, None, input).unwrap();
    }

    fn absent(&self, date: &str, half: &str, status: &str) {
        self.app
            .db
            .execute(
                "insert into holidays (id, holiday_date, name, type, status, user_id, half_day,
                   group_id, created_at)
                 values (?1 || ?2, ?1, 'Vacaciones', 'vacaciones', ?3, 'ana', ?2, ?1, ?1)",
                (date, half, status),
            )
            .unwrap();
    }

    fn missing(&self, now: &str) -> usize {
        self.at(now).missing_shifts.len()
    }

    fn overtime(&mut self, kind: OvertimeKind, date: &str, hours: i32) {
        let extra = ExtraHours {
            work_date: date.into(),
            minutes: hours * 60,
            note: String::new(),
        };
        let (db, clock) = (&mut self.app.db, &self.app.clock);
        register_overtime(db, clock, &self.admin, "ana", kind, extra).unwrap();
    }

    fn limits(&self, now: &str) -> Vec<(LimitKind, u32, u32)> {
        self.at(now)
            .limits
            .into_iter()
            .map(|limit| (limit.kind, limit.minutes, limit.limit_minutes))
            .collect()
    }
}

#[test]
fn a_quiet_day_has_nothing_to_show() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-12-21 09:00", "2026-12-21 17:00", 30);
    assert_eq!(office.at("2026-12-22 09:00"), Attention::default());
}

#[test]
fn requests_are_counted_once() {
    let mut office = office();
    // Una ausencia de dos días es una sola solicitud.
    office.absent("2027-02-01", "none", "pendiente");
    office
        .app
        .db
        .execute(
            "insert into holidays select 'otro', '2027-02-02', name, type, status, user_id,
               half_day, group_id, note, created_by, created_at from holidays",
            [],
        )
        .unwrap();
    let extra = ExtraHours {
        work_date: "2026-12-21".into(),
        minutes: 30,
        note: String::new(),
    };
    request_overtime(&mut office.app.db, &office.app.clock, &office.ana, extra).unwrap();
    let attention = office.at("2026-12-22 09:00");
    assert_eq!((attention.absences, attention.overtime), (1, 1));
    assert_eq!(attention.count, 2);
}

#[test]
fn an_entry_open_for_16_hours_needs_attention() {
    let mut office = office();
    office.app.clock.set(madrid("2026-12-21 22:00"));
    office.app.punch(&office.ana, Action::In);
    assert!(office.at("2026-12-22 13:59").open_entries.is_empty());
    let attention = office.at("2026-12-22 14:00");
    assert_eq!(attention.open_entries[0].work_date, "2026-12-21");
    assert_eq!(attention.count, 1);
}

#[test]
fn a_shift_without_punch_warns_after_15_minutes() {
    let mut office = office();
    office.shift("2026-12-22", "09:00", "17:00", ShiftStatus::Published);
    assert_eq!(office.missing("2026-12-22 09:14"), 0);
    assert_eq!(office.missing("2026-12-22 09:15"), 1);
    office.app.punch(&office.ana, Action::In);
    assert_eq!(office.missing("2026-12-22 09:20"), 0);
}

#[test]
fn a_missing_shift_is_shown_until_the_next_day_ends() {
    let mut office = office();
    office.shift("2026-12-22", "22:00", "06:00", ShiftStatus::Published);
    assert_eq!(office.missing("2026-12-23 03:00"), 1);
    assert_eq!(office.missing("2026-12-23 23:59"), 1);
    assert_eq!(office.missing("2026-12-24 00:00"), 0);
}

#[test]
fn drafts_and_people_who_left_do_not_warn() {
    let mut office = office();
    office.shift("2026-12-22", "09:00", "12:00", ShiftStatus::Draft);
    assert_eq!(office.missing("2026-12-22 10:00"), 0);
    office.shift("2026-12-22", "13:00", "17:00", ShiftStatus::Published);
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    assert_eq!(office.missing("2026-12-22 14:00"), 0);
}

#[test]
fn only_an_approved_whole_day_silences_a_shift() {
    for (half, status, at_ten, at_two) in [
        ("none", "aprobado", 0, 0),
        ("none", "pendiente", 1, 1),
        // De 9:00 a 17:00, media mañana libre retrasa el aviso hasta las 13:15.
        ("am", "aprobado", 0, 1),
        ("pm", "aprobado", 1, 1),
    ] {
        let mut office = office();
        office.shift("2026-12-22", "09:00", "17:00", ShiftStatus::Published);
        office.absent("2026-12-22", half, status);
        let seen = (
            office.missing("2026-12-22 10:00"),
            office.missing("2026-12-22 14:00"),
        );
        assert_eq!(seen, (at_ten, at_two), "{half} {status}");
    }
    // Un turno publicado en festivo es trabajo previsto.
    let mut office = office();
    office.shift("2026-12-25", "09:00", "17:00", ShiftStatus::Published);
    office
        .app
        .db
        .execute(
            "insert into holidays (id, holiday_date, name, created_at, status)
             values ('navidad', '2026-12-25', 'Navidad', '', 'aprobado')",
            [],
        )
        .unwrap();
    assert_eq!(office.missing("2026-12-25 10:00"), 1);
}

#[test]
fn a_disputed_month_stays_until_answered() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-07-10 09:00", "2026-07-10 17:00", 0);
    office.app.clock.set(madrid("2026-12-22 09:00"));
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let fingerprint = load_month(db, clock, "ana", "2026-07").unwrap().fingerprint;
    let answer = MonthAnswer {
        month: "2026-07".into(),
        fingerprint,
        agree: false,
        comment: "Falta una hora".into(),
    };
    review_month(db, clock, &office.ana, answer).unwrap();
    assert_eq!(office.at("2027-03-01 09:00").disputed_months.len(), 1);
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    answer_month(db, clock, &office.admin, "ana", "2026-07", "Revisado").unwrap();
    assert!(office.at("2027-03-01 09:00").disputed_months.is_empty());
}

/// Ana no está conforme con julio y después cambia algo de ese mes.
fn changed_after_dispute() -> Office {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-07-10 09:00", "2026-07-10 17:00", 0);
    office.app.clock.set(madrid("2026-12-22 09:00"));
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let answer = MonthAnswer {
        month: "2026-07".into(),
        fingerprint: load_month(db, clock, "ana", "2026-07").unwrap().fingerprint,
        agree: false,
        comment: "Falta una hora".into(),
    };
    review_month(db, clock, &office.ana, answer).unwrap();
    office.overtime(OvertimeKind::Compensacion, "2026-07-20", 1);
    office
}

#[test]
fn a_change_does_not_hide_a_dispute() {
    let mut office = changed_after_dispute();
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    assert_eq!(office.at("2026-12-22 09:00").disputed_months.len(), 1);
    let (db, clock) = (&mut office.app.db, &office.app.clock);
    let month = answer_month(db, clock, &office.admin, "ana", "2026-07", "Revisado").unwrap();
    // La respuesta no equivale a que Ana haya visto el resumen nuevo.
    assert_eq!(month.state, MonthState::Changed);
    assert!(office.at("2026-12-22 09:00").disputed_months.is_empty());
}

#[test]
fn limits_of_people_who_left_are_not_shown() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-12-21 08:00", "2026-12-21 18:00", 0);
    assert_eq!(office.limits("2026-12-22 09:00").len(), 1);
    office
        .app
        .db
        .execute("update profiles set active = 0 where id = 'ana'", [])
        .unwrap();
    assert!(office.limits("2026-12-22 09:00").is_empty());
}

#[test]
fn half_a_day_off_only_covers_its_half() {
    for (start, end, half, warns) in [
        ("16:00", "22:00", "pm", false),
        ("16:00", "22:00", "am", true),
        ("22:00", "06:00", "pm", false),
        ("08:00", "14:00", "am", false),
        ("08:00", "14:00", "pm", true),
    ] {
        let mut office = office();
        office.shift("2026-12-22", start, end, ShiftStatus::Published);
        office.absent("2026-12-22", half, "aprobado");
        let after = format!("2026-12-22 {}:20", &start[..2]);
        assert_eq!(office.missing(&after), usize::from(warns), "{start} {half}");
    }
}

#[test]
fn twelve_hours_of_rest_are_measured_in_real_time() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-12-20 14:00", "2026-12-20 21:01", 0);
    office
        .app
        .day(&office.ana, "2026-12-21 09:00", "2026-12-21 10:00", 0);
    assert_eq!(
        office.limits("2026-12-22 09:00"),
        [(LimitKind::Rest, 719, 720)]
    );
    // El aviso se retira solo.
    assert_eq!(office.limits("2027-01-04 09:00").len(), 1);
    assert!(office.limits("2027-01-05 09:00").is_empty());

    // De 21:00 a 9:00 parecen 12 h, pero esa noche se adelanta el reloj.
    let mut office = self::office();
    office
        .app
        .day(&office.ana, "2027-03-27 14:00", "2027-03-27 21:00", 0);
    office
        .app
        .day(&office.ana, "2027-03-28 09:00", "2027-03-28 10:00", 0);
    assert_eq!(
        office.limits("2027-03-29 09:00"),
        [(LimitKind::Rest, 660, 720)]
    );
}

#[test]
fn more_than_nine_hours_a_day_is_shown_but_does_not_count_as_pending() {
    let mut office = office();
    office
        .app
        .day(&office.ana, "2026-12-20 08:00", "2026-12-20 17:00", 0);
    assert!(office.limits("2026-12-22 09:00").is_empty());
    office
        .app
        .day(&office.ana, "2026-12-21 08:00", "2026-12-21 17:01", 0);
    let attention = office.at("2026-12-22 09:00");
    assert_eq!(attention.limits[0].kind, LimitKind::LongDay);
    assert_eq!((attention.limits[0].minutes, attention.count), (541, 0));
}

#[test]
fn yearly_overtime_warns_at_80_percent() {
    let mut office = office();
    office.overtime(OvertimeKind::Extra, "2026-03-02", 63);
    assert!(office.limits("2026-12-22 09:00").is_empty());
    office.overtime(OvertimeKind::Extra, "2026-10-01", 1);
    let warned = [(LimitKind::YearlyOvertime, 64 * 60, 80 * 60)];
    assert_eq!(office.limits("2026-12-22 09:00"), warned);
    assert!(office.limits("2027-01-01 00:00").is_empty(), "otro año");
}

#[test]
fn only_rest_within_four_months_discounts_overtime() {
    let mut office = office();
    office.overtime(OvertimeKind::Extra, "2026-03-02", 70);
    // Antes de hacerla, o pasados cuatro meses, no descuenta.
    office.overtime(OvertimeKind::Compensacion, "2026-03-01", 10);
    office.overtime(OvertimeKind::Compensacion, "2026-07-03", 10);
    assert_eq!(office.limits("2026-12-22 09:00")[0].1, 70 * 60);
    office.overtime(OvertimeKind::Compensacion, "2026-07-02", 5);
    assert_eq!(office.limits("2026-12-22 09:00")[0].1, 65 * 60);
    office.overtime(OvertimeKind::Compensacion, "2026-05-02", 2);
    assert!(office.limits("2026-12-22 09:00").is_empty());
}

#[test]
fn shorter_weeks_have_a_lower_limit() {
    let mut office = office();
    office
        .app
        .db
        .execute("update profiles set weekly_hours = 20 where id = 'ana'", [])
        .unwrap();
    office.overtime(OvertimeKind::Extra, "2026-03-02", 32);
    let warned = [(LimitKind::YearlyOvertime, 32 * 60, 40 * 60)];
    assert_eq!(office.limits("2026-12-22 09:00"), warned);
}
