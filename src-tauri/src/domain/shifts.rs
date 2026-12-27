//! Turnos planificados. Se guardan en hora de Madrid; si el fin no es posterior al inicio,
//! el turno acaba al día siguiente.

use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, TimeDelta, Utc, Weekday};
use rusqlite::{Connection, Row, params_from_iter};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, from_madrid, iso, madrid_date, parse_date, parse_iso},
    domain::{
        Actor, audit, begin, clean_note, new_id,
        punch::{ClockEntry, ENTRY, minutes_between, read_entry},
        sql_enum, users,
    },
    error::AppError,
};

const SHIFT: &str = "id, user_id, shift_date, start_time, end_time, break_minutes, location,
    notes, status";
/// Antelación con la que un fichaje de la fecha anterior sigue siendo de este turno.
const EARLY_ARRIVAL: TimeDelta = TimeDelta::hours(2);
/// Margen antes de avisar de que nadie ha fichado un turno.
const GRACE: TimeDelta = TimeDelta::minutes(15);
/// Un turno que empieza desde esta hora es de tarde, y el que acaba hasta la otra, de mañana.
const AFTERNOON_STARTS: &str = "14:00";
const MORNING_ENDS: &str = "15:00";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum ShiftStatus {
    Draft,
    Published,
}

sql_enum!(ShiftStatus {
    Draft = "draft",
    Published = "published",
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Shift {
    pub id: String,
    pub user_id: String,
    pub shift_date: String,
    pub start_time: String,
    pub end_time: String,
    pub break_minutes: u32,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub status: ShiftStatus,
    pub starts_at: String,
    pub ends_at: String,
    /// Minutos de trabajo, sin la pausa.
    pub minutes: u32,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ShiftInput {
    pub user_id: String,
    pub shift_date: String,
    pub start_time: String,
    pub end_time: String,
    pub break_minutes: i32,
    pub location: String,
    pub notes: String,
    pub status: ShiftStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct CopyResult {
    pub created: u32,
    /// Los que se solapaban con otro turno o eran de alguien de baja.
    pub skipped: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum AdherenceStatus {
    Ok,
    Late,
    EarlyLeave,
    Missing,
    /// Sin fichaje, con una ausencia aprobada que cubre el turno.
    Excused,
    /// Sin fichaje, pero el turno aún no ha terminado.
    Pending,
}

/// Un turno publicado y la jornada que le corresponde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ShiftAdherence {
    pub shift: Shift,
    pub entry: Option<ClockEntry>,
    pub status: AdherenceStatus,
    pub late_minutes: u32,
    pub early_leave_minutes: u32,
}

struct Range {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

/// Turnos de toda la plantilla entre dos fechas, también los borradores.
pub fn list_shifts(db: &Connection, from: &str, to: &str) -> Result<Vec<Shift>, AppError> {
    select(db, "shift_date between ?1 and ?2", &[from, to])
}

pub fn my_shifts(
    db: &Connection,
    user_id: &str,
    from: &str,
    to: &str,
) -> Result<Vec<Shift>, AppError> {
    select(
        db,
        "user_id = ?1 and status = 'published' and shift_date between ?2 and ?3",
        &[user_id, from, to],
    )
}

/// Crea un turno o cambia el que tiene ese identificador.
pub fn save_shift(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: Option<&str>,
    input: ShiftInput,
) -> Result<Shift, AppError> {
    let tx = begin(db)?;
    let range = range(&input.shift_date, &input.start_time, &input.end_time)?;
    let breaks = u32::try_from(input.break_minutes)
        .map_err(|_| AppError::invalid("La pausa no puede ser negativa"))?;
    if breaks > minutes_between(range.start, range.end) {
        return Err(AppError::invalid(
            "La pausa no puede durar más que el turno",
        ));
    }
    let old = match id {
        Some(id) => {
            shift_by_id(&tx, id)?;
            audit::snapshot(&tx, "shifts", id)?
        }
        None => None,
    };
    if !users::get_user(&tx, &input.user_id)?.active {
        return Err(AppError::conflict(
            "Está de baja: no se le pueden asignar turnos",
        ));
    }
    if let Some(other) = overlapping(&tx, &input.user_id, &input.shift_date, &range, id)? {
        return Err(AppError::conflict(format!(
            "Se solapa con su turno del {} de {} a {}",
            parse_date(&other.shift_date)?.format("%d/%m/%Y"),
            other.start_time,
            other.end_time
        )));
    }

    let id = id.map_or_else(new_id, Into::into);
    // Al cambiar un turno se conserva quién lo creó y cuándo.
    tx.execute(
        "insert into shifts (id, user_id, shift_date, start_time, end_time, break_minutes,
           location, notes, status, created_by, created_at, updated_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)
         on conflict (id) do update set user_id = ?2, shift_date = ?3, start_time = ?4,
           end_time = ?5, break_minutes = ?6, location = ?7, notes = ?8, status = ?9,
           updated_at = ?11",
        (
            &id,
            &input.user_id,
            &input.shift_date,
            &input.start_time,
            &input.end_time,
            breaks,
            clean_note(&input.location),
            clean_note(&input.notes),
            input.status,
            &actor.user_id,
            iso(clock.now()),
        ),
    )?;
    audit::record_change(&tx, clock, Some(actor), "shifts", &id, old)?;
    let shift = shift_by_id(&tx, &id)?;
    tx.commit()?;
    Ok(shift)
}

pub fn delete_shift(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
) -> Result<(), AppError> {
    let tx = begin(db)?;
    shift_by_id(&tx, id)?;
    let old = audit::snapshot(&tx, "shifts", id)?;
    tx.execute("delete from shifts where id = ?1", [id])?;
    audit::record_change(&tx, clock, Some(actor), "shifts", id, old)?;
    tx.commit()?;
    Ok(())
}

/// Copia la semana anterior como borradores. Repetirlo no duplica: lo ya copiado se solapa.
pub fn copy_week(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    week_start: &str,
) -> Result<CopyResult, AppError> {
    let monday = parse_monday(week_start)?;
    let week = Days::new(7);
    let tx = begin(db)?;
    let previous = list_shifts(
        &tx,
        &(monday - week).to_string(),
        &(monday - Days::new(1)).to_string(),
    )?;
    let mut result = CopyResult {
        created: 0,
        skipped: 0,
    };
    for shift in previous {
        let date = (parse_date(&shift.shift_date)? + week).to_string();
        let range = range(&date, &shift.start_time, &shift.end_time)?;
        if !users::get_user(&tx, &shift.user_id)?.active
            || overlapping(&tx, &shift.user_id, &date, &range, None)?.is_some()
        {
            result.skipped += 1;
            continue;
        }
        let id = new_id();
        tx.execute(
            "insert into shifts (id, user_id, shift_date, start_time, end_time, break_minutes,
               location, notes, created_by, created_at, updated_at)
             select ?1, user_id, ?2, start_time, end_time, break_minutes, location, notes, ?3, ?4, ?4
             from shifts where id = ?5",
            (&id, &date, &actor.user_id, iso(clock.now()), &shift.id),
        )?;
        audit::record_change(&tx, clock, Some(actor), "shifts", &id, None)?;
        result.created += 1;
    }
    tx.commit()?;
    Ok(result)
}

/// Publica los borradores de la semana y devuelve cuántos eran.
pub fn publish_week(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    week_start: &str,
) -> Result<u32, AppError> {
    let sunday = parse_monday(week_start)? + Days::new(6);
    let tx = begin(db)?;
    let mut shifts = list_shifts(&tx, week_start, &sunday.to_string())?;
    shifts.retain(|shift| shift.status == ShiftStatus::Draft);
    for shift in &shifts {
        let old = audit::snapshot(&tx, "shifts", &shift.id)?;
        tx.execute(
            "update shifts set status = 'published', updated_at = ?2 where id = ?1",
            (&shift.id, iso(clock.now())),
        )?;
        audit::record_change(&tx, clock, Some(actor), "shifts", &shift.id, old)?;
    }
    tx.commit()?;
    Ok(shifts.len() as u32)
}

/// Compara los turnos publicados de la semana con lo fichado.
pub fn week_adherence(
    db: &Connection,
    clock: &dyn Clock,
    week_start: &str,
) -> Result<Vec<ShiftAdherence>, AppError> {
    let monday = parse_monday(week_start)?;
    adherence(db, clock, monday, monday + Days::new(6))
}

/// Turnos publicados de ayer y de hoy que nadie ha fichado, con el nombre de la persona.
pub fn missing_shifts(
    db: &Connection,
    clock: &dyn Clock,
) -> Result<Vec<(String, Shift)>, AppError> {
    let now = clock.now();
    let today = parse_date(&madrid_date(now))?;
    let mut missing = Vec::new();
    for ShiftAdherence {
        shift,
        entry,
        status,
        ..
    } in adherence(db, clock, today - Days::new(1), today)?
    {
        if entry.is_some() || status == AdherenceStatus::Excused {
            continue;
        }
        let (start, end) = (parse_iso(&shift.starts_at)?, parse_iso(&shift.ends_at)?);
        let expected = match time_off(db, &shift)? {
            TimeOff::FirstHalf => start + (end - start) / 2,
            TimeOff::None | TimeOff::Whole => start,
        };
        let user = users::get_user(db, &shift.user_id)?;
        if user.active && expected + GRACE <= now {
            missing.push((user.full_name, shift));
        }
    }
    Ok(missing)
}

/// Parte de un turno que cubre una ausencia aprobada.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TimeOff {
    None,
    FirstHalf,
    Whole,
}

/// Media jornada libre cubre entero un turno que cae en esa mitad del día.
fn time_off(db: &Connection, shift: &Shift) -> Result<TimeOff, AppError> {
    let mut statement = db.prepare_cached(
        "select coalesce(sum(half_day in ('none', 'am')), 0) > 0,
           coalesce(sum(half_day in ('none', 'pm')), 0) > 0
         from holidays where user_id = ?1 and holiday_date = ?2 and status = 'aprobado'",
    )?;
    let (morning, afternoon): (bool, bool) = statement
        .query_row([&shift.user_id, &shift.shift_date], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    // Las horas `HH:MM` se ordenan como texto.
    let in_afternoon = shift.start_time.as_str() >= AFTERNOON_STARTS;
    let in_morning = shift.start_time < shift.end_time && shift.end_time.as_str() <= MORNING_ENDS;
    Ok(match (morning, afternoon) {
        (true, true) => TimeOff::Whole,
        (true, false) if in_morning => TimeOff::Whole,
        (false, true) if in_afternoon => TimeOff::Whole,
        (true, false) if !in_afternoon => TimeOff::FirstHalf,
        _ => TimeOff::None,
    })
}

fn adherence(
    db: &Connection,
    clock: &dyn Clock,
    first: NaiveDate,
    last: NaiveDate,
) -> Result<Vec<ShiftAdherence>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {ENTRY} from clock_entries where work_date between ?1 and ?2"
    ))?;
    // Un turno de noche se puede fichar ya al día siguiente.
    let entries = statement
        .query_map(
            [
                (first - Days::new(1)).to_string(),
                (last + Days::new(1)).to_string(),
            ],
            read_entry,
        )?
        .collect::<Result<Vec<_>, _>>()?;
    list_shifts(db, &first.to_string(), &last.to_string())?
        .into_iter()
        .filter(|shift| shift.status == ShiftStatus::Published)
        .map(|shift| {
            let off = time_off(db, &shift)?;
            compare(shift, &entries, off == TimeOff::Whole, clock.now())
        })
        .collect()
}

