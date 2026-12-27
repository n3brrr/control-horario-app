use tauri::State;

use crate::{
    domain::{
        Decision,
        absences::{self, AbsenceYear, Holiday, NewAbsence},
    },
    error::AppError,
    state::AppState,
};

#[tauri::command(async)]
pub fn my_absences(state: State<'_, AppState>, year: i32) -> Result<AbsenceYear, AppError> {
    state.with_actor(|db, _, actor| absences::absence_year(db, &actor.user_id, year))
}

#[tauri::command(async)]
pub fn request_absence(
    state: State<'_, AppState>,
    absence: NewAbsence,
) -> Result<String, AppError> {
    state.with_actor(|db, clock, actor| {
        absences::request_absence(db, clock, actor, &actor.user_id, absence)
    })
}

#[tauri::command(async)]
pub fn cancel_absence(state: State<'_, AppState>, group_id: String) -> Result<u32, AppError> {
    state.with_actor(|db, clock, actor| absences::cancel_absence(db, clock, actor, &group_id))
}

#[tauri::command(async)]
pub fn user_absences(
    state: State<'_, AppState>,
    user_id: String,
    year: i32,
) -> Result<AbsenceYear, AppError> {
    state.with_db(|db| absences::absence_year(db, &user_id, year))
}

#[tauri::command(async)]
pub fn team_absences(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<Vec<Holiday>, AppError> {
    state.with_db(|db| absences::team_absences(db, &from, &to))
}

#[tauri::command(async)]
pub fn pending_absences(state: State<'_, AppState>) -> Result<Vec<Holiday>, AppError> {
    state.with_db(|db| absences::pending_absences(db))
}

#[tauri::command(async)]
pub fn register_absence(
    state: State<'_, AppState>,
    user_id: String,
    absence: NewAbsence,
) -> Result<String, AppError> {
    state.with_actor(|db, clock, actor| {
        absences::request_absence(db, clock, actor, &user_id, absence)
    })
}

#[tauri::command(async)]
pub fn review_absence(
    state: State<'_, AppState>,
    group_id: String,
    decision: Decision,
) -> Result<u32, AppError> {
    state.with_actor(|db, clock, actor| {
        absences::review_absence(db, clock, actor, &group_id, decision)
    })
}

#[tauri::command(async)]
pub fn add_public_holiday(
    state: State<'_, AppState>,
    date: String,
    name: String,
) -> Result<(), AppError> {
    state
        .with_actor(|db, clock, actor| absences::add_public_holiday(db, clock, actor, &date, &name))
}

#[tauri::command(async)]
pub fn remove_public_holiday(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.with_actor(|db, clock, actor| absences::remove_public_holiday(db, clock, actor, &id))
}
