//! Utilidades compartidas por las pruebas.

use std::time::Duration;

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Europe::Madrid;
use rusqlite::Connection;
use tempfile::TempDir;

use crate::{
    clock::{Clock, FakeClock, iso},
    db,
    domain::{
        Actor, Role, new_id,
        punch::{Action, Source, apply_punch},
    },
};

pub struct TestApp {
    pub dir: TempDir,
    pub db: Connection,
    pub clock: FakeClock,
}

/// Hora local de Madrid, por ejemplo "2026-12-22 09:00".
pub fn madrid(text: &str) -> DateTime<Utc> {
    let local = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap();
    Madrid.from_local_datetime(&local).unwrap().to_utc()
}

impl TestApp {
    pub fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let db = db::open(&dir.path().join("control-horario.db")).unwrap();
        Self {
            dir,
            db,
            clock: FakeClock::new(madrid("2026-12-22 09:00")),
        }
    }

    /// Inserta un usuario sin calcular un PIN real, para que las pruebas sean rápidas.
    pub fn user(&self, id: &str, code: u8, role: Role) -> Actor {
        let now = iso(self.clock.now());
        self.db
            .execute(
                "insert into profiles (id, full_name, role, user_code, pin_hash, created_at, updated_at)
                 values (?1, ?1, ?2, ?3, 'sin-pin', ?4, ?4)",
                (id, role, code, now),
            )
            .unwrap();
        Actor {
            user_id: id.into(),
            role,
        }
    }

    pub fn punch(&mut self, who: &Actor, action: Action) {
        let id = new_id();
        apply_punch(&mut self.db, &self.clock, who, action, &id, Source::Kiosk).unwrap();
    }

    /// Una jornada terminada, con su pausa una hora después de entrar.
    pub fn day(&mut self, who: &Actor, from: &str, to: &str, break_minutes: u64) {
        self.clock.set(madrid(from));
        self.punch(who, Action::In);
        if break_minutes > 0 {
            self.clock.advance(Duration::from_secs(3600));
            self.punch(who, Action::BreakStart);
            self.clock.advance(Duration::from_secs(break_minutes * 60));
            self.punch(who, Action::BreakEnd);
        }
        self.clock.set(madrid(to));
        self.punch(who, Action::Out);
    }

    pub fn count(&self, table: &str) -> i64 {
        self.db
            .query_row(&format!("select count(*) from {table}"), [], |r| r.get(0))
            .unwrap()
    }
}