fn compare(
    shift: Shift,
    entries: &[ClockEntry],
    day_off: bool,
    now: DateTime<Utc>,
) -> Result<ShiftAdherence, AppError> {
    let (start, end) = (parse_iso(&shift.starts_at)?, parse_iso(&shift.ends_at)?);
    let mut best: Option<(TimeDelta, &ClockEntry)> = None;
    for entry in entries.iter().filter(|e| e.user_id == shift.user_id) {
        let clock_in = parse_iso(&entry.clock_in)?;
        let clock_out = entry.clock_out.as_deref().map(parse_iso).transpose()?;
        // El de la misma fecha vale si coincide en algo con el turno. El de otra, solo si
        // se entró durante el turno o poco antes.
        let same_shift = if entry.work_date == shift.shift_date {
            clock_in < end && clock_out.is_none_or(|out| out > start)
        } else {
            start - EARLY_ARRIVAL <= clock_in && clock_in < end
        };
        let distance = (clock_in - start).abs();
        if same_shift && best.is_none_or(|(closest, _)| distance < closest) {
            best = Some((distance, entry));
        }
    }
    let entry = best.map(|(_, entry)| entry.clone());
    let (late_minutes, early_leave_minutes) = match &entry {
        None => (0, 0),
        Some(entry) => (
            minutes_between(start, parse_iso(&entry.clock_in)?),
            match &entry.clock_out {
                Some(out) => minutes_between(parse_iso(out)?, end),
                None => 0,
            },
        ),
    };
    let status = match &entry {
        None if day_off => AdherenceStatus::Excused,
        None if end < now => AdherenceStatus::Missing,
        None => AdherenceStatus::Pending,
        Some(_) if late_minutes > 0 => AdherenceStatus::Late,
        Some(_) if early_leave_minutes > 0 => AdherenceStatus::EarlyLeave,
        Some(_) => AdherenceStatus::Ok,
    };
    Ok(ShiftAdherence {
        shift,
        entry,
        status,
        late_minutes,
        early_leave_minutes,
    })
}

