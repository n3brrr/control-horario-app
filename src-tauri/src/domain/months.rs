//! Cierre mensual: cada persona revisa el resumen de su mes y dice si está conforme.
//!
//! La huella cubre solo horas y totales. Si algo de eso cambia después, la revisión deja de
//! valer y se vuelve a pedir, pero nunca se borra.

use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{Connection, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, madrid_date, parse_date},
    domain::{
        Actor, Role, audit, begin,
        chain::hex,
        clean_note, new_id, punch,
        reports::{Company, Totals, company},
        sql_enum, users,
    },
    error::AppError,
};

/// Meses terminados que se reclaman si nunca se han revisado. Los anteriores no se piden.
const REQUESTED_MONTHS: u32 = 2;
/// Cambia si cambia lo que cubre la huella.
const FINGERPRINT_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum ReviewKind {
    Conforme,
    NoConforme,
    /// Del administrador a un «No conforme».
    Respuesta,
}

sql_enum!(ReviewKind {
    Conforme = "conforme",
    NoConforme = "no_conforme",
    Respuesta = "respuesta",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum MonthState {
    /// Sin jornadas: no hay nada que revisar.
    Empty,
    /// El mes no ha terminado.
    InProgress,
    /// Algo pendiente de ese mes puede cambiar el resumen.
    Blocked,
    Pending,
    /// Se revisó, pero el resumen ha cambiado desde entonces.
    Changed,
    Agreed,
    Disputed,
    /// El administrador ha respondido a la disconformidad.
    Answered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MonthDay {
    pub work_date: String,
    pub clock_in: String,
    pub clock_out: Option<String>,
    pub break_minutes: u32,
    pub total_minutes: Option<u32>,
    /// Motivo de la última corrección, si la hubo.
    pub edit_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MonthReview {
    pub kind: ReviewKind,
    pub comment: Option<String>,
    pub author: String,
    pub created_at: String,
    /// Se refiere al resumen tal y como está ahora.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MonthSummary {
    pub company: Company,
    pub user_id: String,
    pub employee: String,
    pub user_code: u8,
    pub month: String,
    pub days: Vec<MonthDay>,
    pub totals: Totals,
    /// Horas extra y compensaciones aprobadas con fecha de ese mes.
    pub extra_minutes: u32,
    pub compensated_minutes: u32,
    pub state: MonthState,
    /// Por qué no se puede revisar todavía.
    pub blocked_by: Option<String>,
    /// Hay un «No conforme» sin responder, aunque el resumen haya cambiado después.
    pub open_dispute: bool,
    /// De la más antigua a la más reciente.
    pub reviews: Vec<MonthReview>,
    pub fingerprint: String,
    pub generated_at: String,
}

/// Una persona con jornadas en el mes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MonthOverview {
    pub user_id: String,
    pub full_name: String,
    pub user_code: u8,
    pub active: bool,
    pub month: String,
    pub state: MonthState,
    pub blocked_by: Option<String>,
    pub total_minutes: u32,
    /// Comentario de la última revisión, si sigue valiendo o espera respuesta.
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct MonthAnswer {
    pub month: String,
    /// La del resumen que la persona estaba viendo.
    pub fingerprint: String,
    pub agree: bool,
    pub comment: String,
}

/// Lo que cubre la huella. No reutiliza otras estructuras: un campo nuevo en ellas
/// anularía todas las revisiones guardadas.
#[derive(Serialize)]
struct Signed<'a> {
    version: u8,
    user_id: &'a str,
    month: &'a str,
    days: Vec<SignedDay<'a>>,
    extra_minutes: u32,
    compensated_minutes: u32,
}

#[derive(Serialize)]
struct SignedDay<'a> {
    work_date: &'a str,
    clock_in: &'a str,
    clock_out: Option<&'a str>,
    break_minutes: u32,
    total_minutes: Option<u32>,
}

pub fn load_month(
    db: &Connection,
    clock: &dyn Clock,
    user_id: &str,
    month: &str,
) -> Result<MonthSummary, AppError> {
    let first = parse_month(month)?;
    let last = first + Months::new(1) - chrono::Days::new(1);
    let (from, to) = (first.to_string(), last.to_string());
    let user = users::get_user(db, user_id)?;

    let mut totals = Totals::default();
    let days: Vec<MonthDay> = punch::entries_between(db, user_id, &from, &to)?
        .into_iter()
        .map(|entry| {
            totals.add(&entry);
            MonthDay {
                work_date: entry.work_date,
                clock_in: entry.clock_in,
                clock_out: entry.clock_out,
                break_minutes: entry.total_break_minutes,
                total_minutes: entry.total_minutes,
                edit_reason: entry.edit_reason,
            }
        })
        .collect();
    let (extra_minutes, compensated_minutes) = db.query_row(
        "select coalesce(sum(case kind when 'extra' then minutes end), 0),
           coalesce(sum(case kind when 'compensacion' then minutes end), 0)
         from overtime_records
         where user_id = ?1 and work_date between ?2 and ?3 and status = 'aprobado'",
        (user_id, &from, &to),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let fingerprint = fingerprint(&Signed {
        version: FINGERPRINT_VERSION,
        user_id,
        month,
        days: days
            .iter()
            .map(|day| SignedDay {
                work_date: &day.work_date,
                clock_in: &day.clock_in,
                clock_out: day.clock_out.as_deref(),
                break_minutes: day.break_minutes,
                total_minutes: day.total_minutes,
            })
            .collect(),
        extra_minutes,
        compensated_minutes,
    })?;

    let reviews = reviews(db, user_id, month, &fingerprint)?;
    // Cuenta lo que vio la persona: una respuesta no equivale a que haya visto los cambios.
    let seen = reviews
        .iter()
        .rfind(|review| review.kind != ReviewKind::Respuesta)
        .is_some_and(|review| review.current);
    let open_dispute = reviews
        .last()
        .is_some_and(|review| review.kind == ReviewKind::NoConforme);
    let (state, blocked_by) = if days.is_empty() {
        (MonthState::Empty, None)
    } else if month >= current_month(clock).as_str() {
        (MonthState::InProgress, None)
    } else if seen {
        let state = match reviews.last().map(|review| review.kind) {
            Some(ReviewKind::NoConforme) => MonthState::Disputed,
            Some(ReviewKind::Respuesta) => MonthState::Answered,
            _ => MonthState::Agreed,
        };
        (state, None)
    } else if let Some(reason) = blocker(db, user_id, &from, &to, totals.open_days)? {
        (MonthState::Blocked, Some(reason.into()))
    } else if reviews.is_empty() {
        (MonthState::Pending, None)
    } else {
        (MonthState::Changed, None)
    };

    Ok(MonthSummary {
        company: company(db)?,
        user_id: user.id,
        employee: user.full_name,
        user_code: user.user_code,
        month: month.into(),
        days,
        totals,
        extra_minutes,
        compensated_minutes,
        state,
        blocked_by,
        open_dispute,
        reviews,
        fingerprint,
        generated_at: iso(clock.now()),
    })
}

/// La persona dice si está conforme con su mes.
pub fn review_month(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    answer: MonthAnswer,
) -> Result<MonthSummary, AppError> {
    let comment = clean_note(&answer.comment);
    if !answer.agree && comment.is_none() {
        return Err(AppError::invalid("Explica con qué no estás conforme"));
    }
    let tx = begin(db)?;
    let summary = load_month(&tx, clock, &actor.user_id, &answer.month)?;
    match summary.state {
        MonthState::Pending | MonthState::Changed | MonthState::Answered => {}
        MonthState::Empty => return Err(AppError::conflict("Ese mes no tiene jornadas")),
        MonthState::InProgress => return Err(AppError::conflict("Ese mes no ha terminado")),
        MonthState::Agreed | MonthState::Disputed => {
            return Err(AppError::conflict("Ya has revisado ese mes"));
        }
        MonthState::Blocked => {
            return Err(AppError::conflict(summary.blocked_by.unwrap_or_default()));
        }
    }
    if summary.fingerprint != answer.fingerprint {
        return Err(AppError::conflict(
            "El resumen ha cambiado mientras lo mirabas. Revísalo de nuevo.",
        ));
    }
    let kind = if answer.agree {
        ReviewKind::Conforme
    } else {
        ReviewKind::NoConforme
    };
    insert(&tx, clock, actor, &summary, kind, comment)?;
    let summary = load_month(&tx, clock, &actor.user_id, &answer.month)?;
    tx.commit()?;
    Ok(summary)
}

/// El administrador responde a un «No conforme» y lo cierra. La disconformidad se conserva.
pub fn answer_month(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    user_id: &str,
    month: &str,
    comment: &str,
) -> Result<MonthSummary, AppError> {
    if actor.role != Role::Admin {
        return Err(AppError::forbidden());
    }
    let comment = clean_note(comment).ok_or_else(|| AppError::invalid("Escribe la respuesta"))?;
    let tx = begin(db)?;
    let summary = load_month(&tx, clock, user_id, month)?;
    if !summary.open_dispute {
        return Err(AppError::conflict(
            "Ese mes no tiene ninguna disconformidad por responder",
        ));
    }
    insert(
        &tx,
        clock,
        actor,
        &summary,
        ReviewKind::Respuesta,
        Some(comment),
    )?;
    let summary = load_month(&tx, clock, user_id, month)?;
    tx.commit()?;
    Ok(summary)
}

/// Meses que se le reclaman a una persona, del más antiguo al más reciente.
pub fn months_to_review(
    db: &Connection,
    clock: &dyn Clock,
    user_id: &str,
) -> Result<Vec<String>, AppError> {
    let mut months = Vec::new();
    for month in requested_months(clock)? {
        let state = load_month(db, clock, user_id, &month)?.state;
        if matches!(state, MonthState::Pending | MonthState::Changed) {
            months.push(month);
        }
    }
    // Los que ya revisó y han cambiado se vuelven a pedir, sean de cuando sean.
    let mut statement =
        db.prepare_cached("select distinct month from month_reviews where user_id = ?1")?;
    let reviewed = statement
        .query_map([user_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for month in reviewed {
        if !months.contains(&month)
            && load_month(db, clock, user_id, &month)?.state == MonthState::Changed
        {
            months.push(month);
        }
    }
    months.sort();
    Ok(months)
}

/// Quién tiene jornadas en el mes, también si ya está de baja, y cómo va su revisión.
pub fn months_overview(
    db: &Connection,
    clock: &dyn Clock,
    month: &str,
) -> Result<Vec<MonthOverview>, AppError> {
    parse_month(month)?;
    let mut people = Vec::new();
    for user in users::list_users(db)? {
        let summary = load_month(db, clock, &user.id, month)?;
        if summary.state != MonthState::Empty {
            people.push(overview(summary, user.active));
        }
    }
    people.sort_by(|a, b| (a.user_code, &a.full_name).cmp(&(b.user_code, &b.full_name)));
    Ok(people)
}

fn overview(summary: MonthSummary, active: bool) -> MonthOverview {
    let open_dispute = summary.open_dispute;
    let comment = summary
        .reviews
        .into_iter()
        .next_back()
        .filter(|review| review.current || open_dispute)
        .and_then(|review| review.comment);
    MonthOverview {
        user_id: summary.user_id,
        full_name: summary.employee,
        user_code: summary.user_code,
        active,
        month: summary.month,
        state: summary.state,
        blocked_by: summary.blocked_by,
        total_minutes: summary.totals.total_minutes,
        comment,
    }
}

/// Lo que todavía puede cambiar el resumen.
fn blocker(
    db: &Connection,
    user_id: &str,
    from: &str,
    to: &str,
    open_days: u32,
) -> Result<Option<&'static str>, AppError> {
    if open_days > 0 {
        return Ok(Some("Hay una jornada sin cerrar en ese mes"));
    }
    let pending = |table: &str| {
        db.query_row(
            &format!(
                "select exists (select 1 from {table} where user_id = ?1
                   and work_date between ?2 and ?3 and status = 'pendiente')"
            ),
            (user_id, from, to),
            |row| row.get::<_, bool>(0),
        )
    };
    Ok(if pending("correction_requests")? {
        Some("Hay una corrección de ese mes por revisar")
    } else if pending("overtime_records")? {
        Some("Hay horas extra de ese mes por revisar")
    } else {
        None
    })
}

fn insert(
    tx: &Connection,
    clock: &dyn Clock,
    actor: &Actor,
    summary: &MonthSummary,
    kind: ReviewKind,
    comment: Option<&str>,
) -> Result<(), AppError> {
    let id = new_id();
    tx.execute(
        "insert into month_reviews (id, user_id, month, kind, comment, fingerprint, created_by,
           created_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            &id,
            &summary.user_id,
            &summary.month,
            kind,
            comment,
            &summary.fingerprint,
            &actor.user_id,
            iso(clock.now()),
        ),
    )?;
    audit::record_change(tx, clock, Some(actor), "month_reviews", &id, None)
}

fn reviews(
    db: &Connection,
    user_id: &str,
    month: &str,
    fingerprint: &str,
) -> Result<Vec<MonthReview>, AppError> {
    let mut statement = db.prepare_cached(
        "select r.kind, r.comment, p.full_name, r.created_at, r.fingerprint = ?3
         from month_reviews r join profiles p on p.id = r.created_by
         where r.user_id = ?1 and r.month = ?2 order by r.seq",
    )?;
    let read = |row: &Row<'_>| {
        Ok(MonthReview {
            kind: row.get(0)?,
            comment: row.get(1)?,
            author: row.get(2)?,
            created_at: row.get(3)?,
            current: row.get(4)?,
        })
    };
    let rows = statement.query_map((user_id, month, fingerprint), read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn fingerprint(content: &Signed<'_>) -> Result<String, AppError> {
    let canonical = serde_json::to_vec(content).map_err(AppError::internal)?;
    Ok(hex(&Sha256::digest(canonical)))
}

fn requested_months(clock: &dyn Clock) -> Result<Vec<String>, AppError> {
    let current = parse_month(&current_month(clock))?;
    Ok((1..=REQUESTED_MONTHS)
        .rev()
        .map(|back| month_of(current - Months::new(back)))
        .collect())
}

fn current_month(clock: &dyn Clock) -> String {
    madrid_date(clock.now())[..7].into()
}

fn month_of(date: NaiveDate) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

/// Primer día de un mes `YYYY-MM` recibido de la interfaz.
fn parse_month(month: &str) -> Result<NaiveDate, AppError> {
    parse_date(&format!("{month}-01")).map_err(|_| AppError::invalid("Indica un mes válido"))
}

#[cfg(test)]
#[path = "months_tests.rs"]
mod tests;
