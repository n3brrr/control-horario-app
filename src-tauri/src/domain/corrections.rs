//! Correcciones que pide el empleado y cambios que hace el administrador en una jornada.
//!
//! Cambian el resumen de la jornada, nunca los fichajes originales (`punch_events`).

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, madrid_minute, parse_date, parse_iso, parse_madrid_minute},
    domain::{
        Actor, Decision, RequestStatus, already_reviewed, audit, begin, clean_note, new_id,
        punch::{self, ClockEntry, ENTRY, Source, Status, minutes_between, read_entry},
        users,
    },
    error::AppError,
};

/// Más jornadas que estas no se leen de una vez: la pantalla lo avisa.
const MAX_ENTRIES: u32 = 500;

const CORRECTION: &str = "c.id, c.user_id, c.work_date, c.requested_clock_in,
    c.requested_clock_out, c.requested_break_minutes, c.reason, c.status, c.review_note, c.created_at";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Correction {
    pub id: String,
    pub user_id: String,
    pub work_date: String,
    pub clock_in: String,
    pub clock_out: String,
    pub break_minutes: u32,
    pub reason: String,
    pub status: RequestStatus,
    pub review_note: Option<String>,
    pub created_at: String,
}

/// Cómo debería quedar una jornada propia. Las horas son de Madrid: `2026-12-22T09:05`.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct NewCorrection {
    pub work_date: String,
    pub clock_in: String,
    pub clock_out: String,
    pub break_minutes: i32,
    pub reason: String,
}

/// Una solicitud pendiente, con la jornada tal y como está ahora.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct PendingCorrection {
    pub correction: Correction,
    pub full_name: String,
    pub user_code: u8,
    pub current: Option<ClockEntry>,
}

/// Cambio del administrador. Sin `clock_out`, la jornada queda abierta.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct EntryEdit {
    pub clock_in: String,
    pub clock_out: Option<String>,
    pub break_minutes: i32,
    pub reason: String,
}

/// Horas ya comprobadas de una jornada.
struct Times {
    clock_in: DateTime<Utc>,
    clock_out: Option<DateTime<Utc>>,
    break_minutes: u32,
}

pub fn request_correction(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    new: NewCorrection,
) -> Result<Correction, AppError> {
    let reason = require_reason(&new.reason)?;
    parse_date(&new.work_date)?;
    let tx = begin(db)?;
    let entry = entry_on(&tx, &actor.user_id, &new.work_date)?;
    let times = Times {
        clock_in: parse_time(&new.clock_in, entry.as_ref().map(|e| e.clock_in.as_str()))?,
        clock_out: Some(parse_time(
            &new.clock_out,
            entry.as_ref().and_then(|e| e.clock_out.as_deref()),
        )?),
        break_minutes: break_minutes(new.break_minutes)?,
    };
    check(
        &tx,
        clock,
        &actor.user_id,
        &new.work_date,
        entry.as_ref(),
        &times,
    )?;

    let id = new_id();
    tx.execute(
        "insert into correction_requests (id, user_id, entry_id, work_date, requested_clock_in,
           requested_clock_out, requested_break_minutes, reason, created_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            &id,
            &actor.user_id,
            entry.map(|entry| entry.id),
            &new.work_date,
            iso(times.clock_in),
            times.clock_out.map(iso),
            times.break_minutes,
            reason,
            iso(clock.now()),
        ),
    )?;
    audit::record_change(&tx, clock, Some(actor), "correction_requests", &id, None)?;
    let correction = correction_by_id(&tx, &id)?;
    tx.commit()?;
    Ok(correction)
}

/// Las últimas solicitudes de una persona, de la más reciente a la más antigua.
pub fn my_corrections(db: &Connection, user_id: &str) -> Result<Vec<Correction>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {CORRECTION} from correction_requests c
         where c.user_id = ?1 order by c.created_at desc limit 20"
    ))?;
    let rows = statement.query_map([user_id], read_correction)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Solicitudes por revisar, de la más antigua a la más reciente.
