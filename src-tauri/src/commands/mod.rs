//! Comandos que la interfaz puede llamar.
//!
//! Cada comando declara aquí quién puede usarlo y `dispatch` lo comprueba antes de
//! ejecutarlo. Un comando sin declarar no se puede llamar.

mod absences;
mod alerts;
mod audit;
mod auth;
mod backup;
mod corrections;
mod device;
mod months;
mod overtime;
mod punch;
mod reports;
mod shifts;
mod users;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{Manager, Runtime, State, ipc::Invoke};
use ts_rs::TS;

use crate::{
    domain::Role,
    error::AppError,
    session::{SessionKind, Use},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    /// Sin identificarse.
    Public,
    /// Cualquier sesión, también la de fichar, y siempre sobre sus propios datos.
    Session,
    /// Sesión completa: la de fichar no sirve.
    Personal,
    /// Sesión completa de un administrador.
    Admin,
    /// Como `Admin`, para datos que se refrescan solos: no renueva la sesión.
    AdminWatch,
    /// Como `Admin`, pero sin identificarse si no hay datos con los que hacerlo: están
    /// dañados, faltan o aún no se han creado.
    Rescue,
}

macro_rules! commands {
    ($($access:ident { $($module:ident :: $name:ident),* $(,)? })*) => {
        const ACCESS: &[(&str, Access)] = &[
            $($((stringify!($name), Access::$access),)*)*
        ];

        fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$($($module::$name),*),*]
        }
    };
}

commands! {
    Public {
        app::app_status,
        auth::new_recovery_code,
        auth::setup_first_admin,
        auth::lookup_code,
        auth::login,
        auth::logout,
        auth::check_recovery,
        auth::recover_admin,
        auth::close_app,
        device::request_close,
    }
    Session {
        auth::my_session,
        punch::punch,
        punch::clock_state,
        months::my_months_to_review,
    }
    Personal {
        auth::change_own_pin,
        punch::my_entries,
        corrections::request_correction,
        corrections::my_corrections,
        absences::my_absences,
        absences::request_absence,
        absences::cancel_absence,
        overtime::my_overtime,
        overtime::request_overtime,
        shifts::my_shifts,
        months::my_month,
        months::review_my_month,
        reports::my_work_record,
        reports::export_my_work_record,
        reports::save_export,
    }
    Admin {
        users::list_users,
        users::create_user,
        users::update_user,
        users::set_user_active,
        users::set_user_role,
        users::set_user_pin,
        corrections::pending_corrections,
        corrections::review_correction,
        corrections::list_entries,
        corrections::edit_entry,
        absences::user_absences,
        absences::team_absences,
        absences::pending_absences,
        absences::register_absence,
        absences::review_absence,
        absences::add_public_holiday,
        absences::remove_public_holiday,
        overtime::pending_overtime,
        overtime::review_overtime,
        overtime::register_overtime,
        overtime::weekly_excess,
        shifts::list_shifts,
        shifts::save_shift,
        shifts::delete_shift,
        shifts::copy_week,
        shifts::publish_week,
        shifts::week_adherence,
        months::load_month,
        months::months_overview,
        months::answer_month,
        audit::audit_page,
        audit::verify_records,
        reports::load_report,
        reports::load_work_record,
        reports::export_report,
        reports::export_work_record,
        backup::back_up_now,
        backup::export_everything,
        device::autostart_enabled,
        device::set_autostart,
    }
    AdminWatch {
        punch::team_status,
        punch::clock_alerts,
        alerts::attention,
        backup::backup_status,
    }
    Rescue {
        backup::choose_backup_folder,
        backup::list_backups,
        backup::choose_backup,
        backup::restore_backup,
    }
}

/// Nombre de todos los comandos, para comprobar que la matriz de permisos no olvida ninguno.
pub fn names() -> impl Iterator<Item = &'static str> {
    ACCESS.iter().map(|(name, _)| *name)
}

/// Único punto de entrada de la interfaz.
pub fn dispatch<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    let handler = handler::<R>();
    move |invoke| {
        let allowed = authorize(
            &invoke.message.webview_ref().state::<AppState>(),
            invoke.message.command(),
        );
        match allowed {
            Ok(()) => handler(invoke),
            Err(error) => {
                invoke.resolver.reject(error);
                true
            }
        }
    }
}

fn authorize(state: &AppState, command: &str) -> Result<(), AppError> {
    let access = ACCESS
        .iter()
        .find(|(name, _)| *name == command)
        .map(|(_, access)| *access)
        .ok_or_else(|| AppError::internal(format!("comando sin declarar: {command}")))?;
    if access == Access::Public || (access == Access::Rescue && state.needs_rescue()) {
        return Ok(());
    }
    let usage = match access {
        Access::AdminWatch => Use::Background,
        _ => Use::Active,
    };
    let clock = state.clock.as_ref();
    let role = state
        .with_db(|db| state.sessions.actor(db, clock, usage))?
        .role;
    let full = state.sessions.kind() == Some(SessionKind::App);
    let allowed = match access {
        Access::Public | Access::Session => true,
        Access::Personal => full,
        Access::Admin | Access::AdminWatch | Access::Rescue => full && role == Role::Admin,
    };
    if allowed {
        Ok(())
    } else {
        Err(AppError::forbidden())
    }
}

mod app {
    use super::*;

    #[tauri::command(async)]
    pub fn app_status(state: State<'_, AppState>) -> Result<AppStatus, AppError> {
        state.with_db(|db| read_status(db))
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct AppStatus {
    pub version: &'static str,
    pub schema_version: u32,
    pub needs_setup: bool,
}

fn read_status(db: &Connection) -> Result<AppStatus, AppError> {
    Ok(db.query_row(
        "select user_version, not exists (select 1 from profiles) from pragma_user_version",
        [],
        |row| {
            Ok(AppStatus {
                version: env!("CARGO_PKG_VERSION"),
                schema_version: row.get(0)?,
                needs_setup: row.get(1)?,
            })
        },
    )?)
}

#[cfg(test)]
mod tests;
