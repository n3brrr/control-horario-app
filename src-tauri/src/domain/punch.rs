//! Motor de fichaje. La hora la pone siempre el reloj recibido, nunca la interfaz.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row, types::Value};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_iso},
    domain::{
        Actor, audit, begin, chain, new_id, sql_enum,
        users::{self, Profile},
    },
    error::AppError,
};

pub(super) const ENTRY: &str = "id, user_id, work_date, clock_in, clock_out, total_break_minutes,
    total_minutes, status, source, edited_at, edit_reason";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum Action {
    In,
    BreakStart,
    BreakEnd,
    Out,
}

sql_enum!(Action {
    In = "in",
    BreakStart = "break_start",
    BreakEnd = "break_end",
    Out = "out",
});

/// Desde dónde se fichó. `Admin` son jornadas creadas por una corrección.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum Source {
    Kiosk,
    App,
    Admin,
}

sql_enum!(Source {
    Kiosk = "kiosk",
    App = "app",
    Admin = "admin",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum Status {
    Working,
    Paused,
    Off,
}

sql_enum!(Status {
    Working = "working",
    Paused = "paused",
    Off = "off",
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ClockEntry {
    pub id: String,
    pub user_id: String,
    pub work_date: String,
    pub clock_in: String,
    pub clock_out: Option<String>,
    pub total_break_minutes: u32,
    pub total_minutes: Option<u32>,
    pub status: Status,
    pub source: Source,
    pub edited_at: Option<String>,
    pub edit_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Break {
    pub id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ClockState {
    pub entry: Option<ClockEntry>,
    pub breaks: Vec<Break>,
}

/// Ficha una acción. Repetir el mismo `client_id` devuelve la jornada sin duplicar nada.
pub fn apply_punch(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    action: Action,
    client_id: &str,
    source: Source,
) -> Result<ClockState, AppError> {
    let client_id = uuid::Uuid::try_parse(client_id)
        .map_err(|_| AppError::invalid("Identificador de fichaje no válido"))?
        .to_string();
    let tx = begin(db)?;

    let previous: Option<(String, String, Action)> = tx
        .query_row(
            "select user_id, entry_id, action from punch_events where client_id = ?1",
            [&client_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    if let Some((user_id, entry_id, previous_action)) = previous {
        if user_id != actor.user_id || previous_action != action {
            return Err(AppError::conflict("Identificador de fichaje en uso"));
        }
        return state_of(&tx, Some(entry_by_id(&tx, &entry_id)?));
    }

    let now = clock.now();
    let open = open_entry(&tx, &actor.user_id)?;
    let (entry_id, break_id) = match action {
        Action::In => {
            if open.is_some() {
                return Err(AppError::conflict("Ya tienes una jornada abierta"));
            }
            (clock_in(&tx, clock, actor, now, source)?, None)
        }
        Action::BreakStart => {
            let entry = open.ok_or_else(|| AppError::conflict("No hay una jornada activa"))?;
            if entry.status == Status::Paused {
                return Err(AppError::conflict("Ya estás en pausa"));
            }
            let id = start_break(&tx, clock, actor, &entry, now)?;
            (entry.id, Some(id))
        }
        Action::BreakEnd => {
            let entry = open
                .filter(|entry| entry.status == Status::Paused)
                .ok_or_else(|| AppError::conflict("No estás en pausa"))?;
            let (break_id, minutes) = close_break(&tx, clock, actor, &entry, now)?;
            update_entry(&tx, clock, actor, &entry.id, |tx| {
                tx.execute(
                    "update clock_entries set status = 'working', total_break_minutes = ?2
                     where id = ?1",
                    (&entry.id, entry.total_break_minutes + minutes),
                )
            })?;
            (entry.id, Some(break_id))
        }
        Action::Out => {
            let entry = open.ok_or_else(|| AppError::conflict("No hay una jornada abierta"))?;
            let (break_id, minutes) = if entry.status == Status::Paused {
                let (id, minutes) = close_break(&tx, clock, actor, &entry, now)?;
                (Some(id), minutes)
            } else {
                (None, 0)
            };
            let breaks = entry.total_break_minutes + minutes;
            let net = minutes_between(parse_iso(&entry.clock_in)?, now).saturating_sub(breaks);
            update_entry(&tx, clock, actor, &entry.id, |tx| {
                tx.execute(
                    "update clock_entries set status = 'off', clock_out = ?2,
                       total_break_minutes = ?3, total_minutes = ?4 where id = ?1",
                    (&entry.id, iso(now), breaks, net),
                )
            })?;
            (entry.id, break_id)
        }
    };

    let suspect = is_before_last_event(&tx, now)?;
    chain::append(
        &tx,
        &chain::PUNCH_EVENTS,
        vec![
            Value::Text(client_id),
            Value::Text(actor.user_id.clone()),
            Value::Text(action.as_str().into()),
            Value::Text(iso(now)),
            Value::Text(source.as_str().into()),
            Value::Text(entry_id.clone()),
            chain::optional(break_id.as_deref()),
            Value::Integer(suspect.into()),
        ],
    )?;
    let state = state_of(&tx, Some(entry_by_id(&tx, &entry_id)?))?;
    tx.commit()?;
    Ok(state)
}

/// Jornada abierta, sea de la fecha que sea, o la de hoy si ya está cerrada.
pub fn current_state(
    db: &Connection,
    clock: &dyn Clock,
    user_id: &str,
) -> Result<ClockState, AppError> {
    let entry = match open_entry(db, user_id)? {
        Some(entry) => Some(entry),
        None => db
            .query_row(
                &format!("select {ENTRY} from clock_entries where user_id = ?1 and work_date = ?2"),
                (user_id, madrid_date(clock.now())),
                read_entry,
            )
            .optional()?,
    };
    state_of(db, entry)
}

/// Jornadas de una persona entre dos fechas, ambas incluidas, de la más antigua a la más reciente.
pub fn entries_between(
    db: &Connection,
    user_id: &str,
    from: &str,
    to: &str,
) -> Result<Vec<ClockEntry>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {ENTRY} from clock_entries
         where user_id = ?1 and work_date between ?2 and ?3 order by work_date"
    ))?;
    let entries = statement.query_map([user_id, from, to], read_entry)?;
    Ok(entries.collect::<Result<_, _>>()?)
}

/// Una persona en activo y su jornada abierta o de hoy.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct TeamMember {
    pub profile: Profile,
    pub clock: ClockState,
}

pub fn team_status(db: &Connection, clock: &dyn Clock) -> Result<Vec<TeamMember>, AppError> {
    users::list_users(db)?
        .into_iter()
        .filter(|profile| profile.active)
        .map(|profile| {
            let clock = current_state(db, clock, &profile.id)?;
            Ok(TeamMember { profile, clock })
        })
        .collect()
}

/// Fichaje guardado con una hora anterior a la del fichaje previo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ClockAlert {
    pub client_id: String,
    pub full_name: String,
    pub user_code: u8,
    pub action: Action,
    pub occurred_at: String,
}

/// Avisos de reloj para el administrador, del más reciente al más antiguo.
pub fn clock_alerts(db: &Connection) -> Result<Vec<ClockAlert>, AppError> {
    let mut statement = db.prepare(
        "select e.client_id, p.full_name, p.user_code, e.action, e.occurred_at
         from punch_events e join profiles p on p.id = e.user_id
         where e.clock_suspect = 1 order by e.seq desc",
    )?;
    let alerts = statement.query_map([], |row| {
        Ok(ClockAlert {
            client_id: row.get(0)?,
            full_name: row.get(1)?,
            user_code: row.get(2)?,
            action: row.get(3)?,
            occurred_at: row.get(4)?,
        })
    })?;
    Ok(alerts.collect::<Result<_, _>>()?)
}

fn clock_in(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    now: DateTime<Utc>,
    source: Source,
) -> Result<String, AppError> {
    let work_date = madrid_date(now);
    let exists: bool = tx.query_row(
        "select exists (select 1 from clock_entries where user_id = ?1 and work_date = ?2)",
        (&actor.user_id, &work_date),
        |row| row.get(0),
    )?;
    if exists {
        return Err(AppError::conflict("Ya existe un fichaje para ese día"));
    }
    let id = new_id();
    tx.execute(
        "insert into clock_entries (id, user_id, work_date, clock_in, source, created_at, updated_at)
         values (?1, ?2, ?3, ?4, ?5, ?4, ?4)",
        (&id, &actor.user_id, &work_date, iso(now), source),
    )?;
    audit::record_change(tx, clock, Some(actor), "clock_entries", &id, None)?;
    Ok(id)
}

fn start_break(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    entry: &ClockEntry,
    now: DateTime<Utc>,
) -> Result<String, AppError> {
    let id = new_id();
    tx.execute(
        "insert into breaks (id, clock_entry_id, started_at, created_at) values (?1, ?2, ?3, ?3)",
        (&id, &entry.id, iso(now)),
    )?;
    audit::record_change(tx, clock, Some(actor), "breaks", &id, None)?;
    update_entry(tx, clock, actor, &entry.id, |tx| {
        tx.execute(
            "update clock_entries set status = 'paused' where id = ?1",
            [&entry.id],
        )
    })?;
    Ok(id)
}

/// Cierra la pausa abierta y devuelve su identificador y su duración.
pub(super) fn close_break(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    entry: &ClockEntry,
    now: DateTime<Utc>,
) -> Result<(String, u32), AppError> {
    let (id, started_at): (String, String) = tx
        .query_row(
            "select id, started_at from breaks where clock_entry_id = ?1 and ended_at is null",
            [&entry.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::conflict("No hay una pausa activa"))?;
    let minutes = minutes_between(parse_iso(&started_at)?, now);
    let old = audit::snapshot(tx, "breaks", &id)?;
    tx.execute(
        "update breaks set ended_at = ?2, duration_minutes = ?3 where id = ?1",
        (&id, iso(now), minutes),
    )?;
    audit::record_change(tx, clock, Some(actor), "breaks", &id, old)?;
    Ok((id, minutes))
}

pub(super) fn update_entry(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    apply: impl FnOnce(&Connection) -> rusqlite::Result<usize>,
) -> Result<(), AppError> {
    let old = audit::snapshot(tx, "clock_entries", id)?;
    apply(tx)?;
    tx.execute(
        "update clock_entries set updated_at = ?2 where id = ?1",
        (id, iso(clock.now())),
    )?;
    audit::record_change(tx, clock, Some(actor), "clock_entries", id, old)
}

/// El reloj del sistema ha retrocedido respecto al último fichaje guardado.
fn is_before_last_event(tx: &Connection, now: DateTime<Utc>) -> Result<bool, AppError> {
    let last: Option<String> = tx
        .query_row(
            "select occurred_at from punch_events order by seq desc limit 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match last {
        Some(last) => now < parse_iso(&last)?,
        None => false,
    })
}

/// Minutos redondeados, nunca negativos. En UTC, así que el cambio de hora no afecta.
pub(crate) fn minutes_between(from: DateTime<Utc>, to: DateTime<Utc>) -> u32 {
    let millis = (to - from).num_milliseconds().max(0);
    u32::try_from((millis + 30_000) / 60_000).unwrap_or(u32::MAX)
}

pub(super) fn open_entry(db: &Connection, user_id: &str) -> Result<Option<ClockEntry>, AppError> {
    Ok(db
        .query_row(
            &format!("select {ENTRY} from clock_entries where user_id = ?1 and status <> 'off'"),
            [user_id],
            read_entry,
        )
        .optional()?)
}

fn entry_by_id(db: &Connection, id: &str) -> Result<ClockEntry, AppError> {
    Ok(db.query_row(
        &format!("select {ENTRY} from clock_entries where id = ?1"),
        [id],
        read_entry,
    )?)
}

pub(super) fn state_of(db: &Connection, entry: Option<ClockEntry>) -> Result<ClockState, AppError> {
    let Some(entry) = entry else {
        return Ok(ClockState {
            entry: None,
            breaks: Vec::new(),
        });
    };
    let mut statement = db.prepare_cached(
        "select id, started_at, ended_at, duration_minutes from breaks
         where clock_entry_id = ?1 order by started_at, created_at",
    )?;
    let breaks = statement
        .query_map([&entry.id], |row| {
            Ok(Break {
                id: row.get(0)?,
                started_at: row.get(1)?,
                ended_at: row.get(2)?,
                duration_minutes: row.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(ClockState {
        entry: Some(entry),
        breaks,
    })
}

pub(super) fn read_entry(row: &Row<'_>) -> rusqlite::Result<ClockEntry> {
    Ok(ClockEntry {
        id: row.get(0)?,
        user_id: row.get(1)?,
        work_date: row.get(2)?,
        clock_in: row.get(3)?,
        clock_out: row.get(4)?,
        total_break_minutes: row.get(5)?,
        total_minutes: row.get(6)?,
        status: row.get(7)?,
        source: row.get(8)?,
        edited_at: row.get(9)?,
        edit_reason: row.get(10)?,
    })
}

#[cfg(test)]
#[path = "punch_tests.rs"]
mod tests;
