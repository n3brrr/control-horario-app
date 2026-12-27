use tauri::State;

use crate::{
    domain::reports::{self, Report, WorkRecord},
    error::AppError,
    export::{self, SheetFormat, csv, save::save, xlsx},
    state::AppState,
};

/// Sin `user_id`, toda la plantilla.
#[tauri::command(async)]
pub fn load_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
    user_id: Option<String>,
) -> Result<Report, AppError> {
    let clock = state.clock.as_ref();
    state.with_db(|db| reports::load_report(db, clock, &from, &to, user_id.as_deref()))
}

#[tauri::command(async)]
pub fn load_work_record(
    state: State<'_, AppState>,
    user_id: String,
    year: u16,
) -> Result<WorkRecord, AppError> {
    state.with_db(|db| reports::load_work_record(db, state.clock.as_ref(), &user_id, year))
}

#[tauri::command(async)]
pub fn my_work_record(state: State<'_, AppState>, year: u16) -> Result<WorkRecord, AppError> {
    state.with_actor(|db, clock, actor| reports::load_work_record(db, clock, &actor.user_id, year))
}

// Los datos se leen antes de abrir el diálogo: mientras está abierto, se puede fichar.

#[tauri::command(async)]
pub fn export_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
    user_id: Option<String>,
    format: SheetFormat,
) -> Result<Option<String>, AppError> {
    let clock = state.clock.as_ref();
    let report =
        state.with_db(|db| reports::load_report(db, clock, &from, &to, user_id.as_deref()))?;
    let (bytes, extension) = match format {
        SheetFormat::Xlsx => (xlsx::tables(&export::report_tables(&report)?)?, "xlsx"),
        SheetFormat::Csv => (csv::table(&export::report_table(&report)?)?, "csv"),
    };
    let name = format!("fichajes_{from}_{to}.{extension}");
    save(state.dialogs.as_ref(), &name, &bytes)
}

fn export_record(state: &AppState, record: &WorkRecord) -> Result<Option<String>, AppError> {
    let bytes = xlsx::tables(&export::record_tables(record)?)?;
    let content = &record.content;
    let name = format!(
        "registro-jornada-{}-{}.xlsx",
        content.year, content.employee
    );
    save(state.dialogs.as_ref(), &name, &bytes)
}

#[tauri::command(async)]
pub fn export_work_record(
    state: State<'_, AppState>,
    user_id: String,
    year: u16,
) -> Result<Option<String>, AppError> {
    let clock = state.clock.as_ref();
    let record = state.with_db(|db| reports::load_work_record(db, clock, &user_id, year))?;
    export_record(&state, &record)
}

#[tauri::command(async)]
pub fn export_my_work_record(
    state: State<'_, AppState>,
    year: u16,
) -> Result<Option<String>, AppError> {
    let record = state.with_actor(|db, clock, actor| {
        reports::load_work_record(db, clock, &actor.user_id, year)
    })?;
    export_record(&state, &record)
}

/// Guarda un PDF hecho por la interfaz, el único archivo que no se genera en Rust.
#[tauri::command(async)]
pub fn save_export(
    state: State<'_, AppState>,
    bytes: Vec<u8>,
    suggested_name: String,
) -> Result<Option<String>, AppError> {
    if !bytes.starts_with(b"%PDF-") || !suggested_name.ends_with(".pdf") {
        return Err(AppError::invalid("Solo se pueden guardar archivos PDF"));
    }
    save(state.dialogs.as_ref(), &suggested_name, &bytes)
}