fn parse_monday(text: &str) -> Result<NaiveDate, AppError> {
    let date = parse_date(text)?;
    if date.weekday() == Weekday::Mon {
        Ok(date)
    } else {
        Err(AppError::invalid("La semana debe empezar en lunes"))
    }
}

fn range(date: &str, start: &str, end: &str) -> Result<Range, AppError> {
    let date = parse_date(date)?;
    let (from, to) = (parse_time(start)?, parse_time(end)?);
    let last = if to > from { date } else { date + Days::new(1) };
    Ok(Range {
        start: instant(date, from)?,
        end: instant(last, to)?,
    })
}

fn parse_time(text: &str) -> Result<NaiveTime, AppError> {
    NaiveTime::parse_from_str(text, "%H:%M")
        .ok()
        .filter(|time| time.format("%H:%M").to_string() == text)
        .ok_or_else(|| AppError::invalid("Indica una hora de inicio y de fin válidas"))
}

/// La hora que se salta en primavera cuenta como la siguiente que existe.
fn instant(date: NaiveDate, time: NaiveTime) -> Result<DateTime<Utc>, AppError> {
    let local = date.and_time(time);
    from_madrid(local)
        .or_else(|| from_madrid(local + TimeDelta::hours(1)))
        .ok_or_else(|| AppError::internal(format!("hora local sin instante: {local}")))
}

