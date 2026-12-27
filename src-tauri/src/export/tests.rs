use std::{io::Read, path::PathBuf, sync::Mutex};

use super::{save::FilePicker, *};
use crate::{
    domain::{Role, reports::load_report, reports::load_work_record},
    error::ErrorCode,
    testkit::TestApp,
};

fn sample() -> (TestApp, Report) {
    let mut app = TestApp::new();
    let ana = app.user("Ana Muñoz; \"la jefa\"\nLópez", 2, Role::Employee);
    let evil = app.user("=HYPERLINK(\"http://x\")", 3, Role::Employee);
    app.day(&ana, "2026-12-01 09:00", "2026-12-01 17:00", 30);
    app.day(&evil, "2026-12-01 22:00", "2026-12-02 06:00", 0);
    app.day(&ana, "2026-12-02 09:00", "2026-12-02 10:05", 0);
    let report = load_report(&app.db, &app.clock, "2026-12-01", "2026-12-31", None).unwrap();
    (app, report)
}

fn csv_text(report: &Report) -> String {
    String::from_utf8(csv::table(&report_table(report).unwrap()).unwrap()).unwrap()
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    ::csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes())
        .records()
        .map(|row| row.unwrap().iter().map(Into::into).collect())
        .collect()
}

/// Partes de un Excel, que por dentro es un ZIP con archivos XML.
fn xlsx_part(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

#[test]
fn every_row_has_employee_and_code() {
    let (_app, report) = sample();
    let table = report_table(&report).unwrap();
    assert_eq!(
        (table.columns[0].0, table.columns[1].0),
        ("Código", "Empleado")
    );
    assert_eq!(table.rows.len(), 3);
    for (row, cells) in report.rows.iter().zip(&table.rows) {
        assert_eq!(cells[0], Cell::Number(row.user_code.into()));
        assert_eq!(cells[1], Cell::Text(row.full_name.clone()));
        assert_eq!(cells.len(), table.columns.len());
    }
}

#[test]
fn csv_has_bom_and_semicolon() {
    let (_app, report) = sample();
    let text = csv_text(&report);
    assert!(text.starts_with("\u{feff}Código;Empleado;Fecha;Entrada;"));
    assert!(text.contains(";01/12/2026;09:00;01/12/2026;17:00;30;450;7:30;Terminada;No;\r\n"));
}

#[test]
fn csv_neutralises_formulas() {
    let (_app, report) = sample();
    let rows = csv_rows(&csv_text(&report));
    assert_eq!(rows[1][1], "'=HYPERLINK(\"http://x\")");
    for start in ["=", "+", "-", "@", "\t", "\r"] {
        let text = format!("{start}1");
        assert_eq!(csv::neutralise(&text), format!("'{text}"));
    }
    assert_eq!(csv::neutralise("a=1"), "a=1");
}

#[test]
fn csv_quotes_newlines_and_quotes() {
    let (_app, report) = sample();
    let text = csv_text(&report);
    assert!(text.contains("\"Ana Muñoz; \"\"la jefa\"\"\nLópez\""));
    let rows = csv_rows(&text);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][1], "Ana Muñoz; \"la jefa\"\nLópez");
}

#[test]
fn xlsx_text_is_never_a_formula() {
    let (_app, report) = sample();
    let bytes = xlsx::tables(&report_tables(&report).unwrap()).unwrap();
    for sheet in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        assert!(!xlsx_part(&bytes, sheet).contains("<f>"));
    }
    assert!(xlsx_part(&bytes, "xl/sharedStrings.xml").contains(">=HYPERLINK("));
}

#[test]
fn overnight_shift_shows_exit_date() {
    let (_app, report) = sample();
    let row = &report_table(&report).unwrap().rows[1];
    assert_eq!(row[2], Cell::Date("2026-12-01".into()));
    assert_eq!(row[3], Cell::Time("22:00".into()));
    assert_eq!(row[4], Cell::Date("2026-12-02".into()));
    assert_eq!(row[5], Cell::Time("06:00".into()));
}

