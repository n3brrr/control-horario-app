use std::{fs, path::PathBuf};

use rusqlite::Connection;
use rusqlite_migration::M;
use tempfile::TempDir;

use super::{MIGRATIONS, open, open_with};
use crate::error::ErrorCode;

const NOW: &str = "2026-12-22T08:00:00.000Z";

fn temp() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("control-horario.db");
    (dir, path)
}

fn version(db: &Connection) -> i64 {
    db.query_row("pragma user_version", [], |r| r.get(0))
        .unwrap()
}

fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("select count(*) from {table}"), [], |r| r.get(0))
        .unwrap()
}

/// Una fila en cada tabla protegida.
fn seed(db: &Connection) {
    db.execute_batch(&format!(
        "insert into profiles (id, full_name, user_code, pin_hash, created_at, updated_at)
           values ('u1', 'Ana', 1, 'x', '{NOW}', '{NOW}');
         insert into clock_entries (id, user_id, work_date, clock_in, source, created_at, updated_at)
           values ('e1', 'u1', '2026-12-22', '{NOW}', 'kiosk', '{NOW}', '{NOW}');
         insert into breaks (id, clock_entry_id, started_at, created_at)
           values ('b1', 'e1', '{NOW}', '{NOW}');
         insert into punch_events (client_id, user_id, action, occurred_at, source, entry_id, prev_hash, hash)
           values ('c1', 'u1', 'in', '{NOW}', 'kiosk', 'e1', '', 'h1');
         insert into audit_logs (action, table_name, created_at, prev_hash, hash)
           values ('INSERT', 'clock_entries', '{NOW}', '', 'h1');"
    ))
    .unwrap();
}

#[test]
fn migrates_empty_database() {
    let (_dir, path) = temp();
    let db = open(&path).unwrap();
    assert_eq!(version(&db), MIGRATIONS.len() as i64);
    for table in [
        "profiles",
        "clock_entries",
        "breaks",
        "punch_events",
        "holidays",
        "correction_requests",
        "overtime_records",
        "shifts",
        "audit_logs",
        "settings",
    ] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
}

#[test]
fn reopening_keeps_rows() {
    let (_dir, path) = temp();
    seed(&open(&path).unwrap());
    for _ in 0..3 {
        assert_eq!(count(&open(&path).unwrap(), "punch_events"), 1);
    }
}

#[test]
fn migration_keeps_existing_rows() {
    let (dir, path) = temp();
    seed(&open_with(&path, &MIGRATIONS[..1]).unwrap());
    let next = [
        MIGRATIONS[0].clone(),
        M::up("alter table profiles add column nick text;"),
    ];

    let db = open_with(&path, &next).unwrap();

    assert_eq!(version(&db), 2);
    for table in [
        "profiles",
        "clock_entries",
        "breaks",
        "punch_events",
        "audit_logs",
    ] {
        assert_eq!(count(&db, table), 1, "{table}");
    }
    let copy = Connection::open(dir.path().join("control-horario.antes-de-v2.db")).unwrap();
    assert_eq!(version(&copy), 1);
    assert_eq!(count(&copy, "punch_events"), 1);
}

/// Quien actualiza desde la 0.2.0 tiene la versión 1.
#[test]
fn data_from_0_2_0_keeps_every_row() {
    let (_dir, path) = temp();
    seed(&open_with(&path, &MIGRATIONS[..1]).unwrap());
    let db = open(&path).unwrap();
    assert_eq!(version(&db), 2);
    for table in ["profiles", "clock_entries", "punch_events", "audit_logs"] {
        assert_eq!(count(&db, table), 1, "{table}");
    }
    assert_eq!(count(&db, "month_reviews"), 0);
}

