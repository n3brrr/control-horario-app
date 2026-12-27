//! Apertura de la base de datos y migraciones.

use std::{
    fs::{self, File, TryLockError},
    path::Path,
    time::Duration,
};

use rusqlite::{Connection, OpenFlags, config::DbConfig};
use rusqlite_migration::{M, Migrations};

use crate::{
    backup,
    error::{AppError, ErrorCode},
};

/// Solo se añaden al final. Una migración publicada no se edita.
pub(crate) const MIGRATIONS: &[M<'_>] = &[
    M::up(include_str!("migrations/0001_initial.sql")),
    M::up(include_str!("migrations/0002_month_reviews.sql")),
];

/// Abre la base de datos, la crea si no existe y aplica las migraciones pendientes.
/// Un archivo dañado o de una versión posterior se deja intacto.
pub fn open(path: &Path) -> Result<Connection, AppError> {
    open_with(path, MIGRATIONS)
}

/// Reserva los datos para esta ventana mientras viva el archivo devuelto. Otra app abierta
/// seguiría escribiendo en el archivo antiguo después de restaurar, y se perdería.
pub(crate) fn reserve(path: &Path) -> Result<File, AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(AppError::already_open()),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// Conexión aparte que solo lee, para copiar mientras se sigue fichando.
pub(crate) fn reader(path: &Path) -> Result<Connection, AppError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "query_only", true)?;
    Ok(db)
}

pub(crate) fn open_with(path: &Path, migrations: &[M<'_>]) -> Result<Connection, AppError> {
    if !path.try_exists()? {
        if has_leftovers(path)? {
            return Err(AppError::missing());
        }
        create(path, migrations)?;
    }
    open_existing(path, migrations)
}

/// Restos de una base de datos anterior: cambios sin volcar, copias previas a una migración
/// o copias de seguridad.
/// Crear otra encima mezclaría o escondería esos datos.
fn has_leftovers(path: &Path) -> Result<bool, AppError> {
    let (Some(parent), Some(name), Some(stem)) =
        (path.parent(), path.file_name(), path.file_stem())
    else {
        return Ok(false);
    };
    if !parent.try_exists()? {
        return Ok(false);
    }
    if !backup::list(&backup::local_folder(path))?.is_empty() {
        return Ok(true);
    }
    let name = name.to_string_lossy();
    let pending = [format!("{name}-wal"), format!("{name}-journal")];
    let copies = format!("{}.antes-de-v", stem.to_string_lossy());
    for file in fs::read_dir(parent)? {
        let file = file?.file_name();
        let file = file.to_string_lossy();
        if file.starts_with(&copies) || pending.iter().any(|name| *name == file) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Prepara el archivo con otro nombre para que nunca quede una base de datos a medias.
fn create(path: &Path, migrations: &[M<'_>]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let draft = path.with_extension("nueva.db");
    remove_if_present(&draft)?;

    let mut db = Connection::open(&draft)?;
    migrate(&mut db, migrations)?;
    db.close().map_err(|(_, error)| error)?;
    fs::rename(&draft, path)?;
    Ok(())
}

fn open_existing(path: &Path, migrations: &[M<'_>]) -> Result<Connection, AppError> {
    // SQLite trataría un archivo vacío como una base de datos nueva.
    if fs::metadata(path)?.len() == 0 {
        return Err(AppError::corrupt());
    }

    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_secs(5))?;
    // Hasta validar el archivo, cerrarlo no puede volcar el WAL sobre él.
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    check_integrity(&db)?;

    let current: u32 = db.query_row("pragma user_version", [], |row| row.get(0))?;
    let current = current as usize;
    if current > migrations.len() {
        return Err(AppError::new(
            ErrorCode::SchemaTooNew,
            "Los datos son de una versión más reciente de la app. Instala la última versión.",
        ));
    }
    if current < migrations.len() {
        copy_before_migrating(&db, path, migrations.len())?;
        migrate(&mut db, migrations)?;
    }

    configure(&db)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)?;
    Ok(db)
}

fn check_integrity(db: &Connection) -> Result<(), AppError> {
    let result: String = db.query_row("pragma quick_check(1)", [], |row| row.get(0))?;
    if result != "ok" {
        log::error!("quick_check: {result}");
        return Err(AppError::corrupt());
    }
    Ok(())
}

fn configure(db: &Connection) -> Result<(), AppError> {
    db.pragma_update(None, "journal_mode", "wal")?;
    // FULL: un fichaje confirmado sobrevive a un corte de luz.
    db.pragma_update(None, "synchronous", "full")?;
    db.pragma_update(None, "foreign_keys", true)?;
    // Sin esto, INSERT OR REPLACE borraría filas sin pasar por los triggers.
    db.pragma_update(None, "recursive_triggers", true)?;
    Ok(())
}

fn migrate(db: &mut Connection, migrations: &[M<'_>]) -> Result<(), AppError> {
    // SQLite no deja reconstruir una tabla referenciada con las claves activas. Cada
    // migración las comprueba al terminar y se deshace si deja alguna rota.
    db.pragma_update(None, "foreign_keys", false)?;
    let checked = migrations.iter().cloned().map(M::foreign_key_check);
    Migrations::new(checked.collect())
        .to_latest(db)
        .map_err(AppError::internal)
}

fn copy_before_migrating(db: &Connection, path: &Path, target: usize) -> Result<(), AppError> {
    let copy = path.with_extension(format!("antes-de-v{target}.db"));
    let draft = path.with_extension("copia.tmp");
    remove_if_present(&draft)?;
    db.execute("vacuum into ?1", [draft.to_string_lossy()])?;
    fs::rename(&draft, &copy)?;
    Ok(())
}

/// Borra un borrador propio que quedó de un intento interrumpido.
fn remove_if_present(draft: &Path) -> Result<(), AppError> {
    match fs::remove_file(draft) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
