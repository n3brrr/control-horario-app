//! Copias de seguridad diarias, en este PC y en una segunda carpeta.
//!
//! Cada copia es un solo archivo `.db` que lleva dentro un resumen de su contenido: filas,
//! últimas huellas y huella de todos los datos. Con él se comprueba al hacerla y al restaurarla.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use chrono::NaiveDate;
use rusqlite::{
    Connection, OpenFlags, OptionalExtension,
    backup::{Backup, StepResult},
    types::ValueRef,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    clock::{Clock, iso, madrid_date, parse_date},
    domain::{Actor, audit, auth::save_setting, chain::hex},
    error::AppError,
};

const INFO: &str = "backup_info";
const FOLDER: &str = "backup_folder";
const PREFIX: &str = "control-horario-";
const KEPT_PREFIX: &str = "antes-de-restaurar-";
const KEEP_DAILY: usize = 30;

/// Dónde se guardan las copias de una base de datos.
#[derive(Debug, Clone)]
pub struct BackupConfig {
    pub local: PathBuf,
    /// La elige el administrador. Lo normal es un disco USB o de red.
    pub second: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupReport {
    pub created: Vec<PathBuf>,
    /// Motivos para avisar al administrador.
    pub problems: Vec<String>,
    /// Se intentó copiar y falló. No incluye una carpeta que falta.
    pub failed: bool,
}

/// Contenido de una base de datos, para comparar dos sin leerlas a la vez.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub rows: BTreeMap<String, u32>,
    pub last_punch: String,
    pub last_audit: String,
    pub digest: String,
}

/// Resumen guardado dentro de la copia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    pub created_at: String,
    pub summary: Summary,
}

/// Carpeta de copias de este PC, junto a los datos.
pub fn local_folder(database: &Path) -> PathBuf {
    database.with_file_name("copias")
}

pub fn config(db: &Connection, database: &Path) -> Result<BackupConfig, AppError> {
    Ok(BackupConfig {
        local: local_folder(database),
        second: setting(db, FOLDER)?.map(Into::into),
    })
}

