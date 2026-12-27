# AGENTS.md — Control Horario

App de escritorio para fichar en un único PC con Linux Mint 22, sin internet. Interfaz en React 19 + Vite + TypeScript + Tailwind v4 + shadcn/ui; reglas y datos en Tauri 2 + Rust + SQLite. Gestor de paquetes: pnpm. Se desarrolla en Windows.

- Las reglas de negocio (R1-R39) y sus motivos están en el [diseño](docs/specs/2026-12-22-escritorio-local-design.md). Si algo se contradice, manda el diseño.
- El estado de las fases está en el [plan actual](docs/plans/2026-12-23-cierre-y-avisos/README.md) y en el [anterior](docs/plans/2026-12-22-escritorio-local/README.md), que tiene las reglas de cierre (G1-G7).
- Los comandos y cómo encajan las piezas están en `CLAUDE.md`.
- La versión web anterior solo existe en la etiqueta de Git `web-final`.

## Reglas críticas

- **Rust decide.** Permisos, reglas y hora se comprueban en `src-tauri/src/`. La pantalla solo enseña u oculta.
- **El actor sale de la sesión**, nunca de un parámetro. Los comandos de empleado no reciben el identificador de una persona.
- **Comando nuevo:** declararlo con su nivel de acceso en `src-tauri/src/commands/mod.rs` y añadirlo a la matriz de `src-tauri/tests/permissions.rs`. Si falta, la prueba falla.
- **Registro inmutable.** `punch_events`, `audit_logs` y `month_reviews` no admiten UPDATE ni DELETE; `clock_entries`, `breaks` y `profiles` no admiten DELETE. Una corrección cambia la jornada, exige motivo y queda auditada; el fichaje original no se toca.
- **Las bajas desactivan**, no borran: los registros se conservan 4 años (RD 8/2019).
- **Todo cambio de datos se audita** en la misma transacción, con `audit::record_change`.
- **Hora:** sale del `Clock`. Los instantes se guardan en UTC y las fechas de jornada se calculan en `Europe/Madrid`. Los formularios envían hora de Madrid y Rust la convierte.
- **PIN:** 4 dígitos para empleados y 6 para administradores, guardado con Argon2id. Cinco fallos bloquean 5 minutos.
- **Copias:** ninguna copia se da por buena sin verificarla, y la app solo borra las que ha creado. Un fallo de copia avisa, pero nunca impide fichar.
- **Archivos:** la ruta sale de un diálogo que abre Rust. La interfaz nunca envía una ruta.
- **Migraciones:** nunca editar una publicada; se añade otra en `src-tauri/src/db/migrations/`.
- **Errores:** la pantalla muestra el motivo real en español (`errorMessage` de `src/lib/api.ts`), nunca un texto genérico.
- **100 % TS/TSX en `src/`**, sin archivos `.js`. No ejecutar `pnpm dlx shadcn`: genera copias `.js` y estropea `tsconfig.json`. Un componente nuevo se copia a mano en `src/components/ui/`.
- **`src/lib/bindings/` se genera** con `cargo test`; no se edita a mano.
- **Pruebas:** primero la que falla. Usan reloj simulado y base de datos temporal, nunca la real.

## Commits y ramas

- **Rama de trabajo desde `dev`** (`feat/`, `fix/`, `docs/`, `chore/`…) y PR a `dev`. Crear la rama, hacer commits, subirla y abrir el PR no necesita permiso.
- **Antes de cada commit** debe pasar `bash .claude/hooks/check.sh`, leyendo su salida. No se commitea código en rojo.
- **Un commit = un cambio lógico**, preparado por archivo, nunca `git add .`.
- **Conventional Commits** en inglés: `<tipo>(<ámbito>): <descripción imperativa>`, asunto de 72 caracteres como máximo y sin punto final. El cuerpo, opcional, explica el porqué.
- **A `main` solo se llega por PR desde `dev`.** Ningún PR se fusiona, ni a `dev` ni a `main`, hasta que el operador lo pide.
- **Al cerrar una fase** se compila el paquete de Linux Mint 22 con `bash packaging/linux/package.sh` (regla G7 del plan).
