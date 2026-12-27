//! Excel con fechas, horas y duraciones de verdad, para poder ordenar y sumar.

use rust_xlsxwriter::{Color, ExcelDateTime, Format, FormatAlign, Workbook, XlsxError};

use super::{Cell, Table};
use crate::error::AppError;

pub(crate) fn tables(tables: &[Table]) -> Result<Vec<u8>, AppError> {
    build(tables).map_err(AppError::internal)
}

fn build(tables: &[Table]) -> Result<Vec<u8>, XlsxError> {
    let header = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x3B_5C96))
        .set_align(FormatAlign::Center);
    let date = Format::new().set_num_format("dd/mm/yyyy");
    let time = Format::new().set_num_format("hh:mm");
    let duration = Format::new().set_num_format("[h]:mm");

    let mut workbook = Workbook::new();
    for table in tables {
        let sheet = workbook.add_worksheet().set_name(table.name)?;
        for (column, (name, width)) in (0..).zip(&table.columns) {
            sheet.write_string_with_format(0, column, *name, &header)?;
            sheet.set_column_width(column, *width)?;
        }
        for (row, cells) in (1..).zip(&table.rows) {
            for (column, cell) in (0..).zip(cells) {
                match cell {
                    Cell::Empty => continue,
                    // `write_string` guarda siempre texto, también si empieza por «=».
                    Cell::Text(text) => sheet.write_string(row, column, text)?,
                    Cell::Number(number) => sheet.write_number(row, column, *number)?,
                    Cell::Date(text) => {
                        let value = ExcelDateTime::parse_from_str(text)?;
                        sheet.write_datetime_with_format(row, column, &value, &date)?
                    }
                    Cell::Time(text) => {
                        let value = ExcelDateTime::parse_from_str(&format!("{text}:00"))?;
                        sheet.write_datetime_with_format(row, column, &value, &time)?
                    }
                    Cell::Duration(minutes) => {
                        let days = f64::from(*minutes) / 1440.0;
                        sheet.write_number_with_format(row, column, days, &duration)?
                    }
                };
            }
        }
        sheet.set_freeze_panes(1, 0)?;
        if let (Ok(rows), Ok(columns)) = (
            u32::try_from(table.rows.len()),
            u16::try_from(table.columns.len()),
        ) && rows > 0
        {
            sheet.autofilter(0, 0, rows, columns - 1)?;
        }
    }
    workbook.save_to_buffer()
}
