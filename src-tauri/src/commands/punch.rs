use tauri::State;

use crate::{
    domain::punch::{self, Action, ClockAlert, ClockEntry, ClockState, TeamMember},
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn punch(
    state: State<'_, AppState>,
    action: Action,
    client_id: String,
) -> Result<ClockState, AppError> {
    state.with_actor(|db, clock, actor| {
        let kind = state
            .sessions
            .kind()
            .ok_or_else(AppError::unauthenticated)?;
        punch::apply_punch(db, clock, actor, action, &client_id, kind.source())
    })
}

#[tauri::command(async)]
pub fn clock_state(state: State<'_, AppState>) -> Result<ClockState, AppError> {
    state.with_actor(|db, clock, actor| punch::current_state(db, clock, &actor.user_id))
}

#[tauri::command(async)]
pub fn my_entries(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<Vec<ClockEntry>, AppError> {
    state.with_actor(|db, _, actor| punch::entries_between(db, &actor.user_id, &from, &to))
}

#[tauri::command(async)]
pub fn team_status(state: State<'_, AppState>) -> Result<Vec<TeamMember>, AppError> {
    state.with_db(|db| punch::team_status(db, state.clock.as_ref()))
}

#[tauri::command(async)]
pub fn clock_alerts(state: State<'_, AppState>) -> Result<Vec<ClockAlert>, AppError> {
    state.with_db(|db| punch::clock_alerts(db))
}
