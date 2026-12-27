use tauri::State;

use crate::{
    domain::{
        Decision,
        corrections::{self, Correction, EntryEdit, NewCorrection, PendingCorrection},
        punch::ClockEntry,
    },
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn request_correction(
    state: State<'_, AppState>,
    correction: NewCorrection,
) -> Result<Correction, AppError> {
    state.with_actor(|db, clock, actor| {
        corrections::request_correction(db, clock, actor, correction)
    })
}

#[tauri::command(async)]
pub fn my_corrections(state: State<'_, AppState>) -> Result<Vec<Correction>, AppError> {
    state.with_actor(|db, _, actor| corrections::my_corrections(db, &actor.user_id))
}

#[tauri::command(async)]
pub fn pending_corrections(state: State<'_, AppState>) -> Result<Vec<PendingCorrection>, AppError> {
    state.with_db(|db| corrections::pending_corrections(db))
}

#[tauri::command(async)]
pub fn review_correction(
    state: State<'_, AppState>,
    id: String,
    decision: Decision,
    note: String,
) -> Result<Correction, AppError> {
    state.with_actor(|db, clock, actor| {
        corrections::review_correction(db, clock, actor, &id, decision, &note)
    })
}

#[tauri::command(async)]
pub fn list_entries(
    state: State<'_, AppState>,
    user_id: Option<String>,
    from: Option<String>,
    to: Option<String>,
) -> Result<Vec<ClockEntry>, AppError> {
    state.with_db(|db| {
        corrections::list_entries(db, user_id.as_deref(), from.as_deref(), to.as_deref())
    })
}

#[tauri::command(async)]
pub fn edit_entry(
    state: State<'_, AppState>,
    id: String,
    edit: EntryEdit,
) -> Result<ClockEntry, AppError> {
    state.with_actor(|db, clock, actor| corrections::edit_entry(db, clock, actor, &id, edit))
}
