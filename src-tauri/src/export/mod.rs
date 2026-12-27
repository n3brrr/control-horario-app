//! Archivos que salen de la app. Excel y CSV parten de la misma tabla, así que no pueden
//! decir cosas distintas.

pub mod csv;
pub(crate) mod full;
pub mod save;
pub mod xlsx;

use serde::Deserialize;
use ts_rs::TS;

use crate::{
    clock::{madrid_minute, parse_iso},
    domain::{
        punch::{Action, Source, Status},
        reports::{Report, Totals, WorkRecord},
    },
    error::AppError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum SheetFormat {
    Xlsx,
    Csv,
}

/// Valor de una celda, sin formato: cada archivo lo escribe a su manera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cell {
    Empty,
    /// Texto escrito por una persona o fijo. Nunca se interpreta como fórmula.
    Text(String),
    Number(u32),
    /// `YYYY-MM-DD`
    Date(String),
    /// `HH:MM`
    Time(String),
    /// Duración en minutos, que se enseña como `h:mm`.
    Duration(u32),
}

pub(crate) struct Table {
    pub name: &'static str,
    /// Título y ancho de cada columna.
    pub columns: Vec<(&'static str, u8)>,
    pub rows: Vec<Vec<Cell>>,
}

fn text(value: impl Into<String>) -> Cell {
    Cell::Text(value.into())
}

fn optional(value: Option<&str>) -> Cell {
    value.map_or(Cell::Empty, text)
}

/// Fecha y hora en Madrid de un instante guardado.
fn moment(instant: Option<&str>) -> Result<(Cell, Cell), AppError> {
    let Some(instant) = instant else {
        return Ok((Cell::Empty, Cell::Empty));
    };
    let local = madrid_minute(parse_iso(instant)?);
    let (date, time) = local
        .split_once('T')
        .ok_or_else(|| AppError::internal("fecha sin hora"))?;
    Ok((Cell::Date(date.into()), Cell::Time(time.into())))
}

fn yes_no(value: bool) -> Cell {
    text(if value { "Sí" } else { "No" })
}

fn status(status: Status) -> Cell {
    text(match status {
        Status::Off => "Terminada",
        Status::Working | Status::Paused => "Sin cerrar",
    })
}

pub(crate) fn report_table(report: &Report) -> Result<Table, AppError> {
    let rows = report.rows.iter().map(|row| {
        let entry = &row.entry;
        let (_, clock_in) = moment(Some(&entry.clock_in))?;
        let (exit_date, clock_out) = moment(entry.clock_out.as_deref())?;
        Ok(vec![
            Cell::Number(row.user_code.into()),
            text(&row.full_name),
            Cell::Date(entry.work_date.clone()),
            clock_in,
            exit_date,
            clock_out,
            Cell::Number(entry.total_break_minutes),
            entry.total_minutes.map_or(Cell::Empty, Cell::Number),
            entry.total_minutes.map_or(Cell::Empty, Cell::Duration),
            status(entry.status),
            yes_no(entry.edited_at.is_some()),
            optional(entry.edit_reason.as_deref()),
        ])
    });
    Ok(Table {
        name: "Fichajes",
        columns: vec![
            ("Código", 9),
            ("Empleado", 28),
            ("Fecha", 12),
            ("Entrada", 10),
            ("Fecha de salida", 16),
            ("Salida", 10),
            ("Pausas (min)", 14),
            ("Total (min)", 13),
            ("Total (h:mm)", 14),
            ("Estado", 12),
            ("Corregido", 12),
            ("Motivo", 40),
        ],
        rows: rows.collect::<Result<_, AppError>>()?,
    })
}

fn totals_cells(totals: &Totals) -> [Cell; 5] {
    [
        Cell::Number(totals.days_worked),
        Cell::Number(totals.break_minutes),
        Cell::Number(totals.total_minutes),
        Cell::Duration(totals.total_minutes),
        Cell::Number(totals.open_days),
    ]
}

pub(crate) fn report_tables(report: &Report) -> Result<Vec<Table>, AppError> {
    let mut rows: Vec<Vec<Cell>> = report
        .by_employee
        .iter()
        .map(|person| {
            let mut row = vec![
                Cell::Number(person.user_code.into()),
                text(&person.full_name),
            ];
            row.extend(totals_cells(&person.totals));
            row
        })
        .collect();
    let mut all = vec![Cell::Empty, text("TOTAL")];
    all.extend(totals_cells(&report.totals));
    rows.push(all);
    let totals = Table {
        name: "Totales",
        columns: vec![
            ("Código", 9),
            ("Empleado", 28),
            ("Jornadas terminadas", 21),
            ("Pausas (min)", 14),
            ("Total (min)", 13),
            ("Total (h:mm)", 14),
            ("Jornadas sin cerrar", 21),
        ],
        rows,
    };
    Ok(vec![report_table(report)?, totals])
}

pub(crate) fn record_tables(record: &WorkRecord) -> Result<Vec<Table>, AppError> {
    let content = &record.content;
    let totals = &content.totals;
    let summary = Table {
        name: "Resumen",
        columns: vec![("Dato", 24), ("Valor", 70)],
        rows: [
            ("Empresa", text(&content.company.name)),
            ("CIF o NIF", text(&content.company.tax_id)),
            ("Empleado", text(&content.employee)),
            ("Código", Cell::Number(content.user_code.into())),
            ("Año", Cell::Number(content.year.into())),
            ("Generado el", moment(Some(&record.generated_at))?.0),
            ("Jornadas terminadas", Cell::Number(totals.days_worked)),
            ("Jornadas sin cerrar", Cell::Number(totals.open_days)),
            ("Horas trabajadas", Cell::Duration(totals.total_minutes)),
            ("Pausas", Cell::Duration(totals.break_minutes)),
            (
                "Horas extra aprobadas",
                Cell::Duration(content.overtime_minutes),
            ),
            ("Huella SHA-256", text(&record.fingerprint)),
        ]
        .into_iter()
        .map(|(label, value)| vec![text(label), value])
        .collect(),
    };

    let mut days = Vec::new();
    let mut breaks = Vec::new();
    for day in &content.days {
        let entry = &day.entry;
        let (_, clock_in) = moment(Some(&entry.clock_in))?;
        let (exit_date, clock_out) = moment(entry.clock_out.as_deref())?;
        days.push(vec![
            Cell::Date(entry.work_date.clone()),
            clock_in,
            exit_date,
            clock_out,
            Cell::Number(entry.total_break_minutes),
            entry.total_minutes.map_or(Cell::Empty, Cell::Number),
            entry.total_minutes.map_or(Cell::Empty, Cell::Duration),
            status(entry.status),
            yes_no(entry.edited_at.is_some()),
            optional(entry.edit_reason.as_deref()),
        ]);
        for pause in &day.breaks {
            breaks.push(vec![
                Cell::Date(entry.work_date.clone()),
                moment(Some(&pause.started_at))?.1,
                moment(pause.ended_at.as_deref())?.1,
                Cell::Number(pause.duration_minutes),
            ]);
        }
    }
    let events = content.events.iter().map(|event| {
        let (date, time) = moment(Some(&event.occurred_at))?;
        Ok(vec![
            Cell::Date(event.work_date.clone()),
            date,
            time,
            text(match event.action {
                Action::In => "Entrada",
                Action::BreakStart => "Inicio de pausa",
                Action::BreakEnd => "Fin de pausa",
                Action::Out => "Salida",
            }),
            text(match event.source {
                Source::Kiosk => "Pantalla de fichar",
                Source::App => "Mi espacio",
                Source::Admin => "Administración",
            }),
            yes_no(event.clock_suspect),
        ])
    });
    let corrections = content.corrections.iter().map(|correction| {
        Ok(vec![
            Cell::Date(correction.work_date.clone()),
            moment(correction.clock_in.as_deref())?.1,
            moment(correction.clock_out.as_deref())?.1,
            Cell::Number(correction.break_minutes),
            text(&correction.reason),
            moment(correction.reviewed_at.as_deref())?.0,
        ])
    });
    Ok(vec![
        summary,
        Table {
            name: "Jornada",
            columns: vec![
                ("Fecha", 12),
                ("Entrada", 10),
                ("Fecha de salida", 16),
                ("Salida", 10),
                ("Pausas (min)", 14),
                ("Total (min)", 13),
                ("Total (h:mm)", 14),
                ("Estado", 12),
                ("Corregido", 12),
                ("Motivo", 40),
            ],
            rows: days,
        },
        Table {
            name: "Pausas",
            columns: vec![("Fecha", 12), ("Inicio", 10), ("Fin", 10), ("Minutos", 10)],
            rows: breaks,
        },
        Table {
            name: "Fichajes",
            columns: vec![
                ("Jornada", 12),
                ("Fecha", 12),
                ("Hora", 10),
                ("Acción", 18),
                ("Origen", 20),
                ("Hora sospechosa", 18),
            ],
            rows: events.collect::<Result<_, AppError>>()?,
        },
        Table {
            name: "Correcciones",
            columns: vec![
                ("Fecha", 12),
                ("Entrada", 10),
                ("Salida", 10),
                ("Pausas (min)", 14),
                ("Motivo", 45),
                ("Aprobada el", 14),
            ],
            rows: corrections.collect::<Result<_, AppError>>()?,
        },
    ])
}

#[cfg(test)]
mod tests;
