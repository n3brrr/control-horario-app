//! Auditoría: quién cambió qué, con el valor anterior y el nuevo.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso},
    domain::{Actor, chain},
    error::AppError,
};

const PIN_HASH: &str = "pin_hash";
const PAGE_SIZE: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct AuditEntry {
    pub seq: u32,
    /// Quién lo hizo. Vacío si lo hizo la propia aplicación.
    pub actor_name: Option<String>,
    pub action: String,
    pub table_name: String,
    /// Fila completa en JSON, antes y después del cambio.
    pub old_data: Option<String>,
    pub new_data: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct AuditPage {
    pub entries: Vec<AuditEntry>,
    pub total: u32,
    pub pages: u32,
}

/// Una página de la auditoría, de lo más reciente a lo más antiguo. La primera es la 0.
pub fn page(db: &Connection, page: u32) -> Result<AuditPage, AppError> {
    let total: u32 = db.query_row("select count(*) from audit_logs", [], |row| row.get(0))?;
    let mut statement = db.prepare(
        "select a.seq, p.full_name, a.action, a.table_name, a.old_data, a.new_data, a.created_at
         from audit_logs a left join profiles p on p.id = a.actor_id
         order by a.seq desc limit ?1 offset ?2",
    )?;
    let entries = statement
        .query_map((PAGE_SIZE, i64::from(page) * i64::from(PAGE_SIZE)), |row| {
            Ok(AuditEntry {
                seq: row.get(0)?,
                actor_name: row.get(1)?,
                action: row.get(2)?,
                table_name: row.get(3)?,
                old_data: row.get(4)?,
                new_data: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(AuditPage {
        entries,
        total,
        pages: total.div_ceil(PAGE_SIZE),
    })
}

/// Debe llamarse en la misma transacción que el cambio.
#[allow(clippy::too_many_arguments)]
pub fn record(
    tx: &Connection,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    action: &str,
    table: &str,
    record_id: Option<&str>,
    mut old: Option<Value>,
    mut new: Option<Value>,
) -> Result<(), AppError> {
    redact_pin(old.as_mut(), new.as_mut());
    chain::append(
        tx,
        &chain::AUDIT_LOGS,
        vec![
            chain::optional(actor.map(|actor| actor.user_id.as_str())),
            action.to_owned().into(),
            table.to_owned().into(),
            chain::optional(record_id),
            chain::optional(old.map(|data| data.to_string()).as_deref()),
            chain::optional(new.map(|data| data.to_string()).as_deref()),
            iso(clock.now()).into(),
        ],
    )
}

/// Audita una fila ya cambiada. `old` es su `snapshot` anterior, o `None` si es nueva.
pub fn record_change(
    tx: &Connection,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    table: &str,
    id: &str,
    old: Option<Value>,
) -> Result<(), AppError> {
    let new = snapshot(tx, table, id)?;
    let action = match (&old, &new) {
        (None, _) => "INSERT",
        (Some(_), Some(_)) => "UPDATE",
        (Some(_), None) => "DELETE",
    };
    record(tx, clock, actor, action, table, Some(id), old, new)
}

/// Fila completa como JSON, para guardarla antes y después de un cambio.
pub fn snapshot(db: &Connection, table: &str, id: &str) -> Result<Option<Value>, AppError> {
    let mut statement = db.prepare_cached(&format!("select * from {table} where id = ?1"))?;
    let columns: Vec<String> = statement.column_names().map(Into::into).collect();
    Ok(statement
        .query_row([id], |row| {
            columns
                .iter()
                .enumerate()
                .map(|(i, name)| Ok((name.clone(), chain::to_json(&row.get(i)?))))
                .collect::<Result<Map<_, _>, _>>()
                .map(Value::Object)
        })
        .optional()?)
}

/// La huella del PIN nunca llega a la auditoría: solo se anota que ha cambiado.
fn redact_pin(old: Option<&mut Value>, new: Option<&mut Value>) {
    let old_hash = old
        .and_then(Value::as_object_mut)
        .and_then(|data| data.remove(PIN_HASH));
    let Some(new) = new.and_then(Value::as_object_mut) else {
        return;
    };
    let new_hash = new.remove(PIN_HASH);
    if old_hash.is_some() && old_hash != new_hash {
        new.insert("pin_changed".into(), true.into());
    }
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
