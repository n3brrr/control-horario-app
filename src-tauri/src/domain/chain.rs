//! Cadena de huellas de los registros que solo admiten añadir.
//!
//! Cada fila guarda la huella SHA-256 de su contenido y de la fila anterior. Ayuda a
//! detectar cambios; no los impide, ni detecta que falten las últimas filas.

use rusqlite::{Connection, params_from_iter, types::Value};
use serde::Serialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::error::AppError;

pub(crate) struct ChainedTable {
    name: &'static str,
    /// Columnas protegidas, sin `seq`, `prev_hash` ni `hash`. Cambiar el orden invalida la cadena.
    columns: &'static [&'static str],
}

pub(crate) const PUNCH_EVENTS: ChainedTable = ChainedTable {
    name: "punch_events",
    columns: &[
        "client_id",
        "user_id",
        "action",
        "occurred_at",
        "source",
        "entry_id",
        "break_id",
        "clock_suspect",
    ],
};

pub(crate) const AUDIT_LOGS: ChainedTable = ChainedTable {
    name: "audit_logs",
    columns: &[
        "actor_id",
        "action",
        "table_name",
        "record_id",
        "old_data",
        "new_data",
        "created_at",
    ],
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ChainStatus {
    pub rows: u32,
    pub last_hash: String,
    /// Número de la primera fila que no cuadra, si la hay.
    pub first_invalid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct ChainReport {
    pub punch_events: ChainStatus,
    pub audit_logs: ChainStatus,
}

pub fn verify_chain(db: &Connection) -> Result<ChainReport, AppError> {
    Ok(ChainReport {
        punch_events: verify_table(db, &PUNCH_EVENTS)?,
        audit_logs: verify_table(db, &AUDIT_LOGS)?,
    })
}

/// Añade una fila enlazada con la última. Debe llamarse dentro de una transacción.
pub(crate) fn append(
    tx: &Connection,
    table: &ChainedTable,
    values: Vec<Value>,
) -> Result<(), AppError> {
    debug_assert_eq!(values.len(), table.columns.len());
    let (last_seq, prev_hash): (i64, String) = tx.query_row(
        &format!(
            "select coalesce(max(seq), 0), coalesce((select hash from {0} order by seq desc limit 1), '') from {0}",
            table.name
        ),
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let seq = last_seq + 1;
    let hash = hash_row(seq, &prev_hash, &values);

    let mut row = vec![Value::Integer(seq)];
    row.extend(values);
    row.extend([Value::Text(prev_hash), Value::Text(hash)]);
    let marks = vec!["?"; row.len()].join(", ");
    tx.execute(
        &format!(
            "insert into {} (seq, {}, prev_hash, hash) values ({marks})",
            table.name,
            table.columns.join(", ")
        ),
        params_from_iter(row),
    )?;
    Ok(())
}

fn verify_table(db: &Connection, table: &ChainedTable) -> Result<ChainStatus, AppError> {
    let mut statement = db.prepare(&format!(
        "select seq, prev_hash, hash, {} from {} order by seq",
        table.columns.join(", "),
        table.name
    ))?;
    let mut rows = statement.query([])?;
    let mut status = ChainStatus {
        rows: 0,
        last_hash: String::new(),
        first_invalid: None,
    };
    while let Some(row) = rows.next()? {
        let seq: i64 = row.get(0)?;
        let prev_hash: String = row.get(1)?;
        let hash: String = row.get(2)?;
        let values = (0..table.columns.len())
            .map(|i| row.get(i + 3))
            .collect::<Result<Vec<Value>, _>>()?;

        let intact = prev_hash == status.last_hash && hash == hash_row(seq, &prev_hash, &values);
        if !intact && status.first_invalid.is_none() {
            status.first_invalid = Some(u32::try_from(seq).unwrap_or(u32::MAX));
        }
        status.rows += 1;
        status.last_hash = hash;
    }
    Ok(status)
}

fn hash_row(seq: i64, prev_hash: &str, values: &[Value]) -> String {
    let mut content = vec![seq.into(), prev_hash.into()];
    content.extend(values.iter().map(to_json));
    let bytes = serde_json::Value::Array(content).to_string();
    hex(&Sha256::digest(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Integer(number) => (*number).into(),
        Value::Real(number) => (*number).into(),
        Value::Text(text) => text.as_str().into(),
        Value::Blob(bytes) => bytes.as_slice().into(),
    }
}

pub(crate) fn optional(text: Option<&str>) -> Value {
    text.map_or(Value::Null, |text| Value::Text(text.into()))
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod tests;
