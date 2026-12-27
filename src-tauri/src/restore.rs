//! Restauración de una copia. Se trabaja siempre sobre otro archivo: ni la copia elegida ni
//! los datos actuales cambian hasta que todo está comprobado.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::Connection;
use rusqlite_migration::M;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    backup::{self, Info},
    db,
    domain::{chain::verify_chain, punch::Action},
    error::{AppError, ErrorCode},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct LostPunch {
    pub full_name: String,
    pub user_code: u8,
    pub action: Action,
    pub occurred_at: String,
}

/// Lo que hay ahora y no está en la copia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Losses {
    pub punches: u32,
    pub changes: u32,
    /// Los más recientes, para reconocerlos.
    pub latest: Vec<LostPunch>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct BackupPreview {
    pub name: String,
    /// Vacío si el archivo no lo hizo la app como copia.
    pub created_at: Option<String>,
    pub company: String,
    pub employees: u32,
    pub punches: u32,
    pub last_punch_at: Option<String>,
    /// El registro ya había sido alterado cuando se hizo la copia.
    pub altered: bool,
    /// Vacío si los datos actuales no se pueden leer.
    pub losses: Option<Losses>,
}

/// Copia de trabajo, ya comprobada y en la versión actual.
#[derive(Debug)]
pub(crate) struct Prepared {
    pub db: Connection,
    path: PathBuf,
    info: Option<Info>,
    altered: bool,
}

