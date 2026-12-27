//! Sesión única, en memoria: al cerrar la app desaparece.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::Clock,
    domain::{Actor, punch::Source, users},
    error::AppError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum SessionKind {
    /// Solo para fichar.
    Kiosk,
    /// Mi espacio y administración.
    App,
}

impl SessionKind {
    fn idle_limit(self) -> Duration {
        match self {
            Self::Kiosk => Duration::from_secs(60),
            Self::App => Duration::from_secs(5 * 60),
        }
    }

    pub fn source(self) -> Source {
        match self {
            Self::Kiosk => Source::Kiosk,
            Self::App => Source::App,
        }
    }
}

/// Quién provoca el uso: la persona, que renueva la sesión, o un refresco automático.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Active,
    Background,
}

struct Session {
    user_id: String,
    kind: SessionKind,
    last_used: Duration,
    /// La misma referencia en hora del sistema: `last_used` puede no avanzar con el PC suspendido.
    last_seen: DateTime<Utc>,
}

#[derive(Default)]
pub struct Sessions {
    current: Mutex<Option<Session>>,
}

impl Sessions {
    pub fn start(&self, clock: &dyn Clock, user_id: &str, kind: SessionKind) {
        *self.lock() = Some(Session {
            user_id: user_id.into(),
            kind,
            last_used: clock.monotonic(),
            last_seen: clock.now(),
        });
    }

    pub fn end(&self) {
        *self.lock() = None;
    }

    pub fn kind(&self) -> Option<SessionKind> {
        self.lock().as_ref().map(|session| session.kind)
    }

    /// Comprueba la sesión y, si el uso es de la persona, la renueva. El rol se lee cada
    /// vez de la base de datos, así que una baja o un cambio de rol tienen efecto inmediato.
    pub fn actor(&self, db: &Connection, clock: &dyn Clock, usage: Use) -> Result<Actor, AppError> {
        let mut current = self.lock();
        let session = current.as_mut().ok_or_else(AppError::unauthenticated)?;
        // Vale el mayor de los dos: atrasar la hora no alarga la sesión.
        let idle = clock.monotonic().saturating_sub(session.last_used);
        let seen = (clock.now() - session.last_seen)
            .to_std()
            .unwrap_or_default();
        let expired = idle.max(seen) >= session.kind.idle_limit();
        let user = users::get_user(db, &session.user_id)?;
        if expired || !user.active {
            *current = None;
            return Err(AppError::unauthenticated());
        }
        if usage == Use::Active {
            session.last_used = clock.monotonic();
            session.last_seen = clock.now();
        }
        Ok(Actor {
            user_id: user.id,
            role: user.role,
        })
    }

    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
