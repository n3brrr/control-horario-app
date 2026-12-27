# Revisión

Las reglas críticas están en `AGENTS.md` y las amenazas en `docs/SECURITY.md`. Aquí solo va lo que cambia cómo se revisa.

## Siempre de riesgo alto

- `src-tauri/src/db/`: esquema, triggers y migraciones. Un fallo pierde registros.
- `src-tauri/src/backup.rs`, `src-tauri/src/restore.rs` y `src-tauri/src/state.rs`: copias y restauración.
- `src-tauri/src/session.rs`, `src-tauri/src/domain/auth.rs` y `src-tauri/src/commands/mod.rs`: quién puede hacer qué.
- `src-tauri/src/domain/`: `punch.rs`, `corrections.rs`, `chain.rs`, `audit.rs` y `months.rs` deciden qué queda en el registro legal.
- `src-tauri/tauri.conf.json` y `src-tauri/capabilities/`: qué puede hacer la interfaz.
- `packaging/linux/`: una actualización no puede tocar los datos.
- `.github/workflows/` y `.claude/hooks/`: deciden qué se comprueba.

## Comprobar siempre

- Un comando nuevo tiene el acceso más estricto que le sirve y está en la matriz de `src-tauri/tests/permissions.rs`. Si es de empleado, no recibe el identificador de una persona.
- Un cambio de datos se audita con `audit::record_change` en la misma transacción.
- La hora sale del `Clock`. Los casos de medianoche y de cambio de hora en Madrid tienen prueba.
- Una migración publicada no cambia. La nueva conserva todas las filas.
- Cambiar `Signed` en `src-tauri/src/domain/months.rs` invalida todas las revisiones de mes guardadas.
- Un fallo de copia o un aviso nunca impide fichar.
- Un dato que se refresca solo usa `AdminWatch`, para no alargar la sesión.
- Los totales se calculan en Rust. Pantalla, Excel, CSV y PDF solo los dibujan.
- Ninguna prueba se ha borrado, saltado o relajado sin un motivo en el PR.

## Cómo informar

- Todos los fallos reales, con archivo y línea, ordenados por impacto.
- Di si lo causa este cambio o ya estaba.
- En los graves, cómo reproducirlos.

## No informar

- Estilo y formato: son cosa de ESLint, `cargo fmt` y `clippy`.
- `src/lib/bindings/`, `pnpm-lock.yaml` y `src-tauri/Cargo.lock`: se generan.
- Los riesgos aceptados de `docs/SECURITY.md`, salvo que el cambio los empeore.
