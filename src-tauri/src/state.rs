use std::{
    fs::File,
    mem,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{
    autostart::{Autostart, InMemory},
    backup::{self, BackupConfig, BackupReport},
    clock::Clock,
    db,
    domain::{Actor, audit, auth, begin},
    error::{AppError, ErrorCode},
    export::{
        full,
        save::{FilePicker, NoDialogs},
    },
    restore::{self, BackupPreview, readable},
    session::{Sessions, Use},
};

pub struct AppState {
    /// Conexión única. Si no se pudo abrir, cada comando devuelve el motivo.
    db: Mutex<Result<Connection, AppError>>,
    /// Va después de `db`: los datos se liberan cuando ya están cerrados.
    _reservation: Option<File>,
    path: PathBuf,
    pub clock: Box<dyn Clock>,
    pub sessions: Sessions,
    pub dialogs: Box<dyn FilePicker>,
    pub autostart: Box<dyn Autostart>,
    backups: Backups,
}

#[derive(Default)]
struct Backups {
    /// Copiar y restaurar nunca a la vez. Se toma siempre antes que la base de datos.
    busy: Mutex<()>,
    last: Mutex<Option<BackupReport>>,
    /// Copia elegida, a la espera de confirmar con un PIN.
    chosen: Mutex<Option<PathBuf>>,
    /// Segunda carpeta elegida durante el primer arranque, cuando aún no hay dónde guardarla.
    setup_folder: Mutex<Option<PathBuf>>,
}

/// Estado de las copias que ve el administrador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct BackupStatus {
    pub local_folder: String,
    pub second_folder: Option<String>,
    /// Cuándo se hizo la última copia de cada carpeta.
    pub last_local: Option<String>,
    pub last_second: Option<String>,
    pub problems: Vec<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn has_users(db: &Connection) -> Result<bool, AppError> {
    Ok(
        db.query_row("select exists (select 1 from profiles)", [], |row| {
            row.get(0)
        })?,
    )
}

impl AppState {
    pub fn open(path: &Path, clock: Box<dyn Clock>) -> Self {
        // Sin la reserva no se abre nada: los datos los está usando otra ventana.
        let (db, reservation) = match db::reserve(path) {
            Ok(file) => (db::open(path), Some(file)),
            Err(error) => (Err(error), None),
        };
        Self {
            db: Mutex::new(db),
            _reservation: reservation,
            path: path.into(),
            clock,
            sessions: Sessions::default(),
            dialogs: Box::new(NoDialogs),
            autostart: Box::new(InMemory::default()),
            backups: Backups::default(),
        }
    }

    pub fn with_dialogs(self, dialogs: Box<dyn FilePicker>) -> Self {
        Self { dialogs, ..self }
    }

    pub fn with_autostart(self, autostart: Box<dyn Autostart>) -> Self {
        Self { autostart, ..self }
    }

    pub fn with_db<T>(
        &self,
        action: impl FnOnce(&mut Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        // Un pánico anterior deshace su transacción, así que la conexión sigue siendo válida.
        match lock(&self.db).as_mut() {
            Ok(connection) => action(connection),
            Err(error) => Err(error.clone()),
        }
    }

    /// Cerrar exige un administrador solo si hay alguno y se puede comprobar su PIN.
    pub fn close_needs_pin(&self) -> bool {
        self.with_db(|db| has_users(db)).unwrap_or(false)
    }

    /// Como `with_db`, con la persona identificada en la sesión.
    pub fn with_actor<T>(
        &self,
        action: impl FnOnce(&mut Connection, &dyn Clock, &Actor) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.with_db(|db| {
            let clock = self.clock.as_ref();
            let actor = self.sessions.actor(db, clock, Use::Active)?;
            action(db, clock, &actor)
        })
    }

    /// No hay datos que proteger con una sesión: están dañados, faltan o aún no se han creado.
    /// Con un disco sin permisos o una app antigua, los datos siguen ahí y no se ofrece.
    pub fn needs_rescue(&self) -> bool {
        match self.with_db(|db| has_users(db)) {
            Ok(configured) => !configured,
            Err(error) => matches!(
                error.code,
                ErrorCode::DatabaseCorrupt | ErrorCode::DatabaseMissing
            ),
        }
    }

    // Copias

    fn backup_config(&self) -> Result<BackupConfig, AppError> {
        self.with_db(|db| backup::config(db, &self.path))
    }

    /// Hace la copia del día si falta, o una nueva si `now`. Usa su propia conexión: mientras
    /// tanto se puede fichar.
    pub fn back_up(&self, now: bool) -> Result<BackupReport, AppError> {
        let _busy = lock(&self.backups.busy);
        if self.with_db(|db| Ok(!has_users(db)?))? {
            return Ok(BackupReport::default());
        }
        let config = self.backup_config()?;
        let reader = db::reader(&self.path)?;
        let clock = self.clock.as_ref();
        let report = if now {
            backup::run_backup_now(&reader, clock, &config)
        } else {
            backup::run_backup(&reader, clock, &config)
        };
        *lock(&self.backups.last) = Some(report.clone());
        Ok(report)
    }

    pub fn backup_status(&self) -> Result<BackupStatus, AppError> {
        let config = self.backup_config()?;
        let tag = self.with_db(|db| backup::tag(db))?;
        // Si la última no se puede leer, mejor no dar ninguna fecha.
        let last = |folder: &Path| {
            let copy = backup::read_only(&backup::latest(folder, &tag)?).ok()?;
            backup::info(&copy).ok()?.map(|info| info.created_at)
        };
        Ok(BackupStatus {
            last_local: last(&config.local),
            last_second: config.second.as_deref().and_then(last),
            local_folder: config.local.display().to_string(),
            second_folder: config.second.map(|folder| folder.display().to_string()),
            problems: lock(&self.backups.last)
                .as_ref()
                .map(|report| report.problems.clone())
                .unwrap_or_default(),
        })
    }

    /// Pregunta por la segunda carpeta. `None` si se cancela.
    pub fn choose_backup_folder(&self) -> Result<Option<String>, AppError> {
        let Some(folder) = self
            .dialogs
            .folder("Elige la segunda carpeta para las copias")
        else {
            return Ok(None);
        };
        backup::check_folder(&self.path, &folder)?;
        let shown = folder.display().to_string();
        if self.needs_rescue() {
            *lock(&self.backups.setup_folder) = Some(folder);
            return Ok(Some(shown));
        }
        self.with_actor(|db, clock, actor| backup::set_folder(db, clock, Some(actor), &folder))?;
        self.back_up(false)?;
        Ok(Some(shown))
    }

    /// Guarda la carpeta elegida antes de que existiera el primer administrador.
    pub fn apply_setup_folder(&self) -> Result<(), AppError> {
        let Some(folder) = lock(&self.backups.setup_folder).take() else {
            return Ok(());
        };
        self.with_db(|db| backup::set_folder(db, self.clock.as_ref(), None, &folder))
    }

    /// Carpeta con todo: base de datos, un CSV por tabla y un manifiesto. `None` si se cancela.
    pub fn export_everything(&self) -> Result<Option<String>, AppError> {
        let Some(folder) = self.dialogs.folder("Elige dónde guardar la copia completa") else {
            return Ok(None);
        };
        let _busy = lock(&self.backups.busy);
        let reader = db::reader(&self.path)?;
        let saved = full::export(&reader, self.clock.as_ref(), &folder)?;
        Ok(Some(saved.display().to_string()))
    }

    // Restauración

    fn work_folder(&self) -> PathBuf {
        backup::local_folder(&self.path).join("restaurando")
    }

    pub fn list_backups(&self) -> Result<Vec<String>, AppError> {
        backup::list(&backup::local_folder(&self.path))
    }

    /// Elige una copia de este PC por su nombre o, sin él, pregunta por un archivo. La
    /// comprueba y dice qué se perdería. No cambia nada.
    pub fn choose_backup(&self, name: Option<&str>) -> Result<Option<BackupPreview>, AppError> {
        *lock(&self.backups.chosen) = None;
        let source = match name {
            // Solo nombres de la lista: así no sirve para leer otra ruta.
            Some(name) if self.list_backups()?.iter().any(|known| known == name) => {
                backup::local_folder(&self.path).join(name)
            }
            Some(_) => return Err(AppError::not_found("Esa copia ya no existe")),
            None => match self.dialogs.backup() {
                Some(path) => path,
                None => return Ok(None),
            },
        };
        let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if same(&source, &self.path) {
            return Err(AppError::invalid(
                "Ese es el archivo de datos que se está usando, no una copia.",
            ));
        }

        let _busy = lock(&self.backups.busy);
        let folder = self.work_folder();
        let result = restore::prepare(&source, &folder, db::MIGRATIONS).and_then(|prepared| {
            let name = source.file_name().unwrap_or_default().to_string_lossy();
            let current = lock(&self.db);
            let current = current
                .as_ref()
                .ok()
                .filter(|db| has_users(db).unwrap_or(false));
            prepared.preview(name.into_owned(), current)
        });
        restore::clean(&folder)?;
        let preview = result?;
        *lock(&self.backups.chosen) = Some(source);
        Ok(Some(preview))
    }

    /// Sustituye los datos por la copia elegida. El PIN se comprueba con los datos actuales
    /// o, si no se pueden usar, con los de la copia.
    pub fn restore(&self, code: u8, pin: &str) -> Result<(), AppError> {
        let source = lock(&self.backups.chosen)
            .clone()
            .ok_or_else(|| AppError::invalid("Elige antes una copia"))?;
        let _busy = lock(&self.backups.busy);
        let folder = self.work_folder();
        let result = self.replace_with(&source, &folder, code, pin);
        // Ya no hace falta; si no se puede borrar, la próxima restauración la vacía.
        if let Err(error) = restore::clean(&folder) {
            log::error!("{error}");
        }
        result?;
        *lock(&self.backups.chosen) = None;
        self.sessions.end();
        Ok(())
    }

    /// Guarda los datos actuales como una copia más, que también se puede restaurar.
    fn keep_current(&self, db: &Connection, kept: &Path) -> Result<(), AppError> {
        if !has_users(db)? {
            return Ok(());
        }
        let draft = kept.with_extension("tmp");
        let result = backup::snapshot(db, self.clock.as_ref(), &draft)
            .and_then(|info| backup::check(&draft, &info))
            .and_then(|()| {
                backup::publish(&draft, &kept.with_extension("db"))
                    .map_err(|error| AppError::file("guardar los datos actuales", &error))
            });
        backup::discard(&draft);
        result
    }

    fn replace_with(
        &self,
        source: &Path,
        folder: &Path,
        code: u8,
        pin: &str,
    ) -> Result<(), AppError> {
        let clock = self.clock.as_ref();
        let rescue = self.needs_rescue();
        let mut admin = None;
        if !rescue {
            admin = Some(self.with_db(|db| {
                let actor = auth::verify_admin(db, clock, code, pin)?;
                Ok((actor, auth::lookup_code(db, code)?.full_name))
            })?);
        }
        let mut prepared = restore::prepare(source, folder, db::MIGRATIONS)?;
        let (actor, admin_name) = match admin {
            Some(admin) => admin,
            None => {
                let actor = auth::verify_admin(&mut prepared.db, clock, code, pin)?;
                (actor, auth::lookup_code(&prepared.db, code)?.full_name)
            }
        };

        // Desde aquí nadie puede fichar hasta que los datos restaurados estén abiertos.
        let mut current = lock(&self.db);
        let kept = backup::local_folder(&self.path).join(backup::kept_name(clock));
        let mut lost_punches = None;
        match current.as_ref() {
            Ok(db) => {
                // Pueden abrirse y aun así estar dañados. Ante la duda se guardan tal cual:
                // un error de lectura nunca significa que no haya nada.
                if readable(self.keep_current(db, &kept)).is_none() {
                    restore::keep_broken(&self.path, &kept)?;
                }
                lost_punches =
                    readable(restore::losses(db, &prepared.db)).map(|losses| losses.punches);
                // La carpeta elegida es de este PC: la de la copia puede ser antigua.
                let config = readable(backup::config(db, &self.path));
                if let Some(second) = config.and_then(|config| config.second) {
                    let second = second.to_string_lossy();
                    auth::save_setting(&prepared.db, clock, "backup_folder", &second)?;
                }
            }
            Err(_) => restore::keep_broken(&self.path, &kept)?,
        }

        let copied_at = prepared.created_at().map(String::from);
        let tx = begin(&mut prepared.db)?;
        // Quien restaura puede no existir todavía en una copia antigua.
        let known: bool = tx.query_row(
            "select exists (select 1 from profiles where id = ?1)",
            [&actor.user_id],
            |row| row.get(0),
        )?;
        audit::record(
            &tx,
            clock,
            known.then_some(&actor),
            "EVENT",
            "restore",
            None,
            None,
            Some(json!({
                "full_name": admin_name,
                "name": source.file_name().unwrap_or_default().to_string_lossy(),
                "copied_at": copied_at,
                "lost_punches": lost_punches,
            })),
        )?;
        tx.commit()?;

        // Se cierra para poder sustituir el archivo. Si algo falla, se vuelve a abrir el de antes.
        let closed = match mem::replace(&mut *current, Err(AppError::unavailable())) {
            Ok(db) => db.close().map_err(|(db, error)| {
                *current = Ok(db);
                AppError::from(error)
            }),
            Err(_) => Ok(()),
        };
        closed?;
        let installed = prepared.install(&self.path);
        *current = db::open(&self.path);
        installed?;
        current.as_ref().map(drop).map_err(Clone::clone)
    }
}
