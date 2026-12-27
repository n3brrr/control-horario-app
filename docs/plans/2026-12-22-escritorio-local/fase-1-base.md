# Fase 1. Base

**Resultado:** la app de escritorio abre, crea su base de datos y puede actualizarla sin perder nada.

## Tareas

### 1.1 Proyecto Tauri
- **Archivos:** `src-tauri/` (`Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`), `package.json`, `.gitignore`.
- **Hacer:** etiqueta `web-final`; Tauri 2 con identificador `es.controlhorario.app`; scripts `tauri dev` y `tauri build`; ignorar `src-tauri/target/`, `*.db`, `*.db-wal` y `*.db-shm`. Política de contenido (CSP) sin orígenes externos y solo los permisos que se usan.
- **Hecho cuando:** `pnpm tauri dev` abre la interfaz en una ventana.

### 1.2 Verificación automática
- **Archivos:** `.claude/hooks/check-command`, `.claude/settings.json`.
- **Hacer:** añadir los comandos de Cargo de G1, ejecutando en paralelo los independientes; ajustar el tiempo límite según una compilación en frío medida.
- **Hecho cuando:** el hook devuelve 0 con el código correcto y 2 con un error introducido a propósito en Rust y otro en TypeScript.

### 1.3 Esquema y migraciones
- **Archivos:** `src-tauri/src/db/mod.rs`, `src-tauri/src/db/migrations/0001_initial.sql`.
- **Interfaz:** `open(path: &Path) -> Result<Connection, AppError>` aplica los PRAGMA y las migraciones.
- **Hacer:** las tablas, índices, restricciones y triggers del apartado 4 del diseño.
- **Pruebas:** `migrates_empty_database`, `migration_keeps_existing_rows`, `failed_migration_leaves_database_unchanged`, `rejects_newer_schema`, `rejects_update_and_delete_on_punch_events`, `rejects_update_and_delete_on_audit_logs`, `rejects_delete_on_entries_breaks_profiles`, `pragmas_are_applied`.

### 1.4 Errores y arranque
- **Archivos:** `src-tauri/src/error.rs`, `src-tauri/src/state.rs`, `src/pages/StartupError.tsx`.
- **Interfaz:** `AppError { code, message }`, que llega a React con el mensaje en español.
- **Pruebas:** `corrupt_file_is_not_replaced`, `internal_error_hides_details`.
- **Hecho cuando:** con un archivo dañado, la app lo explica y no lo sustituye.

### 1.5 Contrato entre Rust y React
- **Archivos:** `src/lib/api.ts`, `src/lib/bindings/` (generado con `ts-rs`), `src-tauri/src/commands/mod.rs`.
- **Interfaz:** comando `app_status() -> AppStatus { schema_version, needs_setup }`.
- **Hecho cuando:** la pantalla inicial muestra un dato leído de SQLite y regenerar los tipos no produce cambios en git.

## La fase 1 está finalizada solo si

- [x] **1-A [A]** Se cumplen G1 a G6 y pasan todas las pruebas de 1.3 y 1.4.
- [x] **1-B [M]** El ejecutable compilado (no el modo desarrollo) abre con la red desactivada y muestra el dato de SQLite.
- [x] **1-C [M]** Al cerrar y abrir la app tres veces, el archivo es el mismo y conserva sus filas.
- [x] **1-D [A]** Una migración que falla a la mitad deja la base de datos exactamente en la versión anterior.
- [x] **1-E [M]** Con un archivo dañado aparece la pantalla de error y la huella del archivo no cambia.
- [x] **1-F [A]** Un UPDATE o DELETE directo por SQL sobre `punch_events` falla.
- [x] **1-G [A]** El hook detecta los dos errores introducidos a propósito, que después se retiran.
- [x] **1-H [M]** Medidos y anotados: tiempo de arranque, memoria total y tamaño del ejecutable. Son la referencia para la fase 7.
- [x] **1-I [A]** En Ubuntu 24.04, base de Mint 22, pasan clippy y todas las pruebas, y se genera el `.deb`. Instalado en un sistema limpio y con la red cortada, la app abre, crea sus datos, los conserva al reabrir y no toca un archivo dañado ni sustituye uno ausente.
