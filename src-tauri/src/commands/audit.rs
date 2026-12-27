use tauri::State;

use crate::{
    domain::{
        audit::{self, AuditPage},
        chain::{self, ChainReport},
    },
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn audit_page(state: State<'_, AppState>, page: u32) -> Result<AuditPage, AppError> {
    state.with_db(|db| audit::page(db, page))
}

/// Recalcula las huellas de los fichajes y de la auditoría.
#[tauri::command(async)]
pub fn verify_records(state: State<'_, AppState>) -> Result<ChainReport, AppError> {
    state.with_db(|db| chain::verify_chain(db))
}