/// Otro turno de la misma persona que coincide en algún momento.
fn overlapping(
    db: &Connection,
    user_id: &str,
    date: &str,
    range: &Range,
    except: Option<&str>,
) -> Result<Option<Shift>, AppError> {
    let date = parse_date(date)?;
    let near = select(
        db,
        "user_id = ?1 and shift_date between ?2 and ?3",
        &[
            user_id,
            &(date - Days::new(1)).to_string(),
            &(date + Days::new(1)).to_string(),
        ],
    )?;
    for shift in near {
        if Some(shift.id.as_str()) != except
            && range.start < parse_iso(&shift.ends_at)?
            && parse_iso(&shift.starts_at)? < range.end
        {
            return Ok(Some(shift));
        }
    }
    Ok(None)
}

fn shift_by_id(db: &Connection, id: &str) -> Result<Shift, AppError> {
    select(db, "id = ?1", &[id])?
        .pop()
        .ok_or_else(|| AppError::not_found("Turno no encontrado"))
}

fn select(db: &Connection, filter: &str, values: &[&str]) -> Result<Vec<Shift>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {SHIFT} from shifts where {filter} order by shift_date, start_time, id"
    ))?;
    let mut rows = statement.query(params_from_iter(values))?;
    let mut shifts = Vec::new();
    while let Some(row) = rows.next()? {
        shifts.push(read_shift(row)?);
    }
    Ok(shifts)
}

fn read_shift(row: &Row<'_>) -> Result<Shift, AppError> {
    let (shift_date, start_time, end_time): (String, String, String) =
        (row.get(2)?, row.get(3)?, row.get(4)?);
    let range = range(&shift_date, &start_time, &end_time)?;
    let break_minutes = row.get(5)?;
    Ok(Shift {
        id: row.get(0)?,
        user_id: row.get(1)?,
        break_minutes,
        location: row.get(6)?,
        notes: row.get(7)?,
        status: row.get(8)?,
        starts_at: iso(range.start),
        ends_at: iso(range.end),
        minutes: minutes_between(range.start, range.end).saturating_sub(break_minutes),
        shift_date,
        start_time,
        end_time,
    })
}

#[cfg(test)]
#[path = "shifts_tests.rs"]
mod tests;
