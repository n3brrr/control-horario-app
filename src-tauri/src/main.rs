// Evita la consola adicional de Windows en producción.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // La composición 3D de WebKitGTK gasta el doble de memoria y, sin tarjeta gráfica, mucho
    // procesador. Esta app no la necesita.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
        // SAFETY: aún no hay otros hilos que puedan leer el entorno.
        unsafe { std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1") };
    }
    control_horario_lib::run();
}