#[test]
fn failed_migration_leaves_database_unchanged() {
    let (_dir, path) = temp();
    seed(&open_with(&path, &MIGRATIONS[..1]).unwrap());
    let broken = [
        MIGRATIONS[0].clone(),
        M::up(
            "alter table profiles add column nick text; update profiles set full_name = 'X'; insert into no_existe values (1);",
        ),
    ];

    assert!(open_with(&path, &broken).is_err());

    let db = open_with(&path, &MIGRATIONS[..1]).unwrap();
    assert_eq!(version(&db), 1);
    let name: String = db
        .query_row("select full_name from profiles", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Ana");
    assert!(db.prepare("select nick from profiles").is_err());
}

#[test]
fn rejects_newer_schema() {
    let (_dir, path) = temp();
    let db = open(&path).unwrap();
    db.pragma_update(None, "user_version", 99).unwrap();
    drop(db);

    assert_eq!(open(&path).unwrap_err().code, ErrorCode::SchemaTooNew);

    assert_eq!(version(&Connection::open(&path).unwrap()), 99);
}

#[test]
fn corrupt_file_is_not_replaced() {
    for content in [&b"esto no es una base de datos, solo texto suelto"[..], b""] {
        let (dir, path) = temp();
        fs::write(&path, content).unwrap();

        assert_eq!(open(&path).unwrap_err().code, ErrorCode::DatabaseCorrupt);

        assert_eq!(fs::read(&path).unwrap(), content);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

#[test]
fn damaged_pages_are_detected() {
    let (_dir, path) = temp();
    let db = open(&path).unwrap();
    seed(&db);
    db.close().unwrap();
    let mut bytes = fs::read(&path).unwrap();
    let middle = bytes.len() / 4;
    bytes[middle..].fill(0xAB);
    fs::write(&path, &bytes).unwrap();

    assert_eq!(open(&path).unwrap_err().code, ErrorCode::DatabaseCorrupt);

    assert_eq!(fs::read(&path).unwrap(), bytes);
}

fn assert_rejected(sql: &str, reason: &str) {
    let (_dir, path) = temp();
    let db = open(&path).unwrap();
    seed(&db);
    let error = db.execute_batch(sql).unwrap_err().to_string();
    assert!(error.contains(reason), "{sql}: {error}");
}

#[test]
fn rejects_update_and_delete_on_punch_events() {
    assert_rejected(
        "update punch_events set action = 'out'",
        "no se puede modificar",
    );
    assert_rejected("delete from punch_events", "no se puede borrar");
}

#[test]
fn rejects_update_and_delete_on_audit_logs() {
    assert_rejected(
        "update audit_logs set table_name = 'x'",
        "no se puede modificar",
    );
    assert_rejected("delete from audit_logs", "no se puede borrar");
}

#[test]
fn rejects_replacing_a_punch_event() {
    assert_rejected(
        "insert or replace into punch_events
           (client_id, user_id, action, occurred_at, source, entry_id, prev_hash, hash)
         values ('c1', 'u1', 'out', '2026-12-22T09:00:00.000Z', 'kiosk', 'e1', '', 'h2')",
        "no se puede borrar",
    );
}

#[test]
fn rejects_delete_on_entries_breaks_profiles() {
    assert_rejected("delete from clock_entries", "no se pueden borrar");
    assert_rejected("delete from breaks", "no se pueden borrar");
    assert_rejected("delete from profiles", "se dan de baja");
}

#[test]
fn rejects_second_open_entry() {
    assert_rejected(
        "insert into clock_entries (id, user_id, work_date, clock_in, source, created_at, updated_at)
         values ('e2', 'u1', '2026-12-23', 'x', 'kiosk', 'x', 'x')",
        "UNIQUE constraint failed",
    );
}

#[test]
fn pragmas_are_applied() {
    let (_dir, path) = temp();
    let db = open(&path).unwrap();
    let text = |name: &str| -> String {
        db.query_row(
            &format!("select cast({name} as text) from pragma_{name}"),
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(text("journal_mode"), "wal");
    assert_eq!(text("synchronous"), "2");
    assert_eq!(text("foreign_keys"), "1");
    assert_eq!(text("recursive_triggers"), "1");
}

fn snapshot(dir: &TempDir) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|file| file.unwrap())
        .map(|file| {
            (
                file.file_name().into_string().unwrap(),
                fs::read(file.path()).unwrap(),
            )
        })
        // SQLite puede rehacer el índice compartido; no contiene datos.
        .filter(|(name, _)| !name.ends_with("-shm"))
        .collect();
    files.sort();
    files
}

/// Copia de una base de datos cuya app murió con cambios todavía en el WAL.
fn interrupted() -> (TempDir, PathBuf) {
    let (_origin_dir, origin) = temp();
    let db = open(&origin).unwrap();
    seed(&db);
    let (dir, path) = temp();
    for end in ["", "-wal"] {
        fs::copy(
            format!("{}{end}", origin.display()),
            format!("{}{end}", path.display()),
        )
        .unwrap();
    }
    assert!(
        fs::metadata(format!("{}-wal", path.display()))
            .unwrap()
            .len()
            > 0
    );
    (dir, path)
}

#[test]
fn pending_wal_is_recovered() {
    let (_dir, path) = interrupted();
    assert_eq!(count(&open(&path).unwrap(), "punch_events"), 1);
}

#[test]
fn missing_file_with_leftovers_is_not_recreated() {
    let (dir, path) = interrupted();
    fs::remove_file(&path).unwrap();
    let before = snapshot(&dir);
    assert_eq!(open(&path).unwrap_err().code, ErrorCode::DatabaseMissing);
    assert_eq!(snapshot(&dir), before);

    let (dir, path) = temp();
    fs::write(dir.path().join("control-horario.antes-de-v2.db"), "copia").unwrap();
    assert_eq!(open(&path).unwrap_err().code, ErrorCode::DatabaseMissing);
    assert_eq!(snapshot(&dir).len(), 1);
}

#[test]
fn damaged_file_with_pending_wal_is_untouched() {
    let (dir, path) = interrupted();
    let mut bytes = fs::read(&path).unwrap();
    let length = bytes.len();
    // Daña las últimas páginas, que el WAL no sustituye.
    bytes[length - 3 * 4096..].fill(0xAB);
    fs::write(&path, bytes).unwrap();
    let before = snapshot(&dir);
    assert_eq!(open(&path).unwrap_err().code, ErrorCode::DatabaseCorrupt);
    assert!(snapshot(&dir) == before, "se han modificado los archivos");
}

#[test]
fn migration_can_rebuild_a_referenced_table() {
    let (_dir, path) = temp();
    seed(&open_with(&path, &MIGRATIONS[..1]).unwrap());
    let rebuild = |rows: &'static str| [MIGRATIONS[0].clone(), M::up(rows)];
    let good = "create table nueva as select * from breaks; drop table breaks;
        create table breaks (id text primary key not null, clock_entry_id text not null references clock_entries (id),
          started_at text, ended_at text, duration_minutes integer, note text, created_at text) strict;
        insert into breaks select * from nueva; drop table nueva;
        create table copia (id text primary key not null, nombre text) strict;
        insert into copia select id, full_name from profiles;
        drop table profiles;
        alter table copia rename to profiles;";
    // Una migración que deja referencias rotas se deshace entera.
    let bad = "drop table profiles; create table profiles (id text primary key not null) strict;";
    assert!(open_with(&path, &rebuild(bad)).is_err());
    assert_eq!(version(&Connection::open(&path).unwrap()), 1);

    let db = open_with(&path, &rebuild(good)).unwrap();
    assert_eq!(
        (
            version(&db),
            count(&db, "profiles"),
            count(&db, "punch_events")
        ),
        (2, 1, 1)
    );
}
