pub mod autostart;
pub mod backup;
pub mod clock;
pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod export;
pub mod restore;
mod session;
pub mod state;
#[cfg(test)]
mod testkit;

use std::{thread, time::Duration};

use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_log::{Target, TargetKind};

use autostart::SystemAutostart;
use export::save::SystemDialogs;

/// Vigila que exista la copia del día, también si la app sigue abierta al cambiar de fecha
/// o si vuelve a conectarse la segunda carpeta.
fn keep_backed_up(app: &AppHandle) {
    loop {
        let failed = match app.state::<state::AppState>().back_up(false) {
            Ok(report) => report.failed,
            // La pantalla ya enseña por qué no se abren los datos.
            Err(_) => false,
        };
        // Un fallo de disco no se arregla en segundos: insistir solo lo ocuparía más.
        thread::sleep(Duration::from_secs(if failed { 300 } else { 10 }));
    }
}

/// Trae la ventana al frente cuando alguien vuelve a abrir la app.
fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    for result in [window.unminimize(), window.show(), window.set_focus()] {
        if let Err(error) = result {
            log::error!("{error}");
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        // El primero: la segunda app termina aquí, antes de tocar los datos.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: None }),
                ])
                .build(),
        )
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("control-horario.db");
            let clock = Box::new(clock::SystemClock::default());
            let dialogs = Box::new(SystemDialogs(app.handle().clone()));
            let autostart = Box::new(SystemAutostart(app.handle().clone()));
            app.manage(
                state::AppState::open(&path, clock)
                    .with_dialogs(dialogs)
                    .with_autostart(autostart),
            );
            let handle = app.handle().clone();
            thread::Builder::new()
                .name("copias".into())
                .spawn(move || keep_backed_up(&handle))?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Un atajo del escritorio puede quitar la pantalla completa. Para salir está cerrar,
            // que pide el PIN. En Linux, `is_fullscreen` dice lo pedido y no lo que se ve.
            if let WindowEvent::Resized(size) = event
                && let Ok(Some(monitor)) = window.current_monitor()
                && (size.width < monitor.size().width || size.height < monitor.size().height)
                && let Err(error) = window.set_fullscreen(true)
            {
                log::error!("{error}");
            }
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<state::AppState>().close_needs_pin()
            {
                api.prevent_close();
                // La interfaz pide el PIN y llama a `close_app`.
                if let Err(error) = window.emit("close-requested", ()) {
                    log::error!("{error}");
                }
            }
        })
        .invoke_handler(commands::dispatch())
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la aplicación");
}
