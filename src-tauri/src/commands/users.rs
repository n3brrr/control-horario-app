use tauri::State;

use crate::{
    domain::{
        Role,
        users::{self, NewUser, Profile, UserSettings},
    },
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn list_users(state: State<'_, AppState>) -> Result<Vec<Profile>, AppError> {
    state.with_db(|db| users::list_users(db))
}

#[tauri::command(async)]
pub fn create_user(state: State<'_, AppState>, user: NewUser) -> Result<Profile, AppError> {
    state.with_actor(|db, clock, actor| users::create_user(db, clock, actor, user))
}

#[tauri::command(async)]
pub fn update_user(
    state: State<'_, AppState>,
    user_id: String,
    settings: UserSettings,
) -> Result<Profile, AppError> {
    state.with_actor(|db, clock, actor| users::update_user(db, clock, actor, &user_id, settings))
}

#[tauri::command(async)]
pub fn set_user_active(
    state: State<'_, AppState>,
    user_id: String,
    active: bool,
) -> Result<Profile, AppError> {
    state.with_actor(|db, clock, actor| users::set_user_active(db, clock, actor, &user_id, active))
}

#[tauri::command(async)]
pub fn set_user_role(
    state: State<'_, AppState>,
    user_id: String,
    role: Role,
    pin: String,
) -> Result<Profile, AppError> {
    state
        .with_actor(|db, clock, actor| users::set_user_role(db, clock, actor, &user_id, role, &pin))
}

#[tauri::command(async)]
pub fn set_user_pin(
    state: State<'_, AppState>,
    user_id: String,
    pin: String,
) -> Result<Profile, AppError> {
    state.with_actor(|db, clock, actor| users::set_user_pin(db, clock, actor, &user_id, &pin))
}
