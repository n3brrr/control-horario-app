//! Ausencias por días y festivos. Una solicitud de varios días comparte `group_id`.

use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_date},
    domain::{
        Actor, Decision, RequestStatus, Role, already_reviewed, audit, begin, clean_note, new_id,
        sql_enum, users,
    },
    error::{AppError, ErrorCode},
};

const HOLIDAY: &str = "id, holiday_date, name, type, status, user_id, half_day, group_id, note";
/// Lo que descuenta una fila del saldo.
const DAY_VALUE: &str = "case when half_day = 'none' then 1.0 else 0.5 end";
/// Diferencia máxima entre el primer y el último día.
const MAX_RANGE_DAYS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum AbsenceType {
    Festivo,
    Vacaciones,
    Baja,
    PermisoRetribuido,
    AsuntosPropios,
    Formacion,
    MaternidadPaternidad,
    AusenciaInjustificada,
}

sql_enum!(AbsenceType {
    Festivo = "festivo",
    Vacaciones = "vacaciones",
    Baja = "baja",
    PermisoRetribuido = "permiso_retribuido",
    AsuntosPropios = "asuntos_propios",
    Formacion = "formacion",
    MaternidadPaternidad = "maternidad_paternidad",
    AusenciaInjustificada = "ausencia_injustificada",
});

impl AbsenceType {
    fn label(self) -> &'static str {
        match self {
            Self::Festivo => "Festivo",
            Self::Vacaciones => "Vacaciones",
            Self::Baja => "Baja",
            Self::PermisoRetribuido => "Permiso retribuido",
            Self::AsuntosPropios => "Asuntos propios",
            Self::Formacion => "Formación",
            Self::MaternidadPaternidad => "Maternidad / paternidad",
            Self::AusenciaInjustificada => "Ausencia injustificada",
        }
    }

    fn employee_can_request(self) -> bool {
        matches!(
            self,
            Self::Vacaciones | Self::PermisoRetribuido | Self::AsuntosPropios | Self::Formacion
        )
    }

    /// Los fines de semana y festivos forman parte de la ausencia.
    fn includes_non_working(self) -> bool {
        matches!(
            self,
            Self::Baja | Self::MaternidadPaternidad | Self::AusenciaInjustificada
        )
    }

    fn needs_reason(self) -> bool {
        self.includes_non_working() || self == Self::PermisoRetribuido
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum HalfDay {
    None,
    Am,
    Pm,
}

sql_enum!(HalfDay {
    None = "none",
    Am = "am",
    Pm = "pm",
});

/// Un día de ausencia de una persona, o un festivo si no tiene `user_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Holiday {
    pub id: String,
    pub holiday_date: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: AbsenceType,
    pub status: RequestStatus,
    pub user_id: Option<String>,
    pub half_day: HalfDay,
    pub group_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct NewAbsence {
    #[serde(rename = "type")]
    pub kind: AbsenceType,
    pub start: String,
    pub end: String,
    /// Tramo del primer día. En una ausencia de un solo día, el de ese día.
    pub start_half: HalfDay,
    pub end_half: HalfDay,
    pub note: String,
    /// Contar también fines de semana y festivos. Solo se tiene en cuenta al administrador.
    pub include_non_working: bool,
}

/// Días de vacaciones de un año. `remaining` ya descuenta los pendientes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct VacationBalance {
    pub allowance: f64,
    pub approved: f64,
    pub pending: f64,
    pub remaining: f64,
}

/// El año de una persona: sus ausencias, los festivos y su saldo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct AbsenceYear {
    pub days: Vec<Holiday>,
    pub balance: VacationBalance,
}

