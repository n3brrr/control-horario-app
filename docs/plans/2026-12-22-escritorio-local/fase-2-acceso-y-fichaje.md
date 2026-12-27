# Fase 2. Acceso y fichaje

**Resultado:** usuarios, PIN, sesión y reglas de fichaje funcionan en Rust y están probados, aunque las pantallas aún no los usen.

## Tareas

### 2.1 Reloj y cadena de huellas
- **Archivos:** `src-tauri/src/clock.rs`, `src-tauri/src/domain/chain.rs`, `src-tauri/src/domain/audit.rs`.
- **Interfaz:** `trait Clock { fn now(&self) -> DateTime<Utc>; }`, con `SystemClock` y `FakeClock`; `verify_chain(&Connection) -> ChainReport`; `audit::record(&Transaction, actor, action, table, record_id, old, new)`.
- **Pruebas:** `chain_is_valid_after_many_events`, `chain_reports_first_altered_row`, `audit_redacts_pin_hash`.

### 2.2 Usuarios
- **Archivos:** `src-tauri/src/domain/users.rs`, `src-tauri/src/commands/users.rs`.
- **Interfaz:** `create_user`, `update_user`, `set_user_active`, `set_user_pin`, `list_users`. El código asignado es el menor libre entre usuarios activos.
- **Pruebas:** `assigns_lowest_free_code`, `fails_when_no_codes_left`, `cannot_remove_last_admin`, `cannot_deactivate_with_open_entry`, `reactivation_gets_new_code_if_taken`, `deactivation_keeps_records`, `role_change_requires_matching_new_pin`.

### 2.3 PIN, bloqueo y recuperación
- **Archivos:** `src-tauri/src/domain/auth.rs`, `src-tauri/src/commands/auth.rs`.
- **Interfaz:** `setup_first_admin`, `lookup_code`, `login`, `logout`, `change_own_pin`, `recover_admin`. `lookup_code` devuelve solo el nombre y la longitud del PIN.
- **Pruebas:** `pin_length_depends_on_role`, `same_pin_gives_different_hashes`, `locks_after_five_failures`, `lock_survives_reopen`, `unlocks_after_five_minutes`, `success_resets_failures`, `inactive_user_cannot_login`, `setup_only_runs_once`, `recovery_code_works_once`.

### 2.4 Sesión y permisos
- **Archivos:** `src-tauri/src/session.rs`, `src-tauri/src/commands/mod.rs`.
- **Interfaz:** `require_session(&State) -> Actor`, `require_admin(&State) -> Actor`. Tiempos: 60 s para fichar y 5 min para el resto.
- **Pruebas:** `expired_session_is_rejected`, `deactivated_user_loses_session`, `demoted_admin_loses_admin_access` y una prueba que recorre **todos** los comandos registrados y comprueba que cada uno declara `public`, `session`, `personal` o `admin`. La sesión de fichar solo sirve para los dos primeros.

### 2.5 Motor de fichaje
- **Archivos:** `src-tauri/src/domain/punch.rs`, `src-tauri/src/commands/punch.rs`.
- **Interfaz:** `apply_punch(&mut Connection, &dyn Clock, &Actor, action, client_id, source) -> ClockState`; `current_state(user_id) -> ClockState`. Todo ocurre en una transacción `IMMEDIATE`.
- **Referencia:** `apply_punch` en `database/setup.sql:565`. No se portan `sync_punches`, el margen de 7 días ni el estado `offline`.
- **Pruebas:** las del apartado siguiente.

### 2.6 Resistencia a cortes
- **Archivos:** `src-tauri/tests/crash.rs`.
- **Hacer:** un proceso hijo ficha en bucle y anuncia cada confirmación; la prueba lo mata sin avisar y reabre la base de datos.

## Casos de fichaje obligatorios

| Caso | Resultado exigido |
| --- | --- |
| Entrada 09:00, pausa 11:00-11:30, salida 17:00 | 450 min netos, 30 de pausa |
| Salida estando en pausa | La pausa se cierra a la hora de salida |
| Dos entradas seguidas | Segunda rechazada: «Ya tienes una jornada abierta» |
| Entrada tras cerrar la jornada del mismo día | Rechazada: «Ya existe un fichaje para ese día» |
| Pausa, fin de pausa o salida sin jornada | Rechazadas con su motivo y sin crear eventos |
| Mismo `client_id` dos veces | Un solo evento y la misma respuesta |
| `client_id` de otro usuario, o repetido con otra acción | Rechazado |
| Turno 22:00-06:00 | 480 min, en la fecha de entrada |
| 22:00-06:00, noche del 27 al 28 de marzo de 2027 | 420 min |
| 22:00-06:00, noche del 30 al 31 de octubre de 2027 | 540 min |
| Reloj retrasado entre entrada y salida | Se guarda con `clock_suspect`, 0 min como mínimo y aviso |
| Dos peticiones simultáneas de entrada | Una aceptada y otra rechazada |

## La fase 2 está finalizada solo si

- [x] **2-A [A]** Se cumplen G1 a G6 y pasan todas las pruebas nombradas en esta fase.
- [x] **2-B [A]** Cada fila de la tabla de casos tiene su propia prueba.
- [x] **2-C [A]** En 50 muertes forzadas del proceso no falta ningún fichaje confirmado, no hay ninguno a medias y `integrity_check` devuelve `ok`. Esto cubre el cierre de la app; el corte de luz real se prueba en la fase 7.
- [x] **2-D [A]** Una sesión de empleado recibe un rechazo en todos los comandos de administrador.
- [x] **2-E [A]** Ningún comando acepta la hora del fichaje ni la identidad de quien actúa.
- [x] **2-F [A]** Tras una ejecución completa, ni el registro local ni la auditoría contienen un PIN o su huella.
- [x] **2-G [A]** Alterar una sola fila por SQL, quitando antes los triggers, hace que `verify_chain` señale esa fila.
