use serde::Serialize;
use tauri::{Runtime, State, WebviewWindow};
use ts_rs::TS;

use crate::{
    domain::{
        auth::{self, LoginHint, Setup},
        users::{self, Profile},
    },
    error::AppError,
    session::SessionKind,
    state::AppState,
};

#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct SessionInfo {
    pub profile: Profile,
    pub kind: SessionKind,
}

#[tauri::command]
pub fn new_recovery_code() -> String {
    auth::new_recovery_code()
}

#[tauri::command(async)]
pub fn setup_first_admin(state: State<'_, AppState>, setup: Setup) -> Result<(), AppError> {
    state.with_db(|db| auth::setup_first_admin(db, state.clock.as_ref(), setup))?;
    // La empresa ya está creada: si esto falla, el aviso de copias pedirá elegir carpeta.
    if let Err(error) = state.apply_setup_folder() {
        log::error!("{error}");
    }
    Ok(())
}

#[tauri::command(async)]
pub fn lookup_code(state: State<'_, AppState>, code: u8) -> Result<LoginHint, AppError> {
    state.with_db(|db| auth::lookup_code(db, code))
}

#[tauri::command(async)]
pub fn login(
    state: State<'_, AppState>,
    code: u8,
    pin: String,
    kind: SessionKind,
) -> Result<SessionInfo, AppError> {
    // Un intento fallido tampoco debe dejar abierta la sesión de la persona anterior.
    state.sessions.end();
    state.with_db(|db| {
        let clock = state.clock.as_ref();
        let actor = auth::login(db, clock, code, &pin)?;
        let profile = users::get_user(db, &actor.user_id)?;
        state.sessions.start(clock, &actor.user_id, kind);
        Ok(SessionInfo { profile, kind })
    })
}

#[tauri::command(async)]
pub fn logout(state: State<'_, AppState>) {
    state.sessions.end();
}

#[tauri::command(async)]
pub fn my_session(state: State<'_, AppState>) -> Result<SessionInfo, AppError> {
    state.with_actor(|db, _, actor| {
        Ok(SessionInfo {
            profile: users::get_user(db, &actor.user_id)?,
            kind: state
                .sessions
                .kind()
                .ok_or_else(AppError::unauthenticated)?,
        })
    })
}

#[tauri::command(async)]
pub fn change_own_pin(
    state: State<'_, AppState>,
    current_pin: String,
    new_pin: String,
) -> Result<(), AppError> {
    state.with_actor(|db, clock, actor| {
        auth::change_own_pin(db, clock, actor, &current_pin, &new_pin)
    })
}

#[tauri::command(async)]
pub fn check_recovery(
    state: State<'_, AppState>,
    code: u8,
    recovery_code: String,
    new_pin: String,
) -> Result<(), AppError> {
    state.with_db(|db| auth::check_recovery(db, code, &recovery_code, &new_pin).map(drop))
}

#[tauri::command(async)]
pub fn recover_admin(
    state: State<'_, AppState>,
    code: u8,
    recovery_code: String,
    new_pin: String,
    next_code: String,
) -> Result<(), AppError> {
    state.with_db(|db| {
        let clock = state.clock.as_ref();
        auth::recover_admin(db, clock, code, &recovery_code, &new_pin, &next_code)
    })
}

/// Cierra la app. Alt+F4 y el botón de la ventana acaban pidiendo este PIN.
#[tauri::command(async)]
pub fn close_app<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    code: u8,
    pin: String,
) -> Result<(), AppError> {
    state.with_db(|db| auth::verify_admin(db, state.clock.as_ref(), code, &pin))?;
    window.destroy().map_err(AppError::internal)
}