pub fn pending_corrections(db: &Connection) -> Result<Vec<PendingCorrection>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {CORRECTION}, p.full_name, p.user_code
         from correction_requests c join profiles p on p.id = c.user_id
         where c.status = 'pendiente' order by c.created_at"
    ))?;
    let rows = statement
        .query_map([], |row| {
            Ok((read_correction(row)?, row.get(10)?, row.get(11)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(correction, full_name, user_code)| {
            Ok(PendingCorrection {
                current: entry_on(db, &correction.user_id, &correction.work_date)?,
                correction,
                full_name,
                user_code,
            })
        })
        .collect()
}

pub fn review_correction(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    decision: Decision,
    note: &str,
) -> Result<Correction, AppError> {
    let tx = begin(db)?;
    let request = correction_by_id(&tx, id)?;
    if request.status != RequestStatus::Pendiente {
        return Err(already_reviewed());
    }
    let note = clean_note(note);
    if decision == Decision::Aprobado {
        let entry = entry_on(&tx, &request.user_id, &request.work_date)?;
        let times = Times {
            clock_in: parse_iso(&request.clock_in)?,
            clock_out: Some(parse_iso(&request.clock_out)?),
            break_minutes: request.break_minutes,
        };
        check(
            &tx,
            clock,
            &request.user_id,
            &request.work_date,
            entry.as_ref(),
            &times,
        )?;
        let reason = note.unwrap_or(&request.reason);
        match entry {
            Some(entry) => change_entry(&tx, clock, actor, &entry, &times, reason)?,
            None => create_entry(&tx, clock, actor, &request, &times, reason)?,
        }
    }
    let old = audit::snapshot(&tx, "correction_requests", id)?;
    tx.execute(
        "update correction_requests set status = ?2, reviewed_by = ?3, reviewed_at = ?4,
           review_note = ?5 where id = ?1",
        (
            id,
            decision.status(),
            &actor.user_id,
            iso(clock.now()),
            note,
        ),
    )?;
    audit::record_change(&tx, clock, Some(actor), "correction_requests", id, old)?;
    let correction = correction_by_id(&tx, id)?;
    tx.commit()?;
    Ok(correction)
}

/// Cambio directo del administrador. Quitar la salida vuelve a abrir la jornada.
pub fn edit_entry(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    edit: EntryEdit,
) -> Result<ClockEntry, AppError> {
    let reason = require_reason(&edit.reason)?;
    let tx = begin(db)?;
    let entry = entry_by_id(&tx, id)?;
    let times = Times {
        clock_in: parse_time(&edit.clock_in, Some(&entry.clock_in))?,
        clock_out: edit
            .clock_out
            .map(|out| parse_time(&out, entry.clock_out.as_deref()))
            .transpose()?,
        break_minutes: break_minutes(edit.break_minutes)?,
    };
    if times.clock_out.is_none() && entry.status == Status::Off {
        if punch::open_entry(&tx, &entry.user_id)?.is_some() {
            return Err(AppError::conflict(
                "Ya hay otra jornada abierta. Ciérrala antes de reabrir esta.",
            ));
        }
        if !users::get_user(&tx, &entry.user_id)?.active {
            return Err(AppError::conflict(
                "Está de baja: su jornada no se puede reabrir.",
            ));
        }
    }
    check(
        &tx,
        clock,
        &entry.user_id,
        &entry.work_date,
        Some(&entry),
        &times,
    )?;
    change_entry(&tx, clock, actor, &entry, &times, reason)?;
    let entry = entry_by_id(&tx, id)?;
    tx.commit()?;
    Ok(entry)
}

/// Jornadas de la plantilla, de la más reciente a la más antigua, como mucho `MAX_ENTRIES`.
pub fn list_entries(
    db: &Connection,
    user_id: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Vec<ClockEntry>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {ENTRY} from clock_entries
         where (?1 is null or user_id = ?1) and (?2 is null or work_date >= ?2)
           and (?3 is null or work_date <= ?3)
         order by work_date desc, clock_in desc limit {MAX_ENTRIES}"
    ))?;
    let entries = statement.query_map((user_id, from, to), read_entry)?;
    Ok(entries.collect::<Result<_, _>>()?)
}

fn require_reason(reason: &str) -> Result<&str, AppError> {
    clean_note(reason).ok_or_else(|| AppError::invalid("Indica el motivo del cambio"))
}

fn break_minutes(minutes: i32) -> Result<u32, AppError> {
    u32::try_from(minutes).map_err(|_| AppError::invalid("La pausa no puede ser negativa"))
}

/// Los formularios solo llegan al minuto: si es el mismo, se conservan los segundos guardados.
fn parse_time(text: &str, saved: Option<&str>) -> Result<DateTime<Utc>, AppError> {
    if let Some(saved) = saved.map(parse_iso).transpose()?
        && madrid_minute(saved) == text
    {
        return Ok(saved);
    }
    parse_madrid_minute(text)
}