fn side_file(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn damaged(error: AppError) -> AppError {
    match error.code {
        ErrorCode::DatabaseCorrupt => AppError::corrupt_backup(),
        _ => error,
    }
}

/// Valida `source` en una carpeta de trabajo propia, que se vacía antes.
pub(crate) fn prepare(
    source: &Path,
    folder: &Path,
    migrations: &[M<'_>],
) -> Result<Prepared, AppError> {
    clean(folder)?;
    let reading = |error: io::Error| AppError::file("leer la copia", &error);
    fs::create_dir_all(folder)?;
    let path = folder.join("restaurar.db");
    backup::copy_content(source, &path).map_err(reading)?;
    // Si alguien ha copiado a mano los datos, lo último puede estar en este otro archivo.
    let pending = side_file(source, "-wal");
    if pending.try_exists().map_err(reading)? {
        backup::copy_content(&pending, &side_file(&path, "-wal")).map_err(reading)?;
    }

    let (info, altered) = validate(&path, migrations.len()).map_err(damaged)?;
    let db = db::open_with(&path, migrations).map_err(damaged)?;
    backup::remove_info(&db)?;
    Ok(Prepared {
        db,
        path,
        info,
        altered,
    })
}

fn validate(path: &Path, version: usize) -> Result<(Option<Info>, bool), AppError> {
    if fs::metadata(path)?.len() == 0 {
        return Err(AppError::corrupt_backup());
    }
    let db = Connection::open(path)?;
    backup::check_integrity(&db)?;
    let (current, ours): (u32, bool) = db.query_row(
        "select user_version, (select count(*) from sqlite_master
           where type = 'table' and name in ('profiles', 'punch_events', 'audit_logs', 'settings')) = 4
         from pragma_user_version",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if !ours {
        return Err(AppError::invalid(
            "Ese archivo no es una copia de Control Horario.",
        ));
    }
    if current as usize > version {
        return Err(AppError::new(
            ErrorCode::SchemaTooNew,
            "La copia es de una versión más reciente de la app. Instala la última versión para restaurarla.",
        ));
    }
    let info = backup::info(&db)?;
    if let Some(info) = &info
        && backup::summarize(&db)? != info.summary
    {
        return Err(AppError::corrupt_backup());
    }
    let has_admin: bool = db.query_row(
        "select exists (select 1 from profiles where role = 'admin' and active = 1)",
        [],
        |row| row.get(0),
    )?;
    if !has_admin {
        return Err(AppError::invalid(
            "La copia no tiene ningún administrador, así que nadie podría entrar.",
        ));
    }
    let chain = verify_chain(&db)?;
    let altered =
        chain.punch_events.first_invalid.is_some() || chain.audit_logs.first_invalid.is_some();
    Ok((info, altered))
}

impl Prepared {
    pub fn created_at(&self) -> Option<&str> {
        self.info.as_ref().map(|info| info.created_at.as_str())
    }

    pub fn preview(
        &self,
        name: String,
        current: Option<&Connection>,
    ) -> Result<BackupPreview, AppError> {
        // Unos datos dañados no se pueden comparar, pero justo entonces hace falta restaurar.
        let losses = current.and_then(|db| readable(losses(db, &self.db)));
        Ok(self.db.query_row(
            "select (select count(*) from profiles where active = 1),
               (select count(*) from punch_events), (select max(occurred_at) from punch_events),
               coalesce((select value from settings where key = 'company_name'), '')",
            [],
            |row| {
                Ok(BackupPreview {
                    name,
                    created_at: self.created_at().map(Into::into),
                    employees: row.get(0)?,
                    punches: row.get(1)?,
                    last_punch_at: row.get(2)?,
                    company: row.get(3)?,
                    altered: self.altered,
                    losses,
                })
            },
        )?)
    }

    /// Cierra la copia de trabajo en un solo archivo y lo pone en lugar de los datos, que ya
    /// deben estar cerrados y guardados aparte.
    pub fn install(self, target: &Path) -> Result<(), AppError> {
        self.db.pragma_update(None, "journal_mode", "delete")?;
        self.db.close().map_err(|(_, error)| error)?;
        fs::File::options()
            .write(true)
            .open(&self.path)?
            .sync_all()?;
        // Un `-wal` anterior se mezclaría con los datos restaurados.
        for suffix in ["-wal", "-shm", "-journal"] {
            match fs::remove_file(side_file(target, suffix)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        fs::rename(&self.path, target)?;
        Ok(())
    }
}

/// Lo que se haya podido leer de unos datos que pueden estar dañados.
pub(crate) fn readable<T>(result: Result<T, AppError>) -> Option<T> {
    result
        .inspect_err(|error| log::error!("datos actuales: {error}"))
        .ok()
}

/// Fichajes y cambios de `current` que no están en `copy`.
pub(crate) fn losses(current: &Connection, copy: &Connection) -> Result<Losses, AppError> {
    let hashes = |db: &Connection, table: &str| -> Result<Vec<String>, AppError> {
        let mut statement = db.prepare(&format!("select hash from {table} order by seq desc"))?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    };
    let missing = |table: &str| -> Result<Vec<String>, AppError> {
        let saved: HashSet<String> = hashes(copy, table)?.into_iter().collect();
        let mut found = hashes(current, table)?;
        found.retain(|hash| !saved.contains(hash));
        Ok(found)
    };
    let punches = missing("punch_events")?;
    let mut statement = current.prepare(
        "select p.full_name, p.user_code, e.action, e.occurred_at
         from punch_events e join profiles p on p.id = e.user_id where e.hash = ?1",
    )?;
    let latest = punches.iter().take(10).map(|hash| {
        statement.query_row([hash], |row| {
            Ok(LostPunch {
                full_name: row.get(0)?,
                user_code: row.get(1)?,
                action: row.get(2)?,
                occurred_at: row.get(3)?,
            })
        })
    });
    let latest = latest.collect::<Result<_, _>>()?;
    let count = |rows: usize| u32::try_from(rows).unwrap_or(u32::MAX);
    Ok(Losses {
        punches: count(punches.len()),
        changes: count(missing("audit_logs")?.len()),
        latest,
    })
}

/// Guarda tal cual unos datos que no se pueden abrir, con todo lo que tengan al lado.
pub(crate) fn keep_broken(database: &Path, folder: &Path) -> Result<(), AppError> {
    let keeping = |error: io::Error| AppError::file("guardar los datos actuales", &error);
    for suffix in ["", "-wal", "-journal"] {
        let file = side_file(database, suffix);
        if !file.try_exists().map_err(keeping)? {
            continue;
        }
        fs::create_dir_all(folder).map_err(keeping)?;
        let name = file.file_name().unwrap_or_default();
        backup::publish(&file, &folder.join(name)).map_err(keeping)?;
    }
    Ok(())
}

/// Borra la carpeta de trabajo, que solo usa la restauración.
pub(crate) fn clean(folder: &Path) -> Result<(), AppError> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(AppError::file("vaciar la carpeta de trabajo", &error))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
