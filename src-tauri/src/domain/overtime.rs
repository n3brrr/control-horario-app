//! Horas extra y su compensación. Saldo = extras aprobadas menos compensaciones aprobadas.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, Months, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_date},
    domain::{
        Actor, Decision, RequestStatus, Role, already_reviewed, audit, begin, clean_note, new_id,
        sql_enum,
        users::{self, Profile},
    },
    error::{AppError, ErrorCode},
};

const RECORD: &str = "o.id, o.user_id, o.work_date, o.minutes, o.kind, o.status, o.note";
/// Semanas anteriores a la actual en las que se buscan excesos.
const EXCESS_WEEKS: u64 = 8;
/// Tope anual con la jornada completa, de 40 horas (Estatuto de los Trabajadores, 35.2).
const YEARLY_LIMIT_MINUTES: f64 = 80.0 * 60.0;
const FULL_WEEK_HOURS: f64 = 40.0;
/// Plazo en el que descansar una hora extra hace que no cuente para el tope.
const REST_WITHIN: Months = Months::new(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum OvertimeKind {
    Extra,
    Compensacion,
}

sql_enum!(OvertimeKind {
    Extra = "extra",
    Compensacion = "compensacion",
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct OvertimeRecord {
    pub id: String,
    pub user_id: String,
    pub work_date: String,
    pub minutes: u32,
    pub kind: OvertimeKind,
    pub status: RequestStatus,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ExtraHours {
    pub work_date: String,
    pub minutes: i32,
    pub note: String,
}

/// Saldo de una persona y sus últimos registros.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct OvertimeSummary {
    pub balance_minutes: i32,
    pub records: Vec<OvertimeRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct PendingOvertime {
    pub record: OvertimeRecord,
    pub full_name: String,
    pub user_code: u8,
}

/// Semana, de lunes a domingo, por encima de la jornada semanal de una persona.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct WeeklyExcess {
    pub user_id: String,
    pub full_name: String,
    pub week_start: String,
    pub worked_minutes: u32,
    pub target_minutes: u32,
    /// Lo que falta por registrar: descuenta las extras ya aprobadas o pendientes esa semana.
    pub excess_minutes: u32,
}

/// Solicitud propia: siempre es una extra pendiente.
pub fn request_overtime(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    hours: ExtraHours,
) -> Result<OvertimeRecord, AppError> {
    if !users::get_user(db, &actor.user_id)?.overtime_enabled {
        return Err(AppError::new(
            ErrorCode::Forbidden,
            "No tienes activadas las horas extra",
        ));
    }
    let status = RequestStatus::Pendiente;
    insert(
        db,
        clock,
        actor,
        &actor.user_id,
        OvertimeKind::Extra,
        status,
        &hours,
    )
}

/// Alta directa del administrador, ya aprobada.
pub fn register_overtime(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    user_id: &str,
    kind: OvertimeKind,
    hours: ExtraHours,
) -> Result<OvertimeRecord, AppError> {
    if actor.role != Role::Admin {
        return Err(AppError::forbidden());
    }
    users::get_user(db, user_id)?;
    insert(
        db,
        clock,
        actor,
        user_id,
        kind,
        RequestStatus::Aprobado,
        &hours,
    )
}

pub fn review_overtime(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    decision: Decision,
) -> Result<OvertimeRecord, AppError> {
    let tx = begin(db)?;
    if record_by_id(&tx, id)?.status != RequestStatus::Pendiente {
        return Err(already_reviewed());
    }
    let old = audit::snapshot(&tx, "overtime_records", id)?;
    tx.execute(
        "update overtime_records set status = ?2, reviewed_by = ?3, reviewed_at = ?4 where id = ?1",
        (id, decision.status(), &actor.user_id, iso(clock.now())),
    )?;
    audit::record_change(&tx, clock, Some(actor), "overtime_records", id, old)?;
    let record = record_by_id(&tx, id)?;
    tx.commit()?;
    Ok(record)
}

pub fn overtime_summary(db: &Connection, user_id: &str) -> Result<OvertimeSummary, AppError> {
    let balance_minutes = db.query_row(
        "select coalesce(sum(case kind when 'extra' then minutes else -minutes end), 0)
         from overtime_records where user_id = ?1 and status = 'aprobado'",
        [user_id],
        |row| row.get(0),
    )?;
    let mut statement = db.prepare(&format!(
        "select {RECORD} from overtime_records o where o.user_id = ?1
         order by o.work_date desc, o.created_at desc limit 20"
    ))?;
    let records = statement
        .query_map([user_id], read_record)?
        .collect::<Result<_, _>>()?;
    Ok(OvertimeSummary {
        balance_minutes,
        records,
    })
}

pub fn pending_overtime(db: &Connection) -> Result<Vec<PendingOvertime>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {RECORD}, p.full_name, p.user_code
         from overtime_records o join profiles p on p.id = o.user_id
         where o.status = 'pendiente' order by o.work_date, o.created_at"
    ))?;
    let rows = statement.query_map([], |row| {
        Ok(PendingOvertime {
            record: read_record(row)?,
            full_name: row.get(7)?,
            user_code: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Excesos de la semana actual y las ocho anteriores, de la más reciente a la más antigua.
pub fn weekly_excess(db: &Connection, clock: &dyn Clock) -> Result<Vec<WeeklyExcess>, AppError> {
    let since = monday(parse_date(&madrid_date(clock.now()))?) - Days::new(EXCESS_WEEKS * 7);
    let worked = weekly_minutes(
        db,
        "select user_id, work_date, total_minutes from clock_entries
         where work_date >= ?1 and total_minutes is not null",
        since,
    )?;
    let recorded = weekly_minutes(
        db,
        "select user_id, work_date, minutes from overtime_records
         where work_date >= ?1 and kind = 'extra' and status <> 'rechazado'",
        since,
    )?;
    let mut weeks = Vec::new();
    for ((week, user_id), minutes) in worked {
        let user = users::get_user(db, &user_id)?;
        let target = (user.weekly_hours * 60.0).round() as u32;
        let known = recorded.get(&(week, user_id)).copied().unwrap_or(0);
        let excess = minutes.saturating_sub(target).saturating_sub(known);
        if excess > 0 {
            weeks.push(WeeklyExcess {
                user_id: user.id,
                full_name: user.full_name,
                week_start: week.to_string(),
                worked_minutes: minutes,
                target_minutes: target,
                excess_minutes: excess,
            });
        }
    }
    weeks.reverse();
    Ok(weeks)
}

/// Minutos extra de este año que cuentan para el tope, y el tope de esa persona.
pub fn yearly_overtime(
    db: &Connection,
    clock: &dyn Clock,
    user: &Profile,
) -> Result<(u32, u32), AppError> {
    let year = parse_date(&madrid_date(clock.now()))?.year();
    let mut statement = db.prepare_cached(
        "select work_date, minutes, kind from overtime_records
         where user_id = ?1 and status = 'aprobado' and work_date >= ?2 order by work_date",
    )?;
    // El año anterior también gasta descansos de los primeros meses de este.
    let mut rows = statement.query((&user.id, format!("{}-01-01", year - 1)))?;
    let (mut extras, mut rests) = (Vec::new(), Vec::new());
    while let Some(row) = rows.next()? {
        let record = (
            parse_date(&row.get::<_, String>(0)?)?,
            row.get::<_, u32>(1)?,
        );
        match row.get(2)? {
            OvertimeKind::Extra => extras.push(record),
            OvertimeKind::Compensacion => rests.push(record),
        }
    }
    let mut counted = 0;
    // Cada descanso compensa primero la hora extra más antigua de las que aún están en plazo.
    for (date, mut minutes) in extras {
        for (rest, left) in &mut rests {
            if *rest >= date && *rest <= date + REST_WITHIN {
                let used = minutes.min(*left);
                minutes -= used;
                *left -= used;
            }
        }
        if date.year() == year {
            counted += minutes;
        }
    }
    let share = (user.weekly_hours / FULL_WEEK_HOURS).min(1.0);
    Ok((counted, (YEARLY_LIMIT_MINUTES * share).round() as u32))
}

type Week = (NaiveDate, String);

/// Suma de minutos por semana y persona de una consulta con persona, fecha y minutos.
fn weekly_minutes(
    db: &Connection,
    query: &str,
    since: NaiveDate,
) -> Result<BTreeMap<Week, u32>, AppError> {
    let mut statement = db.prepare(query)?;
    let mut rows = statement.query([since.to_string()])?;
    let mut totals = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let date = parse_date(&row.get::<_, String>(1)?)?;
        *totals.entry((monday(date), row.get(0)?)).or_insert(0) += row.get::<_, u32>(2)?;
    }
    Ok(totals)
}

fn monday(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.weekday().num_days_from_monday().into())
}

fn insert(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    user_id: &str,
    kind: OvertimeKind,
    status: RequestStatus,
    hours: &ExtraHours,
) -> Result<OvertimeRecord, AppError> {
    parse_date(&hours.work_date)?;
    if hours.minutes <= 0 {
        return Err(AppError::invalid("La duración debe ser mayor que cero"));
    }
    let now = iso(clock.now());
    let reviewed = status != RequestStatus::Pendiente;
    let tx = begin(db)?;
    let id = new_id();
    tx.execute(
        "insert into overtime_records (id, user_id, work_date, minutes, kind, status, note,
           created_by, reviewed_by, reviewed_at, created_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        (
            &id,
            user_id,
            &hours.work_date,
            hours.minutes,
            kind,
            status,
            clean_note(&hours.note),
            &actor.user_id,
            reviewed.then_some(&actor.user_id),
            reviewed.then_some(&now),
            &now,
        ),
    )?;
    audit::record_change(&tx, clock, Some(actor), "overtime_records", &id, None)?;
    let record = record_by_id(&tx, &id)?;
    tx.commit()?;
    Ok(record)
}

fn record_by_id(db: &Connection, id: &str) -> Result<OvertimeRecord, AppError> {
    db.query_row(
        &format!("select {RECORD} from overtime_records o where o.id = ?1"),
        [id],
        read_record,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Solicitud no encontrada"))
}

fn read_record(row: &Row<'_>) -> rusqlite::Result<OvertimeRecord> {
    Ok(OvertimeRecord {
        id: row.get(0)?,
        user_id: row.get(1)?,
        work_date: row.get(2)?,
        minutes: row.get(3)?,
        kind: row.get(4)?,
        status: row.get(5)?,
        note: row.get(6)?,
    })
}

#[cfg(test)]
#[path = "overtime_tests.rs"]
mod tests;