fn setting(db: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(db
        .query_row("select value from settings where key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

/// Comprueba que la carpeta sirve antes de aceptarla.
pub fn check_folder(database: &Path, folder: &Path) -> Result<(), AppError> {
    let failed = |error: io::Error| AppError::file("escribir en esa carpeta", &error);
    let chosen = folder.canonicalize().map_err(failed)?;
    if let Some(data) = database.parent().and_then(|data| data.canonicalize().ok())
        && chosen.starts_with(data)
    {
        return Err(AppError::invalid(
            "Esa carpeta está junto a los datos y se perdería con ellos. Elige otra, mejor en otro disco.",
        ));
    }
    let probe = folder.join(".control-horario-prueba.tmp");
    fs::write(&probe, b"prueba").map_err(failed)?;
    fs::remove_file(&probe).map_err(failed)
}

pub fn set_folder(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    folder: &Path,
) -> Result<(), AppError> {
    let folder = folder
        .to_str()
        .ok_or_else(|| AppError::invalid("El nombre de esa carpeta tiene caracteres no válidos"))?;
    let tx = crate::domain::begin(db)?;
    let old = setting(&tx, FOLDER)?;
    save_setting(&tx, clock, FOLDER, folder)?;
    audit::record(
        &tx,
        clock,
        actor,
        if old.is_some() { "UPDATE" } else { "INSERT" },
        "settings",
        Some(FOLDER),
        old.map(|old| serde_json::json!({ FOLDER: old })),
        Some(serde_json::json!({ FOLDER: folder })),
    )?;
    tx.commit()?;
    Ok(())
}

/// Copia del día, si falta en alguna de las carpetas. Se puede llamar a menudo.
pub fn run_backup(db: &Connection, clock: &dyn Clock, config: &BackupConfig) -> BackupReport {
    run(db, clock, config, false)
}

/// Copia ahora mismo y sustituye la del día.
pub fn run_backup_now(db: &Connection, clock: &dyn Clock, config: &BackupConfig) -> BackupReport {
    run(db, clock, config, true)
}

fn run(db: &Connection, clock: &dyn Clock, config: &BackupConfig, force: bool) -> BackupReport {
    let mut report = BackupReport::default();
    let tag = match tag(db) {
        Ok(tag) => tag,
        Err(error) => return fail(report, &error),
    };
    let name = format!("{PREFIX}{}-{tag}.db", madrid_date(clock.now()));
    let mut folders = vec![config.local.as_path()];
    match &config.second {
        None => report.problems.push(
            "Falta elegir una segunda carpeta para las copias. Si se estropea este PC, se perderían los datos."
                .into(),
        ),
        // No se crea: si es un disco USB desconectado, la copia acabaría en este PC.
        Some(folder) if !folder.is_dir() => report.problems.push(format!(
            "No se encuentra la segunda carpeta de copias ({}). Conecta el disco o elige otra.",
            folder.display()
        )),
        Some(folder) => folders.push(folder),
    }
    folders.retain(|folder| force || !folder.join(&name).exists());
    if folders.is_empty() {
        return report;
    }

    let draft = config.local.join(".copia.tmp");
    let result = fs::create_dir_all(&config.local)
        .map_err(|error| AppError::file("crear la carpeta de copias", &error))
        .and_then(|()| snapshot(db, clock, &draft))
        .and_then(|info| check(&draft, &info));
    if let Err(error) = result {
        discard(&draft);
        return fail(report, &error);
    }
    for folder in folders {
        match publish(&draft, &folder.join(&name)) {
            Ok(()) => {
                report.created.push(folder.join(&name));
                if let Err(error) = prune(folder, &tag, &name) {
                    log::error!("al retirar copias antiguas: {error}");
                }
            }
            Err(error) => {
                let error = AppError::file(&format!("copiar en {}", folder.display()), &error);
                report = fail(report, &error);
            }
        }
    }
    discard(&draft);
    report
}

fn fail(mut report: BackupReport, error: &AppError) -> BackupReport {
    report.problems.push(format!(
        "La copia de seguridad ha fallado. {}",
        error.message
    ));
    report.failed = true;
    report
}

/// Borra un borrador propio, si existe.
pub(crate) fn discard(draft: &Path) {
    if let Err(error) = fs::remove_file(draft)
        && error.kind() != io::ErrorKind::NotFound
    {
        log::error!("{}: {error}", draft.display());
    }
}

/// Distingue las copias de cada instalación: varias pueden compartir carpeta sin pisarse.
pub(crate) fn tag(db: &Connection) -> Result<String, AppError> {
    let first: String = db.query_row(
        "select hash from audit_logs order by seq limit 1",
        [],
        |row| row.get(0),
    )?;
    Ok(first.chars().take(8).collect())
}

/// Copia con la API de SQLite, sin detener los fichajes. Devuelve el resumen del original,
/// que también queda dentro de la copia.
pub(crate) fn snapshot(db: &Connection, clock: &dyn Clock, draft: &Path) -> Result<Info, AppError> {
    // Una lectura abierta mantiene los mismos datos aunque se fiche entre medias.
    let source = db.unchecked_transaction()?;
    let info = Info {
        created_at: iso(clock.now()),
        summary: summarize(&source)?,
    };
    discard(draft);
    let mut copy = Connection::open(draft)?;
    match Backup::new(&source, &mut copy)?.step(-1)? {
        StepResult::Done => {}
        other => return Err(AppError::internal(format!("copia sin terminar: {other:?}"))),
    }
    // Todo en un solo archivo, sin `-wal` al lado.
    copy.pragma_update(None, "journal_mode", "delete")?;
    let text = serde_json::to_string(&info).map_err(AppError::internal)?;
    save_setting(&copy, clock, INFO, &text)?;
    copy.close().map_err(|(_, error)| error)?;
    Ok(info)
}

/// Una copia vale solo si está íntegra y contiene exactamente lo que dice su resumen.
pub(crate) fn check(copy: &Path, expected: &Info) -> Result<(), AppError> {
    let db = read_only(copy)?;
    check_integrity(&db)?;
    if summarize(&db)? != expected.summary {
        return Err(AppError::corrupt_backup());
    }
    Ok(())
}

pub(crate) fn check_integrity(db: &Connection) -> Result<(), AppError> {
    let result: String = db.query_row("pragma integrity_check(1)", [], |row| row.get(0))?;
    if result != "ok" {
        log::error!("integrity_check: {result}");
        return Err(AppError::corrupt_backup());
    }
    Ok(())
}

pub(crate) fn read_only(path: &Path) -> Result<Connection, AppError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Ok(Connection::open_with_flags(path, flags)?)
}

/// Resumen guardado en una copia. `None` si el archivo no es una copia hecha por la app.
pub(crate) fn info(db: &Connection) -> Result<Option<Info>, AppError> {
    setting(db, INFO)?
        .map(|text| serde_json::from_str(&text).map_err(|_| AppError::corrupt_backup()))
        .transpose()
}

pub(crate) fn remove_info(db: &Connection) -> Result<(), AppError> {
    db.execute("delete from settings where key = ?1", [INFO])?;
    Ok(())
}

/// Copia el contenido, pero no los permisos: el original puede ser de solo lectura.
pub(crate) fn copy_content(source: &Path, target: &Path) -> io::Result<()> {
    let mut target = File::create(target)?;
    io::copy(&mut File::open(source)?, &mut target)?;
    target.sync_all()
}

/// Copia un archivo ya comprobado, lo relee y solo entonces le pone su nombre.
pub(crate) fn publish(draft: &Path, target: &Path) -> io::Result<()> {
    let mut partial = target.as_os_str().to_owned();
    partial.push(".parcial");
    let partial = PathBuf::from(partial);
    let copied = copy_content(draft, &partial).and_then(|()| {
        if file_hash(draft)? == file_hash(&partial)? {
            fs::rename(&partial, target)
        } else {
            Err(io::Error::other("lo escrito no coincide con el original"))
        }
    });
    if copied.is_err() {
        discard(&partial);
    }
    copied
}

pub(crate) fn file_hash(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

pub(crate) fn tables(db: &Connection) -> Result<Vec<String>, AppError> {
    let mut statement = db.prepare(
        "select name from sqlite_master where type = 'table' and name not like 'sqlite_%'
         order by name",
    )?;
    let names = statement.query_map([], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// Lee todas las filas. No cuenta el resumen que lleva una copia.
pub(crate) fn summarize(db: &Connection) -> Result<Summary, AppError> {
    let mut hasher = Sha256::new();
    let mut rows = BTreeMap::new();
    for table in tables(db)? {
        let filter = if table == "settings" {
            format!("where key <> '{INFO}'")
        } else {
            String::new()
        };
        let mut statement = db.prepare(&format!(
            "select * from \"{table}\" {filter} order by rowid"
        ))?;
        let columns = statement.column_count();
        hasher.update(table.as_bytes());
        let mut count = 0;
        let mut found = statement.query([])?;
        while let Some(row) = found.next()? {
            count += 1;
            for column in 0..columns {
                // El tipo y la longitud evitan que dos filas distintas den los mismos bytes.
                let (kind, bytes): (u8, &[u8]) = match row.get_ref(column)? {
                    ValueRef::Null => (0, &[]),
                    ValueRef::Integer(number) => (1, &number.to_le_bytes()),
                    ValueRef::Real(number) => (2, &number.to_le_bytes()),
                    ValueRef::Text(text) => (3, text),
                    ValueRef::Blob(blob) => (4, blob),
                };
                hasher.update([kind]);
                hasher.update((bytes.len() as u64).to_le_bytes());
                hasher.update(bytes);
            }
        }
        rows.insert(table, count);
    }
    let last = |table: &str| {
        db.query_row(
            &format!("select hash from {table} order by seq desc limit 1"),
            [],
            |row| row.get(0),
        )
        .optional()
        .map(Option::unwrap_or_default)
    };
    Ok(Summary {
        rows,
        last_punch: last("punch_events")?,
        last_audit: last("audit_logs")?,
        digest: hex(&hasher.finalize()),
    })
}

/// Fecha e instalación de una copia diaria, si el nombre es exactamente el que pone la app.
fn daily(name: &str) -> Option<(NaiveDate, &str)> {
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".db")?;
    let (date, tag) = (rest.get(..10)?, rest.get(10..)?.strip_prefix('-')?);
    let hexadecimal = tag.len() == 8 && tag.bytes().all(|byte| byte.is_ascii_hexdigit());
    hexadecimal.then_some((parse_date(date).ok()?, tag))
}

/// Nombre de la copia que se guarda antes de restaurar.
pub(crate) fn kept_name(clock: &dyn Clock) -> String {
    let now = clock.now().with_timezone(&chrono_tz::Europe::Madrid);
    format!("{KEPT_PREFIX}{}", now.format("%Y-%m-%d-%H%M%S"))
}

fn names(folder: &Path) -> io::Result<Vec<String>> {
    fs::read_dir(folder)?
        .map(|file| Ok(file?.file_name().to_string_lossy().into_owned()))
        .collect()
}

/// Copias que se pueden restaurar, de la más reciente a la más antigua.
pub fn list(folder: &Path) -> Result<Vec<String>, AppError> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut found: Vec<String> = names(folder)?
        .into_iter()
        .filter(|name| {
            daily(name).is_some() || (name.starts_with(KEPT_PREFIX) && name.ends_with(".db"))
        })
        .collect();
    let date = |name: &str| {
        let start = name.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        name[start..].to_owned()
    };
    found.sort_by_key(|name| std::cmp::Reverse(date(name)));
    Ok(found)
}

/// Última copia diaria de esta instalación en una carpeta.
pub(crate) fn latest(folder: &Path, tag: &str) -> Option<PathBuf> {
    let last = names(folder)
        .ok()?
        .into_iter()
        .filter(|name| daily(name).is_some_and(|(_, owner)| owner == tag))
        .max()?;
    Some(folder.join(last))
}

/// Deja las 30 últimas y la última de cada mes. Solo borra copias diarias de esta instalación.
/// `newest` es la recién hecha: con el reloj atrasado puede no ser la de fecha más alta.
fn prune(folder: &Path, tag: &str, newest: &str) -> io::Result<()> {
    let mut copies: Vec<(NaiveDate, String)> = names(folder)?
        .into_iter()
        .filter_map(|name| {
            let (date, owner) = daily(&name)?;
            (owner == tag).then_some((date, name.clone()))
        })
        .collect();
    copies.sort_unstable_by(|a, b| b.cmp(a));
    let month = |date: &NaiveDate| date.format("%Y-%m").to_string();
    for (index, (date, name)) in copies.iter().enumerate().skip(KEEP_DAILY) {
        // De más reciente a más antigua: la última del mes es la primera que aparece.
        let last_of_month = month(&copies[index - 1].0) != month(date);
        if !last_of_month && name != newest {
            fs::remove_file(folder.join(name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
