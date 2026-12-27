use tauri::State;

use crate::{
    domain::months::{self, MonthAnswer, MonthOverview, MonthSummary},
    error::AppError,
    state::AppState,
};

/// También en la pantalla de fichar: solo dice qué meses propios faltan por revisar.
#[tauri::command(async)]
pub fn my_months_to_review(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state.with_actor(|db, clock, actor| months::months_to_review(db, clock, &actor.user_id))
}

#[tauri::command(async)]
pub fn my_month(state: State<'_, AppState>, month: String) -> Result<MonthSummary, AppError> {
    state.with_actor(|db, clock, actor| months::load_month(db, clock, &actor.user_id, &month))
}

#[tauri::command(async)]
pub fn review_my_month(
    state: State<'_, AppState>,
    answer: MonthAnswer,
) -> Result<MonthSummary, AppError> {
    state.with_actor(|db, clock, actor| months::review_month(db, clock, actor, answer))
}

#[tauri::command(async)]
pub fn load_month(
    state: State<'_, AppState>,
    user_id: String,
    month: String,
) -> Result<MonthSummary, AppError> {
    state.with_db(|db| months::load_month(db, state.clock.as_ref(), &user_id, &month))
}

#[tauri::command(async)]
pub fn months_overview(
    state: State<'_, AppState>,
    month: String,
) -> Result<Vec<MonthOverview>, AppError> {
    state.with_db(|db| months::months_overview(db, state.clock.as_ref(), &month))
}

#[tauri::command(async)]
pub fn answer_month(
    state: State<'_, AppState>,
    user_id: String,
    month: String,
    comment: String,
) -> Result<MonthSummary, AppError> {
    state.with_actor(|db, clock, actor| {
        months::answer_month(db, clock, actor, &user_id, &month, &comment)
    })
}
