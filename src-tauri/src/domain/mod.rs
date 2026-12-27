//! Reglas de negocio. No conocen Tauri: reciben la conexión, la hora y quién actúa.

pub mod absences;
pub mod alerts;
pub mod audit;
pub mod auth;
pub mod chain;
pub mod corrections;
pub mod months;
pub mod overtime;
pub mod punch;
pub mod reports;
pub mod shifts;
pub mod users;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum Role {
    Admin,
    Employee,
}

/// Texto con el que un enumerado se guarda en SQLite.
macro_rules! sql_enum {
    ($type:ident { $($variant:ident = $text:literal),* $(,)? }) => {
        impl ::rusqlite::ToSql for $type {
            fn to_sql(&self) -> ::rusqlite::Result<::rusqlite::types::ToSqlOutput<'_>> {
                Ok(self.as_str().into())
            }
        }

        impl ::rusqlite::types::FromSql for $type {
            fn column_result(
                value: ::rusqlite::types::ValueRef<'_>,
            ) -> ::rusqlite::types::FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)*
                    _ => Err(::rusqlite::types::FromSqlError::InvalidType),
                }
            }
        }

        impl $type {
            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)*
                }
            }
        }
    };
}
pub(crate) use sql_enum;

sql_enum!(Role {
    Admin = "admin",
    Employee = "employee",
});

/// Estado de una solicitud que revisa el administrador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum RequestStatus {
    Pendiente,
    Aprobado,
    Rechazado,
}

sql_enum!(RequestStatus {
    Pendiente = "pendiente",
    Aprobado = "aprobado",
    Rechazado = "rechazado",
});

/// Lo que el administrador puede decidir sobre una solicitud pendiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum Decision {
    Aprobado,
    Rechazado,
}

impl Decision {
    pub(crate) fn status(self) -> RequestStatus {
        match self {
            Self::Aprobado => RequestStatus::Aprobado,
            Self::Rechazado => RequestStatus::Rechazado,
        }
    }
}

/// Quién actúa. Sale siempre de la sesión, nunca de un parámetro de la interfaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub user_id: String,
    pub role: Role,
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Texto opcional de un formulario: vacío es lo mismo que nada.
pub(crate) fn clean_note(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty())
}

pub(crate) fn already_reviewed() -> AppError {
    AppError::conflict("La solicitud ya está revisada")
}

/// Transacción que reserva la escritura desde el principio.
pub(crate) fn begin(db: &mut Connection) -> Result<Transaction<'_>, AppError> {
    Ok(db.transaction_with_behavior(TransactionBehavior::Immediate)?)
}
