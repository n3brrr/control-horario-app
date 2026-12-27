use tauri::State;

use crate::{
    error::AppError,
    restore::BackupPreview,
    state::{AppState, BackupStatus},
};

#[tauri::command(async)]
pub fn backup_status(state: State<'_, AppState>) -> Result<BackupStatus, AppError> {
    state.backup_status()
}

#[tauri::command(async)]
pub fn back_up_now(state: State<'_, AppState>) -> Result<BackupStatus, AppError> {
    state.back_up(true)?;
    state.backup_status()
}

#[tauri::command(async)]
pub fn choose_backup_folder(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    state.choose_backup_folder()
}

#[tauri::command(async)]
pub fn export_everything(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    state.export_everything()
}

#[tauri::command(async)]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state.list_backups()
}

/// Sin `name`, pregunta por un archivo.
#[tauri::command(async)]
pub fn choose_backup(
    state: State<'_, AppState>,
    name: Option<String>,
) -> Result<Option<BackupPreview>, AppError> {
    state.choose_backup(name.as_deref())
}

#[tauri::command(async)]
pub fn restore_backup(state: State<'_, AppState>, code: u8, pin: String) -> Result<(), AppError> {
    state.restore(code, &pin)
}