/// Guarda una ausencia y devuelve su grupo. La del empleado queda pendiente; la del
/// administrador, aprobada.
pub fn request_absence(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    user_id: &str,
    new: NewAbsence,
) -> Result<String, AppError> {
    let admin = actor.role == Role::Admin;
    if !admin && user_id != actor.user_id {
        return Err(AppError::forbidden());
    }
    if new.kind == AbsenceType::Festivo {
        return Err(AppError::invalid(
            "Los festivos se gestionan desde el calendario",
        ));
    }
    if !admin && !new.kind.employee_can_request() {
        return Err(AppError::new(
            ErrorCode::Forbidden,
            "No puedes solicitar ese tipo de ausencia",
        ));
    }
    let (start, end) = (parse_date(&new.start)?, parse_date(&new.end)?);
    if end < start {
        return Err(AppError::invalid(
            "La fecha de fin no puede ser anterior al inicio",
        ));
    }
    if (end - start).num_days() > MAX_RANGE_DAYS {
        return Err(AppError::invalid("El rango no puede superar 60 días"));
    }
    if new.kind == AbsenceType::Vacaciones && start.year() != end.year() {
        return Err(AppError::invalid(
            "Las vacaciones deben estar dentro del mismo año",
        ));
    }
    if !admin && new.start < madrid_date(clock.now()) {
        return Err(AppError::invalid(
            "No puedes solicitar ausencias con fecha pasada",
        ));
    }
    let note = clean_note(&new.note);
    if new.kind.needs_reason() && note.is_none() {
        return Err(AppError::invalid(
            "Indica el motivo o la justificación de la ausencia",
        ));
    }

    let tx = begin(db)?;
    users::get_user(&tx, user_id)?;
    let every_day = new.kind.includes_non_working() || (admin && new.include_non_working);
    let mut days = Vec::new();
    for day in start.iter_days().take_while(|day| *day <= end) {
        if every_day || is_working_day(&tx, day)? {
            days.push((day, HalfDay::None));
        }
    }
    let Some(last) = days.len().checked_sub(1) else {
        return Err(AppError::invalid("El rango no contiene días laborables"));
    };
    if last == 0 && new.start_half == HalfDay::None {
        days[0].1 = new.end_half;
    } else {
        if last > 0 {
            days[last].1 = new.end_half;
        }
        days[0].1 = new.start_half;
    }

    if new.kind == AbsenceType::Vacaciones {
        let asked = days
            .iter()
            .map(|(_, half)| if *half == HalfDay::None { 1.0 } else { 0.5 })
            .sum();
        let left = balance(&tx, user_id, start.year())?.remaining;
        require_balance(left, asked, "pides")?;
    }

    let group = new_id();
    let status = if admin {
        RequestStatus::Aprobado
    } else {
        RequestStatus::Pendiente
    };
    for (day, half) in days {
        let taken: bool = tx.query_row(
            "select exists (select 1 from holidays where user_id = ?1 and holiday_date = ?2
               and status <> 'rechazado' and (half_day = 'none' or ?3 = 'none' or half_day = ?3))",
            (user_id, day.to_string(), half),
            |row| row.get(0),
        )?;
        if taken {
            return Err(AppError::conflict(format!(
                "Ya hay una ausencia el {} en ese tramo",
                day.format("%d/%m/%Y")
            )));
        }
        let id = new_id();
        tx.execute(
            "insert into holidays (id, holiday_date, name, type, status, user_id, half_day,
               group_id, note, created_by, created_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            (
                &id,
                day.to_string(),
                new.kind.label(),
                new.kind,
                status,
                user_id,
                half,
                &group,
                note,
                &actor.user_id,
                iso(clock.now()),
            ),
        )?;
        audit::record_change(&tx, clock, Some(actor), "holidays", &id, None)?;
    }
    tx.commit()?;
    Ok(group)
}

/// Aprueba o rechaza una solicitud completa. Devuelve cuántos días cambió.
pub fn review_absence(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    group_id: &str,
    decision: Decision,
) -> Result<u32, AppError> {
    let tx = begin(db)?;
    let rows = group_rows(&tx, group_id)?;
    let first = rows.first().ok_or_else(not_found)?;
    if first.status != RequestStatus::Pendiente {
        return Err(already_reviewed());
    }
    if let (Decision::Aprobado, AbsenceType::Vacaciones, Some(user_id)) =
        (decision, first.kind, &first.user_id)
    {
        let asked = rows
            .iter()
            .map(|row| {
                if row.half_day == HalfDay::None {
                    1.0
                } else {
                    0.5
                }
            })
            .sum();
        let year = parse_date(&first.holiday_date)?.year();
        let balance = balance(&tx, user_id, year)?;
        // Las demás pendientes no cuentan: también están por decidir.
        require_balance(
            (balance.allowance - balance.approved).max(0.0),
            asked,
            "pide",
        )?;
    }
    for row in &rows {
        let old = audit::snapshot(&tx, "holidays", &row.id)?;
        tx.execute(
            "update holidays set status = ?2 where id = ?1",
            (&row.id, decision.status()),
        )?;
        audit::record_change(&tx, clock, Some(actor), "holidays", &row.id, old)?;
    }
    tx.commit()?;
    Ok(rows.len() as u32)
}

/// Retira una ausencia completa: el empleado, solo las suyas pendientes.
pub fn cancel_absence(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    group_id: &str,
) -> Result<u32, AppError> {
    let tx = begin(db)?;
    let rows = group_rows(&tx, group_id)?;
    let first = rows.first().ok_or_else(not_found)?;
    if actor.role != Role::Admin {
        // Lo ajeno responde igual que lo que no existe.
        if first.user_id.as_ref() != Some(&actor.user_id) {
            return Err(not_found());
        }
        if rows
            .iter()
            .any(|row| row.status != RequestStatus::Pendiente)
        {
            return Err(AppError::conflict(
                "Solo puedes retirar solicitudes pendientes",
            ));
        }
    }
    for row in &rows {
        delete(&tx, clock, actor, &row.id)?;
    }
    tx.commit()?;
    Ok(rows.len() as u32)
}

