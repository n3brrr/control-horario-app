use std::sync::Barrier;

use super::*;
use crate::{
    db,
    domain::{Role, chain::verify_chain},
    error::ErrorCode,
    testkit::{TestApp, madrid},
};
use Action::{BreakEnd, BreakStart, In, Out};

struct Day {
    app: TestApp,
    ana: Actor,
}

fn day() -> Day {
    let app = TestApp::new();
    let ana = app.user("ana", 1, Role::Employee);
    Day { app, ana }
}

impl Day {
    fn at(&mut self, when: &str, action: Action) -> Result<ClockState, AppError> {
        self.with_id(when, action, &new_id())
    }

    fn with_id(&mut self, when: &str, action: Action, id: &str) -> Result<ClockState, AppError> {
        self.app.clock.set(madrid(when));
        apply_punch(
            &mut self.app.db,
            &self.app.clock,
            &self.ana,
            action,
            id,
            Source::Kiosk,
        )
    }

    fn entry(&mut self, when: &str, action: Action) -> ClockEntry {
        self.at(when, action).unwrap().entry.unwrap()
    }
}

fn rejected(result: Result<ClockState, AppError>, message: &str) {
    let error = result.unwrap_err();
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Conflict, message)
    );
}

#[test]
fn full_day_with_break() {
    let mut day = day();
    day.at("2026-12-22 09:00", In).unwrap();
    assert_eq!(
        day.entry("2026-12-22 11:00", BreakStart).status,
        Status::Paused
    );
    assert_eq!(
        day.entry("2026-12-22 11:30", BreakEnd).status,
        Status::Working
    );
    let state = day.at("2026-12-22 17:00", Out).unwrap();
    let entry = state.entry.unwrap();
    assert_eq!(
        (entry.total_minutes, entry.total_break_minutes),
        (Some(450), 30)
    );
    assert_eq!(
        (entry.status, entry.work_date.as_str()),
        (Status::Off, "2026-12-22")
    );
    assert_eq!(state.breaks[0].duration_minutes, 30);
    assert_eq!(day.app.count("punch_events"), 4);
    let chain = verify_chain(&day.app.db).unwrap();
    assert_eq!(
        (chain.punch_events.rows, chain.punch_events.first_invalid),
        (4, None)
    );
    assert_eq!(chain.audit_logs.first_invalid, None);
}

#[test]
fn leaving_during_a_break_closes_it() {
    let mut day = day();
    day.at("2026-12-22 09:00", In).unwrap();
    day.at("2026-12-22 13:00", BreakStart).unwrap();
    let state = day.at("2026-12-22 14:00", Out).unwrap();
    let entry = state.entry.unwrap();
    assert_eq!(
        (entry.total_minutes, entry.total_break_minutes),
        (Some(240), 60)
    );
    assert_eq!(state.breaks[0].ended_at, entry.clock_out);
}

#[test]
fn second_entry_is_rejected() {
    let mut day = day();
    day.at("2026-12-22 09:00", In).unwrap();
    rejected(
        day.at("2026-12-22 09:01", In),
        "Ya tienes una jornada abierta",
    );
    // También si la abierta es de otro día.
    rejected(
        day.at("2026-12-23 09:00", In),
        "Ya tienes una jornada abierta",
    );
    assert_eq!(day.app.count("punch_events"), 1);
}

#[test]
fn entry_after_closing_the_same_day_is_rejected() {
    let mut day = day();
    day.at("2026-12-22 09:00", In).unwrap();
    day.at("2026-12-22 10:00", Out).unwrap();
    rejected(
        day.at("2026-12-22 16:00", In),
        "Ya existe un fichaje para ese día",
    );
    assert!(day.at("2026-12-23 09:00", In).is_ok());
}

#[test]
fn actions_without_open_entry_are_rejected() {
    let mut day = day();
    rejected(
        day.at("2026-12-22 09:00", BreakStart),
        "No hay una jornada activa",
    );
    rejected(day.at("2026-12-22 09:00", BreakEnd), "No estás en pausa");
    rejected(
        day.at("2026-12-22 09:00", Out),
        "No hay una jornada abierta",
    );
    assert_eq!(
        (day.app.count("punch_events"), day.app.count("audit_logs")),
        (0, 0)
    );
    day.at("2026-12-22 09:00", In).unwrap();
    rejected(day.at("2026-12-22 09:10", BreakEnd), "No estás en pausa");
    day.at("2026-12-22 09:20", BreakStart).unwrap();
    rejected(day.at("2026-12-22 09:30", BreakStart), "Ya estás en pausa");
}

#[test]
fn same_client_id_is_applied_once() {
    let mut day = day();
    let id = new_id();
    let first = day.with_id("2026-12-22 09:00", In, &id).unwrap();
    let again = day.with_id("2026-12-22 09:05", In, &id).unwrap();
    assert_eq!(first, again);
    assert_eq!(day.app.count("punch_events"), 1);
}

