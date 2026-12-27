use std::sync::{Arc, Mutex};

use serde_json::Value;
use tempfile::TempDir;

use super::*;
use crate::{
    clock::FakeClock,
    domain::{
        Role,
        auth::{self, Setup},
        new_id,
        punch::{Source, apply_punch},
        users::{NewUser, create_user},
    },
    export::save::FilePicker,
    state::AppState,
    testkit::madrid,
};

const PIN: &str = "482913";

/// Diálogos que responden siempre con lo mismo.
#[derive(Clone, Default)]
struct Answers(Arc<Mutex<Option<PathBuf>>>);

impl Answers {
    fn set(&self, path: &Path) {
        *self.0.lock().unwrap() = Some(path.into());
    }
}

impl FilePicker for Answers {
    fn save(&self, _: &str) -> Option<PathBuf> {
        self.0.lock().unwrap().clone()
    }
    fn folder(&self, _: &str) -> Option<PathBuf> {
        self.save("")
    }
    fn backup(&self) -> Option<PathBuf> {
        self.save("")
    }
}

struct Pc {
    data: TempDir,
    usb: TempDir,
    state: AppState,
    clock: Arc<FakeClock>,
    answers: Answers,
}

fn open(data: &Path, clock: &Arc<FakeClock>, answers: &Answers) -> AppState {
    AppState::open(&data.join("control-horario.db"), Box::new(clock.clone()))
        .with_dialogs(Box::new(answers.clone()))
}

impl Pc {
    /// Un administrador, Ana con una jornada y la segunda carpeta elegida.
    fn new() -> Self {
        let data = TempDir::new().unwrap();
        let clock = Arc::new(FakeClock::new(madrid("2026-12-21 09:00")));
        let answers = Answers::default();
        let state = open(data.path(), &clock, &answers);
        let pc = Self {
            data,
            usb: TempDir::new().unwrap(),
            state,
            clock,
            answers,
        };
        pc.set_up("Admin");
        pc.answers.set(pc.usb.path());
        pc.state
            .with_db(|db| {
                let clock = pc.clock.as_ref();
                let admin = auth::login(db, clock, 1, PIN)?;
                let ana = NewUser {
                    full_name: "Ana".into(),
                    role: Role::Employee,
                    pin: "7391".into(),
                };
                create_user(db, clock, &admin, ana)?;
                backup::set_folder(db, clock, Some(&admin), pc.usb.path())
            })
            .unwrap();
        pc.punch(Action::In);
        pc.clock.set(madrid("2026-12-21 17:00"));
        pc.punch(Action::Out);
        pc
    }

    fn set_up(&self, name: &str) {
        let setup = Setup {
            company_name: "Empresa".into(),
            company_tax_id: "B0".into(),
            full_name: name.into(),
            pin: PIN.into(),
            recovery_code: auth::new_recovery_code(),
        };
        self.state
            .with_db(|db| auth::setup_first_admin(db, self.clock.as_ref(), setup))
            .unwrap();
    }

    /// Ficha Ana.
    fn punch(&self, action: Action) {
        self.state
            .with_db(|db| {
                let clock = self.clock.as_ref();
                let ana = auth::login(db, clock, 2, "7391")?;
                apply_punch(db, clock, &ana, action, &new_id(), Source::Kiosk)
            })
            .unwrap();
    }

    fn reopen(&mut self) {
        // Hay que cerrar antes la conexión anterior para poder tocar los archivos.
        let spare = TempDir::new().unwrap();
        self.state = open(spare.path(), &self.clock, &self.answers);
        self.state = open(self.data.path(), &self.clock, &self.answers);
    }

    fn close(&mut self) {
        let spare = TempDir::new().unwrap();
        self.state = open(spare.path(), &self.clock, &self.answers);
    }

    fn database(&self) -> PathBuf {
        self.data.path().join("control-horario.db")
    }

