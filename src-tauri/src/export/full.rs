//! Copia completa: una carpeta con la base de datos, un CSV por tabla y un manifiesto.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use chrono_tz::Europe::Madrid;
use rusqlite::{Connection, types::ValueRef};
use serde::Serialize;

use super::csv;
use crate::{
    backup::{self, Info},
    clock::Clock,
    domain::auth::RECOVERY_KEY,
    error::AppError,
};

const DATABASE: &str = "control-horario.db";
const HIDDEN: &str = "(no se exporta)";

#[derive(Serialize)]
struct Manifest {
    aplicacion: &'static str,
    version: &'static str,
    creado: String,
    /// Filas de cada tabla en la base de datos y en su CSV.
    filas: BTreeMap<String, u32>,
    ultima_huella_fichajes: String,
    ultima_huella_auditoria: String,
    archivos: BTreeMap<String, Fingerprint>,
}

#[derive(Serialize)]
struct Fingerprint {
    bytes: u64,
    sha256: String,
}

/// Todo sale de la misma copia ya comprobada, así que los archivos son coherentes entre sí.
/// La carpeta recibe su nombre al final: una a medias no se confunde con una completa.
pub(crate) fn export(
    db: &Connection,
    clock: &dyn Clock,
    parent: &Path,
) -> Result<PathBuf, AppError> {
    let name = clock
        .now()
        .with_timezone(&Madrid)
        .format("control-horario-completa-%Y-%m-%d-%H%M%S")
        .to_string();
    let target = parent.join(&name);
    let draft = parent.join(format!("{name}.parcial"));
    let failed = |error: std::io::Error| AppError::file("guardar la copia completa", &error);
    if target.exists() {
        return Err(AppError::conflict(
            "Ya existe una copia completa con ese nombre. Vuelve a intentarlo.",
        ));
    }
    fs::create_dir(&draft).map_err(failed)?;
    let result = fill(db, clock, &draft).and_then(|()| fs::rename(&draft, &target).map_err(failed));
    if let Err(error) = result {
        // Es la carpeta que se acaba de crear aquí mismo.
        if let Err(error) = fs::remove_dir_all(&draft) {
            log::error!("{error}");
        }
        return Err(error);
    }
    Ok(target)
}

fn fill(db: &Connection, clock: &dyn Clock, folder: &Path) -> Result<(), AppError> {
    let failed = |error: std::io::Error| AppError::file("guardar la copia completa", &error);
    let database = folder.join(DATABASE);
    let info = backup::snapshot(db, clock, &database)?;
    backup::check(&database, &info)?;

    let copy = backup::read_only(&database)?;
    let mut files = vec![DATABASE.to_owned()];
    for table in backup::tables(&copy)? {
        let name = format!("{table}.csv");
        fs::write(folder.join(&name), table_csv(&copy, &table)?).map_err(failed)?;
        files.push(name);
    }
    let Info {
        created_at,
        summary,
    } = info;
    let manifest = Manifest {
        aplicacion: "Control Horario",
        version: env!("CARGO_PKG_VERSION"),
        creado: created_at,
        filas: summary.rows,
        ultima_huella_fichajes: summary.last_punch,
        ultima_huella_auditoria: summary.last_audit,
        archivos: files
            .into_iter()
            .map(|name| {
                let path = folder.join(&name);
                let print = Fingerprint {
                    bytes: fs::metadata(&path)?.len(),
                    sha256: backup::file_hash(&path)?,
                };
                Ok((name, print))
            })
            .collect::<std::io::Result<_>>()
            .map_err(failed)?,
    };
    let text = serde_json::to_vec_pretty(&manifest).map_err(AppError::internal)?;
    fs::write(folder.join("manifiesto.json"), text).map_err(failed)
}

/// Tabla tal cual, sin la huella del PIN y con el código de recuperación oculto.
fn table_csv(db: &Connection, table: &str) -> Result<Vec<u8>, AppError> {
    let filter = if table == "settings" {
        "where key <> 'backup_info'"
    } else {
        ""
    };
    let mut statement = db.prepare(&format!(
        "select * from \"{table}\" {filter} order by rowid"
    ))?;
    let names: Vec<String> = statement.column_names().map(Into::into).collect();
    let shown: Vec<usize> = (0..names.len())
        .filter(|i| names[*i] != "pin_hash")
        .collect();
    let headers: Vec<&str> = shown.iter().map(|i| names[*i].as_str()).collect();
    let rows = statement
        .query_map([], |row| {
            let mut cells = Vec::with_capacity(shown.len());
            for index in &shown {
                cells.push(match row.get_ref(*index)? {
                    ValueRef::Null => String::new(),
                    ValueRef::Integer(number) => number.to_string(),
                    // Coma decimal, como la espera una hoja de cálculo en español.
                    ValueRef::Real(number) => number.to_string().replace('.', ","),
                    ValueRef::Text(text) | ValueRef::Blob(text) => {
                        csv::neutralise(&String::from_utf8_lossy(text))
                    }
                });
            }
            if table == "settings" && cells[0] == RECOVERY_KEY {
                cells[1] = HIDDEN.into();
            }
            Ok(cells)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    csv::write(&headers, rows.into_iter())
}

#[cfg(test)]
#[path = "full_tests.rs"]
mod tests;
