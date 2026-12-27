//! Guardado de archivos. La ruta sale siempre de un diálogo que abre Rust: la interfaz
//! nunca la envía.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::error::AppError;

/// Diálogos del sistema. `None` es que la persona ha cancelado.
pub trait FilePicker: Send + Sync {
    fn save(&self, suggested_name: &str) -> Option<PathBuf>;
    fn folder(&self, title: &str) -> Option<PathBuf>;
    fn backup(&self) -> Option<PathBuf>;
}

/// Sin ventana no hay a quién preguntar: equivale a cancelar.
pub struct NoDialogs;

impl FilePicker for NoDialogs {
    fn save(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn folder(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn backup(&self) -> Option<PathBuf> {
        None
    }
}

pub struct SystemDialogs<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> SystemDialogs<R> {
    fn dialog(&self, title: &str) -> FileDialogBuilder<R> {
        let mut dialog = self.0.dialog().file().set_title(title);
        let paths = self.0.path();
        if let Ok(folder) = paths.document_dir().or_else(|_| paths.home_dir()) {
            dialog = dialog.set_directory(folder);
        }
        if let Some(window) = self.0.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        dialog
    }
}

fn local(path: Option<FilePath>) -> Option<PathBuf> {
    path.and_then(|path| path.into_path().ok())
}

impl<R: Runtime> FilePicker for SystemDialogs<R> {
    fn save(&self, suggested_name: &str) -> Option<PathBuf> {
        let extension = extension(suggested_name);
        let name = extension.to_uppercase();
        local(
            self.dialog("Guardar archivo")
                .set_file_name(suggested_name)
                .add_filter(name, &[extension])
                .blocking_save_file(),
        )
    }

    fn folder(&self, title: &str) -> Option<PathBuf> {
        local(self.dialog(title).blocking_pick_folder())
    }

    fn backup(&self) -> Option<PathBuf> {
        local(
            self.dialog("Elegir una copia")
                .add_filter("Copias de Control Horario", &["db"])
                .blocking_pick_file(),
        )
    }
}

fn extension(name: &str) -> &str {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
}

/// Pregunta dónde guardar y escribe el archivo. Devuelve la ruta, o `None` si se cancela.
pub fn save(
    picker: &dyn FilePicker,
    suggested_name: &str,
    bytes: &[u8],
) -> Result<Option<String>, AppError> {
    let name = safe_name(suggested_name);
    let Some(mut path) = picker.save(&name) else {
        return Ok(None);
    };
    let wanted = extension(&name);
    let given = path.extension().and_then(|given| given.to_str());
    if !given.is_some_and(|given| given.eq_ignore_ascii_case(wanted)) {
        let mut full = path.into_os_string();
        full.push(format!(".{wanted}"));
        path = full.into();
        // El diálogo solo ha preguntado por el nombre sin extensión.
        if path.exists() {
            return Err(AppError::conflict(
                "Ya existe un archivo con ese nombre. Elige otro.",
            ));
        }
    }
    write_whole(&path, bytes).map_err(|error| AppError::file("guardar el archivo", &error))?;
    Ok(Some(path.display().to_string()))
}

/// Escribe al lado y renombra: un fallo a mitad no estropea el archivo que hubiera.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut draft = path.as_os_str().to_owned();
    draft.push(".parcial");
    let draft = PathBuf::from(draft);
    let written = File::create(&draft)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&draft, path));
    if written.is_err() {
        // Si tampoco se puede borrar, el error que importa es el primero.
        let _ = fs::remove_file(&draft);
    }
    written
}

/// Nombre sin caracteres que algún sistema no admita.
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    clean.trim_start_matches('.').to_owned()
}