    fn summary(&self) -> backup::Summary {
        self.state.with_db(|db| backup::summarize(db)).unwrap()
    }

    fn copy(&self) -> PathBuf {
        let created = self.state.back_up(true).unwrap().created;
        assert_eq!(created.len(), 2);
        created[1].clone()
    }

    fn choose(&self, copy: &Path) -> Result<BackupPreview, AppError> {
        self.answers.set(copy);
        Ok(self.state.choose_backup(None)?.unwrap())
    }

    fn kept(&self) -> Vec<String> {
        let mut names = self.state.list_backups().unwrap();
        names.retain(|name| name.starts_with("antes-de-restaurar-"));
        names
    }

    fn last_audit(&self) -> (String, String, Option<String>, Value) {
        self.state
            .with_db(|db| {
                Ok(db.query_row(
                    "select action, table_name, actor_id, new_data from audit_logs order by seq desc limit 1",
                    [],
                    |row| {
                        let data: String = row.get(3)?;
                        let data = serde_json::from_str(&data).unwrap();
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?, data))
                    },
                )?)
            })
            .unwrap()
    }
}

/// Las filas de la copia, más la anotación de la propia restauración.
fn assert_restored(pc: &Pc, copied: &backup::Summary) {
    let now = pc.summary();
    let mut rows = copied.rows.clone();
    *rows.get_mut("audit_logs").unwrap() += 1;
    assert_eq!(now.rows, rows);
    assert_eq!(now.last_punch, copied.last_punch);
    let chain = pc.state.with_db(|db| verify_chain(db)).unwrap();
    assert_eq!(chain.punch_events.first_invalid, None);
    assert_eq!(chain.audit_logs.first_invalid, None);
}

#[test]
fn restore_recovers_all_rows() {
    let pc = Pc::new();
    let copied = pc.summary();
    let copy = pc.copy();
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);

    let preview = pc.choose(&copy).unwrap();
    assert_eq!(
        preview.created_at.as_deref(),
        Some("2026-12-21T16:00:00.000Z")
    );
    assert_eq!((preview.punches, preview.employees), (2, 2));
    assert!(!preview.altered);
    let losses = preview.losses.unwrap();
    assert_eq!((losses.punches, losses.latest.len()), (1, 1));
    assert_eq!(losses.latest[0].full_name, "Ana");

    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);
    // Se puede fichar después.
    pc.punch(Action::In);
    let config = pc
        .state
        .with_db(|db| backup::config(db, &pc.database()))
        .unwrap();
    assert_eq!(config.second.as_deref(), Some(pc.usb.path()));
}

/// Criterio 5-D: desaparece la carpeta de datos entera y se recupera desde la segunda.
#[test]
fn a_new_computer_recovers_everything_from_the_second_folder() {
    let mut pc = Pc::new();
    let copied = pc.summary();
    let copy = pc.copy();
    pc.close();
    fs::remove_dir_all(pc.data.path()).unwrap();
    pc.reopen();
    assert!(pc.state.needs_rescue());

    assert_eq!(pc.choose(&copy).unwrap().losses, None);
    assert!(pc.state.restore(1, "000000").is_err());
    assert!(pc.state.needs_rescue(), "un PIN erróneo no cambia nada");
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
}

#[test]
fn rejects_corrupt_backup() {
    let pc = Pc::new();
    let good = fs::read(pc.copy()).unwrap();
    let before = pc.summary();
    let bad = pc.usb.path().join("mala.db");

    let mut torn = good.clone();
    let middle = torn.len() / 2;
    torn[middle..middle + 4096].fill(0xAB);
    let cut = good[..good.len() / 2].to_vec();
    for bytes in [torn, cut, b"esto no es una copia".to_vec(), Vec::new()] {
        fs::write(&bad, bytes).unwrap();
        let error = pc.choose(&bad).unwrap_err();
        assert!(error.message.contains("dañada"), "{}", error.message);
    }
    // Un cambio que SQLite no detecta: el archivo es válido, pero le falta un fichaje.
    fs::write(&bad, &good).unwrap();
    Connection::open(&bad)
        .unwrap()
        .execute_batch(
            "drop trigger punch_events_no_delete; delete from punch_events where seq = 2",
        )
        .unwrap();
    assert!(pc.choose(&bad).unwrap_err().message.contains("dañada"));

    // Sin una copia válida elegida no se puede restaurar.
    assert!(pc.state.restore(1, PIN).is_err());
    assert_eq!(pc.summary(), before);
}

