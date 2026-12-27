//! Informes y registro anual. Los totales se calculan solo aquí: pantalla, Excel, CSV y PDF
//! reciben los mismos.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::Serialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_date},
    domain::{
        chain::hex,
        punch::{self, Action, Break, ClockEntry, ENTRY, Source, Status, read_entry},
        users::{self, Profile},
    },
    error::AppError,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Company {
    pub name: String,
    pub tax_id: String,
}

/// Suma de jornadas terminadas. Las abiertas solo se cuentan aparte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Totals {
    pub days_worked: u32,
    pub total_minutes: u32,
    pub break_minutes: u32,
    pub open_days: u32,
}

impl Totals {
    pub(crate) fn add(&mut self, entry: &ClockEntry) {
        match (entry.status, entry.total_minutes) {
            (Status::Off, Some(minutes)) => {
                self.days_worked += 1;
                self.total_minutes += minutes;
                self.break_minutes += entry.total_break_minutes;
            }
            _ => self.open_days += 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ReportRow {
    pub full_name: String,
    pub user_code: u8,
    pub entry: ClockEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct EmployeeTotals {
    pub user_id: String,
    pub full_name: String,
    pub user_code: u8,
    pub totals: Totals,
}

/// Jornadas entre dos fechas, de toda la plantilla o de una persona.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Report {
    pub company: Company,
    pub generated_at: String,
    pub from: String,
    pub to: String,
    /// Persona elegida. Vacío si es toda la plantilla.
    pub employee: Option<String>,
    pub rows: Vec<ReportRow>,
    pub by_employee: Vec<EmployeeTotals>,
    pub totals: Totals,
}

/// Incluye a quien está de baja: sus jornadas siguen siendo parte del registro.
pub fn load_report(
    db: &Connection,
    clock: &dyn Clock,
    from: &str,
    to: &str,
    user_id: Option<&str>,
) -> Result<Report, AppError> {
    if parse_date(from)? > parse_date(to)? {
        return Err(AppError::invalid(
            "La fecha inicial no puede ser posterior a la final",
        ));
    }
    let employee = user_id
        .map(|id| users::get_user(db, id).map(|user| user.full_name))
        .transpose()?;

    let people = users::list_users(db)?;
    let person = |id: &str| people.iter().find(|user| user.id == id);
    let mut statement = db.prepare(&format!(
        "select {ENTRY} from clock_entries
         where work_date between ?1 and ?2 and (?3 is null or user_id = ?3)
         order by work_date, clock_in, id"
    ))?;
    let mut rows = Vec::new();
    let mut totals = Totals::default();
    let mut by_employee: Vec<EmployeeTotals> = Vec::new();
    for entry in statement.query_map((from, to, user_id), read_entry)? {
        let entry = entry?;
        let Profile {
            full_name,
            user_code,
            ..
        } = person(&entry.user_id)
            .ok_or_else(|| AppError::internal("jornada sin empleado"))?
            .clone();
        totals.add(&entry);
        let known = by_employee.iter().position(|e| e.user_id == entry.user_id);
        let index = known.unwrap_or_else(|| {
            by_employee.push(EmployeeTotals {
                user_id: entry.user_id.clone(),
                full_name: full_name.clone(),
                user_code,
                totals: Totals::default(),
            });
            by_employee.len() - 1
        });
        by_employee[index].totals.add(&entry);
        rows.push(ReportRow {
            full_name,
            user_code,
            entry,
        });
    }
    by_employee.sort_by(|a, b| (a.user_code, &a.full_name).cmp(&(b.user_code, &b.full_name)));
    Ok(Report {
        company: company(db)?,
        generated_at: iso(clock.now()),
        from: from.into(),
        to: to.into(),
        employee,
        rows,
        by_employee,
        totals,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct WorkDay {
    pub entry: ClockEntry,
    pub breaks: Vec<Break>,
}

/// Fichaje original, tal y como se guardó.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct RecordEvent {
    pub work_date: String,
    pub action: Action,
    pub occurred_at: String,
    pub source: Source,
    pub clock_suspect: bool,
}

/// Corrección aprobada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct RecordCorrection {
    pub work_date: String,
    pub clock_in: Option<String>,
    pub clock_out: Option<String>,
    pub break_minutes: u32,
    pub reason: String,
    pub reviewed_at: Option<String>,
}

/// Contenido del registro anual: lo que protege la huella.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct WorkRecordContent {
    pub company: Company,
    pub employee: String,
    pub user_code: u8,
    pub year: u16,
    pub days: Vec<WorkDay>,
    pub events: Vec<RecordEvent>,
    pub corrections: Vec<RecordCorrection>,
    pub totals: Totals,
    /// Horas extra aprobadas en el año.
    pub overtime_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct WorkRecord {
    pub content: WorkRecordContent,
    /// SHA-256 completo del contenido. El mismo registro da siempre la misma huella.
    pub fingerprint: String,
    pub generated_at: String,
    /// Años que se pueden elegir: los que tienen jornadas y el actual, del más reciente al más antiguo.
    pub years: Vec<u16>,
}

/// Una jornada pertenece al año de su fecha en Madrid, y sus fichajes van con ella.
pub fn load_work_record(
    db: &Connection,
    clock: &dyn Clock,
    user_id: &str,
    year: u16,
) -> Result<WorkRecord, AppError> {
    if !(1000..=9999).contains(&year) {
        return Err(AppError::invalid("Indica un año válido"));
    }
    let user = users::get_user(db, user_id)?;
    let (from, to) = (format!("{year}-01-01"), format!("{year}-12-31"));
    let range = (user_id, from.as_str(), to.as_str());

    let mut totals = Totals::default();
    let days = punch::entries_between(db, user_id, &from, &to)?
        .into_iter()
        .map(|entry| {
            totals.add(&entry);
            let breaks = punch::state_of(db, Some(entry.clone()))?.breaks;
            Ok(WorkDay { entry, breaks })
        })
        .collect::<Result<_, AppError>>()?;
    let events = collect(
        db,
        "select c.work_date, e.action, e.occurred_at, e.source, e.clock_suspect
         from punch_events e join clock_entries c on c.id = e.entry_id
         where c.user_id = ?1 and c.work_date between ?2 and ?3 order by e.seq",
        range,
        |row| {
            Ok(RecordEvent {
                work_date: row.get(0)?,
                action: row.get(1)?,
                occurred_at: row.get(2)?,
                source: row.get(3)?,
                clock_suspect: row.get(4)?,
            })
        },
    )?;
    let corrections = collect(
        db,
        "select work_date, requested_clock_in, requested_clock_out, requested_break_minutes,
           reason, reviewed_at from correction_requests
         where user_id = ?1 and work_date between ?2 and ?3 and status = 'aprobado'
         order by work_date, reviewed_at",
        range,
        |row| {
            Ok(RecordCorrection {
                work_date: row.get(0)?,
                clock_in: row.get(1)?,
                clock_out: row.get(2)?,
                break_minutes: row.get(3)?,
                reason: row.get(4)?,
                reviewed_at: row.get(5)?,
            })
        },
    )?;
    let overtime_minutes = db.query_row(
        "select coalesce(sum(minutes), 0) from overtime_records
         where user_id = ?1 and work_date between ?2 and ?3
           and status = 'aprobado' and kind = 'extra'",
        range,
        |row| row.get(0),
    )?;

    let content = WorkRecordContent {
        company: company(db)?,
        employee: user.full_name,
        user_code: user.user_code,
        year,
        days,
        events,
        corrections,
        totals,
        overtime_minutes,
    };
    let canonical = serde_json::to_vec(&content).map_err(AppError::internal)?;
    Ok(WorkRecord {
        fingerprint: hex(&Sha256::digest(canonical)),
        content,
        generated_at: iso(clock.now()),
        years: years(db, clock, user_id)?,
    })
}

fn years(db: &Connection, clock: &dyn Clock, user_id: &str) -> Result<Vec<u16>, AppError> {
    let current: u16 = madrid_date(clock.now())[..4]
        .parse()
        .map_err(AppError::internal)?;
    collect(
        db,
        "select cast(substr(work_date, 1, 4) as integer) from clock_entries where user_id = ?1
         union select ?2 order by 1 desc",
        (user_id, current),
        |row| row.get(0),
    )
}

pub(crate) fn company(db: &Connection) -> Result<Company, AppError> {
    let read = |key: &str| {
        db.query_row("select value from settings where key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()
        .map(Option::unwrap_or_default)
    };
    Ok(Company {
        name: read("company_name")?,
        tax_id: read("company_tax_id")?,
    })
}

fn collect<T>(
    db: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, AppError> {
    let mut statement = db.prepare(sql)?;
    let rows = statement.query_map(params, read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
#[path = "reports_tests.rs"]
mod tests;