/// Criterio 5-B: el mismo informe da los mismos totales en cada formato y en SQL.
#[test]
fn excel_and_csv_add_up_to_the_same_totals_as_sql() {
    let (app, report) = sample();
    let sql: u32 = app
        .db
        .query_row("select sum(total_minutes) from clock_entries", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(sql, 450 + 480 + 65);
    let csv: u32 = csv_rows(&csv_text(&report))
        .iter()
        .map(|row| row[7].parse::<u32>().unwrap())
        .sum();
    assert_eq!((report.totals.total_minutes, csv), (sql, sql));

    let bytes = xlsx::tables(&report_tables(&report).unwrap()).unwrap();
    let cells = |sheet: &str, column: &str| -> Vec<u32> {
        let xml = xlsx_part(&bytes, sheet);
        xml.split(&format!("<c r=\"{column}"))
            .skip(2) // Lo anterior a la primera celda y la cabecera.
            .map(|cell| {
                let value = cell.split_once("<v>").unwrap().1;
                value.split_once('<').unwrap().0.parse().unwrap()
            })
            .collect()
    };
    assert_eq!(
        cells("xl/worksheets/sheet1.xml", "H").iter().sum::<u32>(),
        sql
    );
    let totals = cells("xl/worksheets/sheet2.xml", "E");
    assert_eq!(totals.last(), Some(&sql));
    assert_eq!(totals[..totals.len() - 1].iter().sum::<u32>(), sql);
}

#[test]
fn the_annual_record_includes_its_whole_fingerprint() {
    let (app, report) = sample();
    let user = &report.rows[1].entry.user_id;
    let record = load_work_record(&app.db, &app.clock, user, 2026).unwrap();
    let bytes = xlsx::tables(&record_tables(&record).unwrap()).unwrap();
    assert!(xlsx_part(&bytes, "xl/sharedStrings.xml").contains(&record.fingerprint));
}

struct Fixed(Option<PathBuf>, Mutex<String>);

impl FilePicker for Fixed {
    fn save(&self, name: &str) -> Option<PathBuf> {
        *self.1.lock().unwrap() = name.into();
        self.0.clone()
    }
    fn folder(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn backup(&self) -> Option<PathBuf> {
        None
    }
}

#[test]
fn saves_where_the_person_chose_and_nowhere_else() {
    let dir = tempfile::TempDir::new().unwrap();
    let pick = |name: &str| Fixed(Some(dir.path().join(name)), Mutex::default());
    let saved = save::save(&pick("a.csv"), "x.csv", b"uno")
        .unwrap()
        .unwrap();
    assert!(saved.ends_with("a.csv"));
    save::save(&pick("a.csv"), "x.csv", b"dos").unwrap();
    assert_eq!(std::fs::read(dir.path().join("a.csv")).unwrap(), b"dos");

    // Sin extensión se añade, y nunca encima de un archivo por el que no se ha preguntado.
    let error = save::save(&pick("a"), "x.csv", b"tres").unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    save::save(&pick("control-horario.db"), "x.csv", b"tres").unwrap();
    assert!(dir.path().join("control-horario.db.csv").exists());

    let cancelled = Fixed(None, Mutex::default());
    assert_eq!(
        save::save(&cancelled, "../Ana Muñoz/1.csv", b"").unwrap(),
        None
    );
    assert_eq!(*cancelled.1.lock().unwrap(), "-Ana-Muñoz-1.csv");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn a_failed_save_explains_why() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("no-existe").join("a.csv");
    let error = save::save(&Fixed(Some(path), Mutex::default()), "x.csv", b"").unwrap_err();
    assert_eq!(error.code, ErrorCode::File);
    assert!(error.message.contains("no existe"), "{}", error.message);
}