#[test]
fn rejects_files_that_are_not_a_backup() {
    let pc = Pc::new();
    let other = pc.usb.path().join("otra.db");
    Connection::open(&other)
        .unwrap()
        .execute_batch("create table cosas (id)")
        .unwrap();
    assert!(
        pc.choose(&other)
            .unwrap_err()
            .message
            .contains("no es una copia")
    );
    let error = pc.choose(&pc.database()).unwrap_err();
    assert!(error.message.contains("se está usando"));
    let error = pc
        .state
        .choose_backup(Some("../control-horario.db"))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn rejects_newer_schema_backup() {
    let pc = Pc::new();
    let copy = pc.copy();
    Connection::open(&copy)
        .unwrap()
        .execute_batch("pragma user_version = 99")
        .unwrap();
    let error = pc.choose(&copy).unwrap_err();
    assert_eq!(error.code, ErrorCode::SchemaTooNew);
    assert!(error.message.contains("La copia"), "{}", error.message);
}

#[test]
fn migrates_older_backup() {
    let pc = Pc::new();
    let copy = pc.copy();
    let mut migrations = db::MIGRATIONS.to_vec();
    migrations.push(M::up("alter table profiles add column phone text"));
    let folder = pc.data.path().join("trabajo");
    let prepared = prepare(&copy, &folder, &migrations).unwrap();
    let (version, people): (u32, u32) = prepared
        .db
        .query_row(
            "select user_version, (select count(*) from profiles where phone is null)
             from pragma_user_version",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((version as usize, people), (migrations.len(), 2));
}

#[test]
fn keeps_copy_of_current_state() {
    let pc = Pc::new();
    let copy = pc.copy();
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
    let current = pc.summary();
    pc.choose(&copy).unwrap();
    pc.state.restore(1, PIN).unwrap();
    assert_eq!(pc.kept().len(), 1);

    // La restauración se puede deshacer restaurando esa copia.
    let preview = pc
        .state
        .choose_backup(Some(&pc.kept()[0]))
        .unwrap()
        .unwrap();
    assert_eq!(preview.punches, 3);
    pc.clock.advance(std::time::Duration::from_secs(60));
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &current);
}

#[test]
fn failed_restore_changes_nothing() {
    let pc = Pc::new();
    let copy = pc.copy();
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
    pc.choose(&copy).unwrap();
    let rows = pc.summary().rows;

    for (code, pin) in [(1, "000000"), (2, "7391")] {
        assert!(pc.state.restore(code, pin).is_err());
    }
    // La copia se estropea entre elegirla y confirmar.
    let good = fs::read(&copy).unwrap();
    fs::write(&copy, &good[..good.len() / 2]).unwrap();
    assert!(pc.state.restore(1, PIN).is_err());
    fs::remove_file(&copy).unwrap();
    assert!(pc.state.restore(1, PIN).is_err());

    assert_eq!(pc.summary().rows, rows);
    assert!(pc.kept().is_empty());
    assert!(
        !backup::local_folder(&pc.database())
            .join("restaurando")
            .exists()
    );
    pc.punch(Action::Out);
}

#[test]
fn missing_database_with_backups_offers_restore() {
    let mut pc = Pc::new();
    let copied = pc.summary();
    pc.copy();
    pc.close();
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(side_file(&pc.database(), suffix));
    }
    pc.reopen();
    let error = pc.state.with_db(|_| Ok(())).unwrap_err();
    assert_eq!(error.code, ErrorCode::DatabaseMissing);
    assert!(!pc.database().exists(), "no se debe empezar de cero");

    let name = pc.state.list_backups().unwrap().remove(0);
    pc.state.choose_backup(Some(&name)).unwrap().unwrap();
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);
}