/// Ninguna corrección puede dejar una jornada imposible.
fn check(
    tx: &Connection,
    clock: &dyn Clock,
    user_id: &str,
    work_date: &str,
    entry: Option<&ClockEntry>,
    times: &Times,
) -> Result<(), AppError> {
    let now = clock.now();
    let end = times.clock_out.unwrap_or(now);
    if times.clock_out.is_some_and(|out| out <= times.clock_in) {
        return Err(AppError::invalid(
            "La salida debe ser posterior a la entrada",
        ));
    }
    if madrid_date(times.clock_in) != work_date {
        return Err(AppError::invalid(
            "La entrada debe ser del mismo día que la jornada",
        ));
    }
    if times.clock_in > now || end > now {
        return Err(AppError::invalid("No se puede registrar una hora futura"));
    }
    if times.break_minutes > minutes_between(times.clock_in, end) {
        return Err(AppError::invalid(
            "La pausa no puede durar más que la jornada",
        ));
    }
    let overlaps: bool = tx.query_row(
        "select exists (select 1 from clock_entries where user_id = ?1 and id is not ?2
           and clock_in < ?3 and coalesce(clock_out, ?4) > ?5)",
        (
            user_id,
            entry.map(|entry| &entry.id),
            iso(end),
            iso(now),
            iso(times.clock_in),
        ),
        |row| row.get(0),
    )?;
    if overlaps {
        return Err(AppError::conflict(
            "Se solapa con otra jornada de la misma persona",
        ));
    }
    Ok(())
}

fn net_minutes(times: &Times) -> Option<u32> {
    let out = times.clock_out?;
    Some(minutes_between(times.clock_in, out).saturating_sub(times.break_minutes))
}

fn change_entry(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    entry: &ClockEntry,
    times: &Times,
    reason: &str,
) -> Result<(), AppError> {
    let status = match (times.clock_out, entry.status) {
        (Some(_), _) => Status::Off,
        (None, Status::Off) => Status::Working,
        (None, open) => open,
    };
    if let (Status::Paused, Some(out)) = (entry.status, times.clock_out) {
        let started: String = tx.query_row(
            "select started_at from breaks where clock_entry_id = ?1 and ended_at is null",
            [&entry.id],
            |row| row.get(0),
        )?;
        punch::close_break(tx, clock, actor, entry, out.max(parse_iso(&started)?))?;
    }
    punch::update_entry(tx, clock, actor, &entry.id, |tx| {
        tx.execute(
            "update clock_entries set clock_in = ?2, clock_out = ?3, total_break_minutes = ?4,
               total_minutes = ?5, status = ?6, edited_at = ?7, edited_by = ?8, edit_reason = ?9
             where id = ?1",
            (
                &entry.id,
                iso(times.clock_in),
                times.clock_out.map(iso),
                times.break_minutes,
                net_minutes(times),
                status,
                iso(clock.now()),
                &actor.user_id,
                reason,
            ),
        )
    })
}

fn create_entry(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    request: &Correction,
    times: &Times,
    reason: &str,
) -> Result<(), AppError> {
    let id = new_id();
    tx.execute(
        "insert into clock_entries (id, user_id, work_date, clock_in, clock_out,
           total_break_minutes, total_minutes, status, source, edited_at, edited_by, edit_reason,
           created_at, updated_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'off', ?8, ?9, ?10, ?11, ?9, ?9)",
        (
            &id,
            &request.user_id,
            &request.work_date,
            iso(times.clock_in),
            times.clock_out.map(iso),
            times.break_minutes,
            net_minutes(times),
            Source::Admin,
            iso(clock.now()),
            &actor.user_id,
            reason,
        ),
    )?;
    audit::record_change(tx, clock, Some(actor), "clock_entries", &id, None)
}

fn entry_on(db: &Connection, user_id: &str, date: &str) -> Result<Option<ClockEntry>, AppError> {
    Ok(db
        .query_row(
            &format!("select {ENTRY} from clock_entries where user_id = ?1 and work_date = ?2"),
            [user_id, date],
            read_entry,
        )
        .optional()?)
}

fn entry_by_id(db: &Connection, id: &str) -> Result<ClockEntry, AppError> {
    db.query_row(
        &format!("select {ENTRY} from clock_entries where id = ?1"),
        [id],
        read_entry,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Jornada no encontrada"))
}

fn correction_by_id(db: &Connection, id: &str) -> Result<Correction, AppError> {
    db.query_row(
        &format!("select {CORRECTION} from correction_requests c where c.id = ?1"),
        [id],
        read_correction,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Solicitud no encontrada"))
}

fn read_correction(row: &Row<'_>) -> rusqlite::Result<Correction> {
    Ok(Correction {
        id: row.get(0)?,
        user_id: row.get(1)?,
        work_date: row.get(2)?,
        clock_in: row.get(3)?,
        clock_out: row.get(4)?,
        break_minutes: row.get(5)?,
        reason: row.get(6)?,
        status: row.get(7)?,
        review_note: row.get(8)?,
        created_at: row.get(9)?,
    })
}

#[cfg(test)]
#[path = "corrections_tests.rs"]
mod tests;
