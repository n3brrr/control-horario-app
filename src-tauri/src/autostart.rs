//! Arranque automático al iniciar sesión en el sistema.

use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use serde_json::json;
use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::ManagerExt;

use crate::{
    clock::Clock,
    domain::{Actor, audit, begin},
    error::{AppError, ErrorCode},
};

const SETTING: &str = "autostart";

pub trait Autostart: Send + Sync {
    fn enabled(&self) -> Result<bool, AppError>;
    fn set(&self, enabled: bool) -> Result<(), AppError>;
}

/// Lo recuerda en memoria, sin cambiar nada en el sistema. Para las pruebas.
#[derive(Default)]
pub struct InMemory(AtomicBool);

impl Autostart for InMemory {
    fn enabled(&self) -> Result<bool, AppError> {
        Ok(self.0.load(Ordering::Relaxed))
    }
    fn set(&self, enabled: bool) -> Result<(), AppError> {
        self.0.store(enabled, Ordering::Relaxed);
        Ok(())
    }
}

/// En Linux es un archivo de `~/.config/autostart`; en Windows, una clave del registro.
pub struct SystemAutostart<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> Autostart for SystemAutostart<R> {
    fn enabled(&self) -> Result<bool, AppError> {
        self.0.autolaunch().is_enabled().map_err(failed)
    }
    fn set(&self, enabled: bool) -> Result<(), AppError> {
        let system = self.0.autolaunch();
        if enabled {
            system.enable()
        } else {
            system.disable()
        }
        .map_err(failed)
    }
}

pub(crate) fn failed(error: impl std::fmt::Display) -> AppError {
    log::error!("arranque automático: {error}");
    AppError::new(
        ErrorCode::File,
        "No se ha podido leer o cambiar el arranque automático. Comprueba los permisos de la carpeta personal.",
    )
}

pub fn change(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    system: &dyn Autostart,
    enabled: bool,
) -> Result<(), AppError> {
    let old = system.enabled()?;
    if old == enabled {
        return Ok(());
    }
    let tx = begin(db)?;
    audit::record(
        &tx,
        clock,
        Some(actor),
        "UPDATE",
        "settings",
        Some(SETTING),
        Some(json!({ SETTING: old })),
        Some(json!({ SETTING: enabled })),
    )?;
    // Antes de confirmar: si el sistema no lo permite, tampoco queda en la auditoría.
    system.set(enabled)?;
    tx.commit()?;
    Ok(())
}
