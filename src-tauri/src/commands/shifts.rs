use tauri::State;

use crate::{
    domain::shifts::{self, CopyResult, Shift, ShiftAdherence, ShiftInput},
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn my_shifts(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<Vec<Shift>, AppError> {
    state.with_actor(|db, _, actor| shifts::my_shifts(db, &actor.user_id, &from, &to))
}

#[tauri::command(async)]
pub fn list_shifts(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<Vec<Shift>, AppError> {
    state.with_db(|db| shifts::list_shifts(db, &from, &to))
}

/// Sin `id` crea el turno; con él, lo cambia.
#[tauri::command(async)]
pub fn save_shift(
    state: State<'_, AppState>,
    id: Option<String>,
    shift: ShiftInput,
) -> Result<Shift, AppError> {
    state.with_actor(|db, clock, actor| shifts::save_shift(db, clock, actor, id.as_deref(), shift))
}

#[tauri::command(async)]
pub fn delete_shift(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.with_actor(|db, clock, actor| shifts::delete_shift(db, clock, actor, &id))
}

#[tauri::command(async)]
pub fn copy_week(state: State<'_, AppState>, week_start: String) -> Result<CopyResult, AppError> {
    state.with_actor(|db, clock, actor| shifts::copy_week(db, clock, actor, &week_start))
}

#[tauri::command(async)]
pub fn publish_week(state: State<'_, AppState>, week_start: String) -> Result<u32, AppError> {
    state.with_actor(|db, clock, actor| shifts::publish_week(db, clock, actor, &week_start))
}

#[tauri::command(async)]
pub fn week_adherence(
    state: State<'_, AppState>,
    week_start: String,
) -> Result<Vec<ShiftAdherence>, AppError> {
    state.with_db(|db| shifts::week_adherence(db, state.clock.as_ref(), &week_start))
}