#[test]
fn damaged_data_is_kept_aside_and_replaced() {
    let mut pc = Pc::new();
    let copied = pc.summary();
    let copy = pc.copy();
    pc.close();
    let rubbish = vec![0xAB; 60_000];
    fs::write(pc.database(), &rubbish).unwrap();
    fs::write(side_file(&pc.database(), "-wal"), b"pendiente").unwrap();
    pc.reopen();
    pc.choose(&copy).unwrap();
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);

    let local = backup::local_folder(&pc.database());
    let kept = fs::read_dir(&local)
        .unwrap()
        .map(|file| file.unwrap().path())
        .find(|path| path.is_dir())
        .unwrap();
    assert_eq!(fs::read(kept.join("control-horario.db")).unwrap(), rubbish);
    assert_eq!(
        fs::read(kept.join("control-horario.db-wal")).unwrap(),
        b"pendiente"
    );
}

#[test]
fn a_newer_database_is_not_offered_for_restore() {
    let mut pc = Pc::new();
    pc.close();
    Connection::open(pc.database())
        .unwrap()
        .execute_batch("pragma user_version = 99")
        .unwrap();
    pc.reopen();
    assert!(!pc.state.needs_rescue());
}

#[test]
fn restore_is_audited() {
    let pc = Pc::new();
    let copy = pc.copy();
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
    pc.choose(&copy).unwrap();
    pc.state.restore(1, PIN).unwrap();
    let (action, table, actor, data) = pc.last_audit();
    assert_eq!((&*action, &*table), ("EVENT", "restore"));
    assert!(actor.is_some());
    assert_eq!(data["full_name"], "Admin");
    assert_eq!(data["copied_at"], "2026-12-21T16:00:00.000Z");
    assert_eq!(data["lost_punches"], 1);
}

#[test]
fn an_administrator_missing_from_the_copy_is_still_named() {
    let old = Pc::new();
    let copy = old.copy();
    // Otra instalación, con otro administrador, restaura la copia de la primera.
    let new = Pc::new();
    new.choose(&copy).unwrap();
    new.state.restore(1, PIN).unwrap();
    let (_, _, actor, data) = new.last_audit();
    assert_eq!((actor, &data["full_name"]), (None, &Value::from("Admin")));
    // Desde ahora sigue siendo la primera instalación, y hace su copia del día.
    assert_eq!(new.state.back_up(false).unwrap().created.len(), 2);
}

#[test]
fn an_altered_register_can_be_restored_with_a_warning() {
    let pc = Pc::new();
    pc.state
        .with_db(|db| {
            db.execute_batch(
                "drop trigger punch_events_no_update;
                 update punch_events set occurred_at = '2026-12-21T07:00:00.000Z' where seq = 1",
            )?;
            Ok(())
        })
        .unwrap();
    let copy = pc.copy();
    assert!(pc.choose(&copy).unwrap().altered);
}

#[test]
fn a_folder_chosen_during_setup_is_used_from_the_first_day() {
    let data = TempDir::new().unwrap();
    let usb = TempDir::new().unwrap();
    let clock = Arc::new(FakeClock::new(madrid("2026-12-21 09:00")));
    let answers = Answers::default();
    answers.set(usb.path());
    let state = open(data.path(), &clock, &answers);
    let pc = Pc {
        data,
        usb,
        state,
        clock,
        answers,
    };
    assert_eq!(pc.state.back_up(false).unwrap(), Default::default());
    pc.state.choose_backup_folder().unwrap().unwrap();
    pc.set_up("Admin");
    pc.state.apply_setup_folder().unwrap();
    assert_eq!(pc.state.back_up(false).unwrap().created.len(), 2);
    let status = pc.state.backup_status().unwrap();
    assert_eq!(
        status.last_second.as_deref(),
        Some("2026-12-21T08:00:00.000Z")
    );
    assert!(status.problems.is_empty());
}

