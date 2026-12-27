use tauri::State;

use crate::{
    domain::alerts::{self, Attention},
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn attention(state: State<'_, AppState>) -> Result<Attention, AppError> {
    state.with_db(|db| alerts::attention(db, state.clock.as_ref()))
}
