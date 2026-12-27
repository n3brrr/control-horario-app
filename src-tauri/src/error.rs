use rusqlite::ErrorCode as Sqlite;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub enum ErrorCode {
    DatabaseCorrupt,
    DatabaseMissing,
    DatabaseUnavailable,
    SchemaTooNew,
    Unauthenticated,
    Forbidden,
    WrongCredentials,
    Locked,
    NotFound,
    Invalid,
    Conflict,
    /// Un archivo elegido por la persona no se puede leer o escribir.
    File,
    Internal,
}

/// Error que llega a la interfaz. `message` siempre se puede mostrar al usuario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn corrupt() -> Self {
        Self::new(
            ErrorCode::DatabaseCorrupt,
            "El archivo de datos está dañado. No se ha modificado ni sustituido.",
        )
    }

    pub fn missing() -> Self {
        Self::new(
            ErrorCode::DatabaseMissing,
            "Falta el archivo de datos, pero quedan restos de uno anterior. No se ha creado otro ni se ha modificado nada.",
        )
    }

    pub fn corrupt_backup() -> Self {
        Self::invalid(
            "La copia está dañada y no se puede usar. Los datos actuales no han cambiado.",
        )
    }

    pub fn already_open() -> Self {
        Self::new(
            ErrorCode::DatabaseUnavailable,
            "La aplicación ya está abierta en este PC. Usa la otra ventana y cierra esta.",
        )
    }

    pub fn unavailable() -> Self {
        Self::new(
            ErrorCode::DatabaseUnavailable,
            "No se puede abrir el archivo de datos. Comprueba el disco y los permisos.",
        )
    }

    pub fn unauthenticated() -> Self {
        Self::new(
            ErrorCode::Unauthenticated,
            "La sesión ha terminado. Vuelve a identificarte.",
        )
    }

    pub fn forbidden() -> Self {
        Self::new(ErrorCode::Forbidden, "No autorizado")
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    /// Los datos recibidos no son válidos.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Invalid, message)
    }

    /// Los datos son válidos, pero chocan con el estado actual.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    /// `action` completa la frase «No se ha podido …».
    pub fn file(action: &str, error: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        log::error!("{action}: {error}");
        let reason = match error.kind() {
            ErrorKind::NotFound => "la carpeta no existe o se ha desconectado",
            ErrorKind::PermissionDenied => "no hay permiso, o el archivo está abierto",
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "no queda espacio en el disco",
            ErrorKind::ReadOnlyFilesystem => "la carpeta es de solo lectura",
            _ => "ha fallado el disco. El detalle está en el registro de la aplicación",
        };
        Self::new(
            ErrorCode::File,
            format!("No se ha podido {action}: {reason}."),
        )
    }

    /// Guarda el detalle en el registro local y devuelve un mensaje sin datos internos.
    pub fn internal(detail: impl std::fmt::Display) -> Self {
        log::error!("{detail}");
        Self::new(
            ErrorCode::Internal,
            "Error interno. El detalle está en el registro de la aplicación.",
        )
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(Sqlite::NotADatabase | Sqlite::DatabaseCorrupt) => {
                log::error!("{error}");
                Self::corrupt()
            }
            Some(Sqlite::CannotOpen | Sqlite::PermissionDenied | Sqlite::ReadOnly) => {
                log::error!("{error}");
                Self::unavailable()
            }
            _ => Self::internal(error),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        log::error!("{error}");
        Self::unavailable()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_error_hides_details() {
        let error = rusqlite::Connection::open_in_memory()
            .unwrap()
            .execute("select pin_hash from secreto", [])
            .unwrap_err();
        assert!(error.to_string().contains("secreto"));

        let app_error = AppError::from(error);

        assert_eq!(app_error.code, ErrorCode::Internal);
        let json = serde_json::to_string(&app_error).unwrap();
        assert!(!json.contains("secreto") && !json.contains("pin_hash"));
    }
}
