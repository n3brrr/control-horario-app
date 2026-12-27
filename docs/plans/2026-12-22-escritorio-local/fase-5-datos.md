# Fase 5. Datos: exportar, copiar y restaurar

**Resultado:** los datos se sacan con facilidad y se recuperan aunque se pierda el PC.

## Tareas

### 5.1 Consultas de informes
- **Archivos:** `src-tauri/src/domain/reports.rs`, `src/lib/reports.ts`, `src/lib/work-record.ts`, `src/pages/Informes.tsx`, `src/components/reports/WorkRecordPanel.tsx`.
- **Interfaz:** `load_report(from, to, user_id?)`, `load_work_record(user_id, year)`. Los totales se calculan solo aquí.
- **Hacer:** incluir empleados dados de baja; ofrecer todos los años con datos, no solo los 5 últimos; eliminar `fillGaps`, que no se usa y desplaza las fechas un día.
- **Pruebas:** `totals_match_entries`, `open_entries_do_not_count`, `includes_inactive_users`, `year_uses_madrid_date`, `employee_gets_only_own_report`.

### 5.2 Excel y CSV en Rust
- **Archivos:** `src-tauri/src/export/xlsx.rs`, `src-tauri/src/export/csv.rs`. Se eliminan `src/lib/excel-report.ts`, `src/lib/work-record-excel.ts` y la dependencia `exceljs`.
- **Pruebas:** `every_row_has_employee_and_code`, `csv_has_bom_and_semicolon`, `csv_neutralises_formulas`, `csv_quotes_newlines_and_quotes`, `xlsx_text_is_never_a_formula`, `overnight_shift_shows_exit_date`.

### 5.3 PDF y guardado
- **Archivos:** `src/lib/pdf-report.ts`, `src/lib/work-record-pdf.ts`, `src-tauri/src/export/save.rs`.
- **Interfaz:** `save_export(bytes, suggested_name)`. Rust abre el diálogo y escribe; React nunca envía una ruta.
- **Hacer:** nombre y CIF de la empresa, en lugar del nombre de quien exporta; huella completa; conservar los espacios de firma del trabajador y de la empresa.

### 5.4 Copias automáticas
- **Archivos:** `src-tauri/src/backup.rs`, `src/components/admin/BackupPanel.tsx`, `src/pages/Setup.tsx`.
- **Interfaz:** `run_backup(&Connection, &dyn Clock, &BackupConfig) -> BackupReport`, en un hilo aparte.
- **Pruebas:** `runs_once_per_day`, `runs_when_day_changes`, `invalid_copy_is_never_published`, `missing_second_folder_warns_and_keeps_local`, `keeps_30_daily_and_last_of_month`, `never_deletes_files_it_did_not_create`, `punching_works_during_backup`.

### 5.5 Restauración
- **Archivos:** `src-tauri/src/backup.rs`, `src/components/admin/RestoreDialog.tsx`, `src/pages/StartupError.tsx`.
- **Hacer:** mostrar la fecha de la copia y los fichajes posteriores que se perderían; pedir PIN de administrador. Si la base de datos no abre, el PIN se comprueba contra la copia elegida. Si el archivo de datos ha desaparecido pero hay copias, la app avisa y ofrece restaurar, en lugar de empezar de cero.
- **Pruebas:** `restore_recovers_all_rows`, `rejects_corrupt_backup`, `rejects_newer_schema_backup`, `migrates_older_backup`, `keeps_copy_of_current_state`, `failed_restore_changes_nothing`, `missing_database_with_backups_offers_restore`, `restore_is_audited`.

### 5.6 Copia completa en un clic
- **Archivos:** `src-tauri/src/export/full.rs`.
- **Pruebas:** `manifest_matches_files`, `csv_has_no_pin_or_recovery_data`, `row_counts_match_database`.

## La fase 5 está finalizada solo si

- [x] **5-A [A]** Se cumplen G1 a G7 y pasan todas las pruebas nombradas en esta fase.
- [x] **5-B [A]** Con el mismo filtro, pantalla, Excel, CSV y PDF parten de los mismos totales, y estos coinciden con una suma independiente hecha por SQL.
- [x] **5-C [M]** El Excel y el CSV se abren en una hoja de cálculo con tildes, ñ, fechas y columnas correctas, sin avisos de reparación.
- [x] **5-D [M]** **Simulacro de desastre:** con datos de prueba, borrar la carpeta de datos entera y recuperar todo desde la segunda carpeta. Coinciden las filas de cada tabla y la última huella, y se puede fichar después.
- [x] **5-E [M]** Al quitar la segunda carpeta, el aviso aparece y se puede seguir fichando. Al devolverla, la copia se hace y el aviso desaparece.
- [x] **5-F [A]** Una copia dañada a propósito se rechaza y los datos actuales no cambian.
- [x] **5-G [M]** La copia completa tarda como máximo 10 s con 4 años de datos de 20 empleados.
- [x] **5-H [M]** Un empleado puede exportar su propio registro anual, pero no el de otra persona ni la copia completa.
- [x] **5-I [O]** El operador abre un Excel, un CSV y un PDF y confirma que le sirven.
