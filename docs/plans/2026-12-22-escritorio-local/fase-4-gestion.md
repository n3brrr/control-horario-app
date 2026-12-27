# Fase 4. Gestión

**Resultado:** todo lo que hoy se gestiona en la web se gestiona en local, con los permisos comprobados en Rust.

Cada tarea incluye el dominio, los comandos, las pruebas y sus pantallas.

La fase 3 sacó estas pantallas de `src/App.tsx`, `AppShell.tsx` y `Admin.tsx`. Cada tarea vuelve a poner las suyas y también lo que se quitó del panel: el botón «Corregir» del historial y `IncidentAlert` (4.1), `OvertimeCard` (4.3) y `NextShiftCard` (4.4).

## Tareas

### 4.1 Correcciones y edición
- **Archivos:** `src-tauri/src/domain/corrections.rs`, `src/lib/corrections.ts`, `src/components/admin/CorrectionsReview.tsx`, `EntriesReview.tsx`, `EditEntryDialog.tsx`.
- **Referencia:** `review_correction` en `database/setup.sql:917`.
- **Pruebas:** `approval_updates_entry_and_audits_old_value`, `approval_creates_missing_entry`, `rejects_without_reason`, `rejects_out_before_in`, `cannot_review_twice`, `reopened_entry_is_working`, `cannot_reopen_with_another_open_entry`, `break_cannot_exceed_shift`, `punch_events_unchanged_after_correction`.

### 4.2 Ausencias y festivos
- **Archivos:** `src-tauri/src/domain/absences.rs`, `src/lib/absences.ts`, `src/pages/Vacaciones.tsx`, `src/pages/Calendario.tsx`, `src/components/absences/`.
- **Referencia:** `check_absence_overlap` (`setup.sql:248`), `request_absence` (`:1031`), `review_absence` (`:1216`), `cancel_absence` (`:1293`).
- **Pruebas:** `employee_types_are_limited`, `employee_request_is_pending`, `admin_request_is_approved`, `skips_weekends_and_holidays`, `sick_leave_includes_weekends`, `accepts_60_day_difference_and_rejects_61`, `am_and_pm_can_share_day`, `full_day_blocks_half_day`, `rejected_does_not_block`, `vacation_must_stay_in_one_year`, `balance_counts_pending_and_half_days`, `approval_rechecks_balance`, `employee_cancels_only_pending`, `failed_range_saves_nothing`.

### 4.3 Horas extra
- **Archivos:** `src-tauri/src/domain/overtime.rs`, `src/lib/overtime.ts`, `src/components/admin/OvertimeReview.tsx`.
- **Pruebas:** `employee_creates_only_pending_extra`, `balance_uses_approved_only`, `compensation_subtracts`, `rejects_zero_minutes`, `cannot_review_twice`, `weekly_excess_uses_monday_to_sunday`.

### 4.4 Turnos
- **Archivos:** `src-tauri/src/domain/shifts.rs`, `src/lib/shifts.ts`, `src/pages/Planificacion.tsx`, `src/pages/MiPlanificacion.tsx`, `src/components/shifts/` (incluye `ShiftAdherence.tsx` y `ShiftDialog.tsx`).
- **Pruebas:** `employee_sees_only_own_published`, `rejects_overlap_across_midnight`, `copy_week_creates_drafts`, `copy_week_twice_does_not_duplicate`, `publish_week_changes_only_drafts`, `adherence_detects_late_early_missing`.

### 4.5 Auditoría
- **Archivos:** `src/components/admin/AuditLog.tsx`, `src-tauri/src/commands/audit.rs`.
- **Hacer:** lista paginada con quién, cuándo, valor anterior y nuevo, y un botón «Verificar registro» que usa `verify_chain`.

### 4.6 Matriz de permisos
- **Archivos:** `src-tauri/tests/permissions.rs`.
- **Hacer:** cruzar cada comando con cuatro actores: sin sesión, empleado sobre lo suyo, empleado sobre lo ajeno y administrador.

## La fase 4 está finalizada solo si

- [x] **4-A [A]** Se cumplen G1 a G7 y pasan todas las pruebas nombradas en esta fase.
- [x] **4-B [A]** La matriz cubre el 100 % de los comandos registrados. Añadir un comando sin declararlo hace fallar la prueba.
- [x] **4-C [A]** Un empleado que envía el identificador de otro no obtiene ni modifica nada, en todos los módulos.
- [x] **4-D [M]** Ciclo completo de vacaciones: solicitar, aprobar, ver el saldo correcto y el día en el calendario mensual y en el anual.
- [x] **4-E [M]** Ciclo completo de corrección: solicitar, aprobar, ver los minutos nuevos y encontrar el valor anterior en auditoría. El evento original sigue intacto.
- [x] **4-F [M]** Un turno en borrador no lo ve el empleado; publicado, sí. El de 22:00-06:00 se compara bien con el fichaje real.
- [x] **4-G [M]** Extra aprobada de 120 min y compensación de 30 min: el saldo mostrado es 90 min.
- [x] **4-H [M]** «Verificar registro» da correcto tras todo lo anterior.
- [x] **4-I [M]** Cada error de regla muestra su motivo concreto en español, nunca un texto genérico.