/// Índice que no coincide con su tabla: la app arranca, pero `integrity_check` falla.
fn damage_an_index(database: &Path) {
    let edit = |sql: &str| {
        let db = Connection::open(database).unwrap();
        db.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, false)
            .unwrap();
        db.pragma_update(None, "writable_schema", true).unwrap();
        db.execute_batch(sql).unwrap();
    };
    edit(
        "create table kept_index as select * from sqlite_master
           where type = 'index' and tbl_name = 'clock_entries' and sql is not null;
         delete from sqlite_master
           where type = 'index' and tbl_name = 'clock_entries' and sql is not null",
    );
    edit("update clock_entries set work_date = '2026-12-01'");
    edit(
        "insert into sqlite_master select * from kept_index;
         drop table kept_index",
    );
}

#[test]
fn damaged_data_that_still_opens_can_be_restored() {
    let mut pc = Pc::new();
    let copied = pc.summary();
    let copy = pc.copy();
    pc.close();
    damage_an_index(&pc.database());
    pc.reopen();
    assert!(!pc.state.needs_rescue(), "la app debe arrancar");
    pc.state
        .with_db(|db| {
            assert!(backup::check_integrity(db).is_err());
            Ok(())
        })
        .unwrap();

    pc.choose(&copy).unwrap();
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);
    let local = backup::local_folder(&pc.database());
    let kept = fs::read_dir(local)
        .unwrap()
        .map(|file| file.unwrap().path())
        .find(|path| path.is_dir())
        .expect("los datos dañados se guardan aparte");
    assert!(kept.join("control-horario.db").exists());
}

#[test]
fn a_read_only_copy_can_be_restored() {
    let pc = Pc::new();
    let copied = pc.summary();
    let copy = pc.copy();
    let mut permissions = fs::metadata(&copy).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&copy, permissions.clone()).unwrap();
    pc.choose(&copy).unwrap();
    pc.state.restore(1, PIN).unwrap();
    assert_restored(&pc, &copied);
    // Windows no deja borrar la carpeta temporal con un archivo de solo lectura.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&copy, permissions).unwrap();
}

/// En Windows, otro programa puede impedir que se sustituya el archivo.
#[cfg(windows)]
#[test]
fn a_failure_while_replacing_the_file_keeps_the_current_data() {
    use std::os::windows::fs::OpenOptionsExt;

    let pc = Pc::new();
    let copy = pc.copy();
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
    pc.choose(&copy).unwrap();
    let rows = pc.summary().rows;
    // Permite leer y escribir, pero no borrar ni sustituir.
    let holder = fs::File::options()
        .read(true)
        .share_mode(1 | 2)
        .open(pc.database())
        .unwrap();
    assert!(pc.state.restore(1, PIN).is_err());
    drop(holder);
    assert_eq!(pc.summary().rows, rows);
    pc.punch(Action::Out);
}

#[test]
fn a_second_window_cannot_use_the_same_data() {
    let mut pc = Pc::new();
    let second = open(pc.data.path(), &pc.clock, &pc.answers);
    let error = second.with_db(|_| Ok(())).unwrap_err();
    assert!(
        error.message.contains("ya está abierta"),
        "{}",
        error.message
    );
    assert!(!second.needs_rescue() && !second.close_needs_pin());
    assert!(second.back_up(true).is_err());
    pc.clock.set(madrid("2026-12-22 09:00"));
    pc.punch(Action::In);
    drop(second);
    // Al cerrar la primera, los datos quedan libres.
    pc.reopen();
    pc.punch(Action::Out);
}
