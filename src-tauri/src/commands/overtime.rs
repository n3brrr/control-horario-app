use tauri::State;

use crate::{
    domain::{
        Decision,
        overtime::{
            self, ExtraHours, OvertimeKind, OvertimeRecord, OvertimeSummary, PendingOvertime,
            WeeklyExcess,
        },
    },
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn my_overtime(state: State<'_, AppState>) -> Result<OvertimeSummary, AppError> {
    state.with_actor(|db, _, actor| overtime::overtime_summary(db, &actor.user_id))
}

#[tauri::command(async)]
pub fn request_overtime(
    state: State<'_, AppState>,
    hours: ExtraHours,
) -> Result<OvertimeRecord, AppError> {
    state.with_actor(|db, clock, actor| overtime::request_overtime(db, clock, actor, hours))
}

#[tauri::command(async)]
pub fn pending_overtime(state: State<'_, AppState>) -> Result<Vec<PendingOvertime>, AppError> {
    state.with_db(|db| overtime::pending_overtime(db))
}

#[tauri::command(async)]
pub fn review_overtime(
    state: State<'_, AppState>,
    id: String,
    decision: Decision,
) -> Result<OvertimeRecord, AppError> {
    state.with_actor(|db, clock, actor| overtime::review_overtime(db, clock, actor, &id, decision))
}

#[tauri::command(async)]
pub fn register_overtime(
    state: State<'_, AppState>,
    user_id: String,
    kind: OvertimeKind,
    hours: ExtraHours,
) -> Result<OvertimeRecord, AppError> {
    state.with_actor(|db, clock, actor| {
        overtime::register_overtime(db, clock, actor, &user_id, kind, hours)
    })
}

#[tauri::command(async)]
pub fn weekly_excess(state: State<'_, AppState>) -> Result<Vec<WeeklyExcess>, AppError> {
    state.with_db(|db| overtime::weekly_excess(db, state.clock.as_ref()))
}
