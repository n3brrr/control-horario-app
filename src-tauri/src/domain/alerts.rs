//! Lo que el administrador debería mirar. Solo informa: nada de esto impide fichar.

use chrono::{Days, TimeDelta};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_date, parse_iso},
    domain::{overtime, punch::minutes_between, shifts, users},
    error::AppError,
};

/// Una jornada abierta más tiempo no es un turno largo: falta la salida.
const LONGEST_SHIFT: TimeDelta = TimeDelta::hours(16);
/// Días durante los que se avisa de un límite. Después el aviso se retira solo.
const LIMIT_DAYS: u64 = 14;
const MIN_REST_MINUTES: u32 = 12 * 60;
const MAX_DAY_MINUTES: u32 = 9 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct OpenEntry {
    pub entry_id: String,
    pub full_name: String,
    pub work_date: String,
    pub clock_in: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MissingShift {
    pub shift_id: String,
    pub full_name: String,
    pub shift_date: String,
    pub starts_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct DisputedMonth {
    pub user_id: String,
    pub full_name: String,
    pub month: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum LimitKind {
    /// Poco descanso desde la jornada anterior.
    Rest,
    LongDay,
    /// Horas extra del año.
    YearlyOvertime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct LimitWarning {
    pub user_id: String,
    pub full_name: String,
    pub kind: LimitKind,
    /// Fecha de la jornada. Vacía en las horas extra del año.
    pub work_date: Option<String>,
    pub minutes: u32,
    pub limit_minutes: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Attention {
    /// Lo que espera a que el administrador haga algo. Los límites solo informan.
    pub count: u32,
    pub corrections: u32,
    /// Solicitudes, no días.
    pub absences: u32,
    pub overtime: u32,
    pub open_entries: Vec<OpenEntry>,
    pub missing_shifts: Vec<MissingShift>,
    pub disputed_months: Vec<DisputedMonth>,
    pub limits: Vec<LimitWarning>,
}

pub fn attention(db: &Connection, clock: &dyn Clock) -> Result<Attention, AppError> {
    let (corrections, absences, overtime) = db.query_row(
        "select (select count(*) from correction_requests where status = 'pendiente'),
           (select count(distinct group_id) from holidays where status = 'pendiente'),
           (select count(*) from overtime_records where status = 'pendiente')",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let mut attention = Attention {
        count: 0,
        corrections,
        absences,
        overtime,
        open_entries: open_entries(db, clock)?,
        missing_shifts: shifts::missing_shifts(db, clock)?
            .into_iter()
            .map(|(full_name, shift)| MissingShift {
                shift_id: shift.id,
                full_name,
                shift_date: shift.shift_date,
                starts_at: shift.starts_at,
            })
            .collect(),
        disputed_months: disputed_months(db)?,
        limits: limits(db, clock)?,
    };
    let lists = attention.open_entries.len()
        + attention.missing_shifts.len()
        + attention.disputed_months.len();
    attention.count =
        corrections + absences + overtime + u32::try_from(lists).map_err(AppError::internal)?;
    Ok(attention)
}

fn open_entries(db: &Connection, clock: &dyn Clock) -> Result<Vec<OpenEntry>, AppError> {
    let mut statement = db.prepare_cached(
        "select e.id, p.full_name, e.work_date, e.clock_in
         from clock_entries e join profiles p on p.id = e.user_id
         where e.status <> 'off' and e.clock_in <= ?1 order by e.clock_in",
    )?;
    let rows = statement.query_map([iso(clock.now() - LONGEST_SHIFT)], |row| {
        Ok(OpenEntry {
            entry_id: row.get(0)?,
            full_name: row.get(1)?,
            work_date: row.get(2)?,
            clock_in: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// De cualquier mes: solo desaparecen con una respuesta o si la persona lo revisa de nuevo.
fn disputed_months(db: &Connection) -> Result<Vec<DisputedMonth>, AppError> {
    let mut statement = db.prepare_cached(
        "select r.user_id, p.full_name, r.month
         from month_reviews r join profiles p on p.id = r.user_id
         where r.kind = 'no_conforme' and r.seq =
           (select max(seq) from month_reviews where user_id = r.user_id and month = r.month)
         order by r.month, p.full_name",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(DisputedMonth {
            user_id: row.get(0)?,
            full_name: row.get(1)?,
            month: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn limits(db: &Connection, clock: &dyn Clock) -> Result<Vec<LimitWarning>, AppError> {
    let today = parse_date(&madrid_date(clock.now()))?;
    let since = (today - Days::new(LIMIT_DAYS)).to_string();
    let mut statement = db.prepare_cached(
        "select e.user_id, p.full_name, e.work_date, e.clock_in, e.total_minutes,
           (select b.clock_out from clock_entries b
            where b.user_id = e.user_id and b.work_date < e.work_date
            order by b.work_date desc limit 1)
         from clock_entries e join profiles p on p.id = e.user_id
         where e.work_date >= ?1 and p.active = 1 order by e.work_date desc, p.full_name",
    )?;
    let mut rows = statement.query([since])?;
    let mut warnings = Vec::new();
    while let Some(row) = rows.next()? {
        let mut warn = |kind, minutes, limit_minutes| {
            warnings.push(LimitWarning {
                user_id: row.get(0)?,
                full_name: row.get(1)?,
                kind,
                work_date: row.get(2)?,
                minutes,
                limit_minutes,
            });
            Ok::<_, rusqlite::Error>(())
        };
        let clock_in = parse_iso(&row.get::<_, String>(3)?)?;
        if let Some(out) = row.get::<_, Option<String>>(5)? {
            let rest = minutes_between(parse_iso(&out)?, clock_in);
            if rest < MIN_REST_MINUTES {
                warn(LimitKind::Rest, rest, MIN_REST_MINUTES)?;
            }
        }
        if let Some(total) = row.get::<_, Option<u32>>(4)?
            && total > MAX_DAY_MINUTES
        {
            warn(LimitKind::LongDay, total, MAX_DAY_MINUTES)?;
        }
    }

    for user in users::list_users(db)?
        .into_iter()
        .filter(|user| user.active)
    {
        let (minutes, limit_minutes) = overtime::yearly_overtime(db, clock, &user)?;
        // Al 80 % todavía se está a tiempo de compensar.
        if minutes > 0 && minutes * 5 >= limit_minutes * 4 {
            warnings.push(LimitWarning {
                user_id: user.id,
                full_name: user.full_name,
                kind: LimitKind::YearlyOvertime,
                work_date: None,
                minutes,
                limit_minutes,
            });
        }
    }
    Ok(warnings)
}

#[cfg(test)]
#[path = "alerts_tests.rs"]
mod tests;
