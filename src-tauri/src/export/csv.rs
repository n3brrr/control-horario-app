//! CSV para hojas de cálculo en español: `;`, UTF-8 con BOM y líneas CRLF.

use csv::{Terminator, WriterBuilder};

use super::{Cell, Table};
use crate::error::AppError;

const BOM: &[u8] = b"\xEF\xBB\xBF";

pub(crate) fn table(table: &Table) -> Result<Vec<u8>, AppError> {
    let headers: Vec<&str> = table.columns.iter().map(|(name, _)| *name).collect();
    write(
        &headers,
        table.rows.iter().map(|row| row.iter().map(show).collect()),
    )
}

/// Los textos deben llegar ya neutralizados.
pub(crate) fn write(
    headers: &[&str],
    rows: impl Iterator<Item = Vec<String>>,
) -> Result<Vec<u8>, AppError> {
    let mut writer = WriterBuilder::new()
        .delimiter(b';')
        .terminator(Terminator::CRLF)
        .from_writer(BOM.to_vec());
    writer.write_record(headers).map_err(AppError::internal)?;
    for row in rows {
        writer.write_record(row).map_err(AppError::internal)?;
    }
    writer.into_inner().map_err(AppError::internal)
}

/// Una hoja de cálculo ejecutaría como fórmula un texto que empiece así.
pub(crate) fn neutralise(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.into()
    }
}

fn show(cell: &Cell) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Text(text) => neutralise(text),
        Cell::Number(number) => number.to_string(),
        Cell::Date(date) => {
            let mut parts: Vec<&str> = date.split('-').collect();
            parts.reverse();
            parts.join("/")
        }
        Cell::Time(time) => time.clone(),
        Cell::Duration(minutes) => format!("{}:{:02}", minutes / 60, minutes % 60),
    }
}