pub fn absence_year(db: &Connection, user_id: &str, year: i32) -> Result<AbsenceYear, AppError> {
    Ok(AbsenceYear {
        days: select(
            db,
            "(user_id = ?1 or user_id is null) and holiday_date between ?2 and ?3",
            &[
                user_id,
                &format!("{year:04}-01-01"),
                &format!("{year:04}-12-31"),
            ],
        )?,
        balance: balance(db, user_id, year)?,
    })
}

/// Festivos y ausencias de toda la plantilla entre dos fechas.
pub fn team_absences(db: &Connection, from: &str, to: &str) -> Result<Vec<Holiday>, AppError> {
    select(db, "holiday_date between ?1 and ?2", &[from, to])
}

/// Todos los días por revisar, sean del año que sean.
pub fn pending_absences(db: &Connection) -> Result<Vec<Holiday>, AppError> {
    select(db, "status = 'pendiente'", &[])
}

pub fn add_public_holiday(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    date: &str,
    name: &str,
) -> Result<(), AppError> {
    parse_date(date)?;
    let tx = begin(db)?;
    let exists: bool = tx.query_row(
        "select exists (select 1 from holidays where user_id is null and holiday_date = ?1)",
        [date],
        |row| row.get(0),
    )?;
    if exists {
        return Err(AppError::conflict("Ese día ya es festivo"));
    }
    let id = new_id();
    tx.execute(
        "insert into holidays (id, holiday_date, name, type, created_by, created_at)
         values (?1, ?2, ?3, 'festivo', ?4, ?5)",
        (
            &id,
            date,
            clean_note(name).unwrap_or("Festivo"),
            &actor.user_id,
            iso(clock.now()),
        ),
    )?;
    audit::record_change(&tx, clock, Some(actor), "holidays", &id, None)?;
    tx.commit()?;
    Ok(())
}

pub fn remove_public_holiday(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
) -> Result<(), AppError> {
    let tx = begin(db)?;
    tx.query_row(
        "select 1 from holidays where id = ?1 and user_id is null",
        [id],
        |_| Ok(()),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Festivo no encontrado"))?;
    delete(&tx, clock, actor, id)?;
    tx.commit()?;
    Ok(())
}

fn delete(tx: &Connection, clock: &dyn Clock, actor: &Actor, id: &str) -> Result<(), AppError> {
    let old = audit::snapshot(tx, "holidays", id)?;
    tx.execute("delete from holidays where id = ?1", [id])?;
    audit::record_change(tx, clock, Some(actor), "holidays", id, old)
}

fn balance(db: &Connection, user_id: &str, year: i32) -> Result<VacationBalance, AppError> {
    let allowance = users::get_user(db, user_id)?.vacation_days_year;
    let (approved, pending): (f64, f64) = db.query_row(
        &format!(
            "select coalesce(sum(case when status = 'aprobado' then {DAY_VALUE} end), 0.0),
               coalesce(sum(case when status = 'pendiente' then {DAY_VALUE} end), 0.0)
             from holidays where user_id = ?1 and type = 'vacaciones'
               and substr(holiday_date, 1, 4) = ?2"
        ),
        (user_id, format!("{year:04}")),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(VacationBalance {
        allowance,
        approved,
        pending,
        remaining: (allowance - approved - pending).max(0.0),
    })
}

fn require_balance(left: f64, asked: f64, verb: &str) -> Result<(), AppError> {
    if asked <= left {
        return Ok(());
    }
    let text = |days: f64| days.to_string().replace('.', ",");
    Err(AppError::conflict(format!(
        "No hay saldo de vacaciones suficiente: quedan {} días y {verb} {}",
        text(left),
        text(asked)
    )))
}

fn is_working_day(db: &Connection, day: NaiveDate) -> Result<bool, AppError> {
    if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
        return Ok(false);
    }
    Ok(db.query_row(
        "select not exists (select 1 from holidays where user_id is null and holiday_date = ?1)",
        [day.to_string()],
        |row| row.get(0),
    )?)
}

fn not_found() -> AppError {
    AppError::not_found("Solicitud no encontrada")
}

fn group_rows(db: &Connection, group_id: &str) -> Result<Vec<Holiday>, AppError> {
    select(db, "group_id = ?1", &[group_id])
}

fn select(db: &Connection, filter: &str, values: &[&str]) -> Result<Vec<Holiday>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {HOLIDAY} from holidays where {filter} order by holiday_date, half_day"
    ))?;
    let rows = statement.query_map(params_from_iter(values), read_holiday)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn read_holiday(row: &Row<'_>) -> rusqlite::Result<Holiday> {
    Ok(Holiday {
        id: row.get(0)?,
        holiday_date: row.get(1)?,
        name: row.get(2)?,
        kind: row.get(3)?,
        status: row.get(4)?,
        user_id: row.get(5)?,
        half_day: row.get(6)?,
        group_id: row.get(7)?,
        note: row.get(8)?,
    })
}

#[cfg(test)]
#[path = "absences_tests.rs"]
mod tests;