#[test]
fn client_id_of_another_user_is_rejected() {
    let mut day = day();
    let id = new_id();
    day.with_id("2026-12-22 09:00", In, &id).unwrap();
    day.ana = day.app.user("luis", 2, Role::Employee);
    rejected(
        day.with_id("2026-12-22 09:00", In, &id),
        "Identificador de fichaje en uso",
    );
    let error = day
        .with_id("2026-12-22 09:00", In, "no-es-un-uuid")
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Invalid);
    assert_eq!(day.app.count("punch_events"), 1);
}

fn night(from: &str, to: &str) -> (Option<u32>, String) {
    let mut day = day();
    day.at(from, In).unwrap();
    let entry = day.entry(to, Out);
    (entry.total_minutes, entry.work_date)
}

#[test]
fn night_shift_belongs_to_the_entry_date() {
    assert_eq!(
        night("2026-12-22 22:00", "2026-12-23 06:00"),
        (Some(480), "2026-12-22".into())
    );
}

#[test]
fn night_shift_when_summer_time_starts() {
    assert_eq!(
        night("2027-03-27 22:00", "2027-03-28 06:00"),
        (Some(420), "2027-03-27".into())
    );
}

#[test]
fn night_shift_when_summer_time_ends() {
    assert_eq!(
        night("2027-10-30 22:00", "2027-10-31 06:00"),
        (Some(540), "2027-10-30".into())
    );
}

#[test]
fn work_date_uses_madrid_not_utc() {
    let mut day = day();
    // 00:30 en Madrid todavía es el día anterior en UTC.
    assert_eq!(day.entry("2026-12-23 00:30", In).work_date, "2026-12-23");
}

#[test]
fn clock_moved_back_is_saved_and_flagged() {
    let mut day = day();
    day.at("2026-12-22 09:00", In).unwrap();
    let entry = day.entry("2026-12-22 08:00", Out);
    assert_eq!((entry.status, entry.total_minutes), (Status::Off, Some(0)));
    assert_eq!(
        day.app
            .count("punch_events where clock_suspect = 1 and action = 'out'"),
        1
    );
    // Con la hora ya estable, el siguiente fichaje no se marca.
    day.at("2026-12-23 09:00", In).unwrap();
    assert_eq!(day.app.count("punch_events where clock_suspect = 1"), 1);
}

#[test]
fn only_one_of_two_simultaneous_entries_wins() {
    let day = day();
    let path = day.app.dir.path().join("control-horario.db");
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let attempt = || {
            let mut db = db::open(&path).unwrap();
            barrier.wait();
            apply_punch(
                &mut db,
                &day.app.clock,
                &day.ana,
                In,
                &new_id(),
                Source::Kiosk,
            )
            .is_ok()
        };
        let (a, b) = (scope.spawn(attempt), scope.spawn(attempt));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|ok| **ok).count(), 1);
    assert_eq!(day.app.count("punch_events"), 1);
}

#[test]
fn current_state_prefers_the_open_entry() {
    let mut day = day();
    assert_eq!(
        current_state(&day.app.db, &day.app.clock, "ana")
            .unwrap()
            .entry,
        None
    );
    day.at("2026-12-22 22:00", In).unwrap();
    day.app.clock.set(madrid("2026-12-23 02:00"));
    let open = current_state(&day.app.db, &day.app.clock, "ana")
        .unwrap()
        .entry
        .unwrap();
    assert_eq!(open.work_date, "2026-12-22");
    day.at("2026-12-23 06:00", Out).unwrap();
    // Cerrada la de ayer, hoy no hay jornada.
    assert_eq!(
        current_state(&day.app.db, &day.app.clock, "ana")
            .unwrap()
            .entry,
        None
    );
}

#[test]
fn client_id_reused_for_another_action_is_rejected() {
    let mut day = day();
    let id = new_id();
    day.with_id("2026-12-22 09:00", In, &id).unwrap();
    rejected(
        day.with_id("2026-12-22 17:00", Out, &id),
        "Identificador de fichaje en uso",
    );
    assert_eq!(day.app.count("punch_events"), 1);
}

#[test]
fn team_status_shows_each_active_person_once() {
    let mut day = day();
    day.app.user("bea", 2, Role::Employee);
    day.app.user("carlos", 3, Role::Employee);
    day.app
        .db
        .execute("update profiles set active = 0 where id = 'carlos'", [])
        .unwrap();
    // Una noche abierta desde ayer sigue siendo el estado de hoy.
    day.at("2026-12-22 22:00", In).unwrap();
    day.at("2026-12-23 02:00", BreakStart).unwrap();
    let team = team_status(&day.app.db, &day.app.clock).unwrap();
    let summary: Vec<_> = team
        .iter()
        .map(|person| {
            let entry = person.clock.entry.as_ref();
            (person.profile.id.as_str(), entry.map(|e| e.status))
        })
        .collect();
    assert_eq!(summary, [("ana", Some(Status::Paused)), ("bea", None)]);
    assert_eq!(team[0].clock.breaks.len(), 1);
}
