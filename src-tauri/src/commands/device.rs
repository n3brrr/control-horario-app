use tauri::{Runtime, State, WebviewWindow};

use crate::{autostart, error::AppError, state::AppState};

/// Lo mismo que el botón de cerrar de la ventana, que a pantalla completa no se ve.
/// Si hay un administrador, `lib.rs` no la cierra y pide su PIN.
#[tauri::command(async)]
pub fn request_close<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    window.close().map_err(AppError::internal)
}

#[tauri::command(async)]
pub fn autostart_enabled(state: State<'_, AppState>) -> Result<bool, AppError> {
    state.autostart.enabled()
}

#[tauri::command(async)]
pub fn set_autostart(state: State<'_, AppState>, enabled: bool) -> Result<(), AppError> {
    state.with_actor(|db, clock, actor| {
        autostart::change(db, clock, actor, state.autostart.as_ref(), enabled)
    })
}
