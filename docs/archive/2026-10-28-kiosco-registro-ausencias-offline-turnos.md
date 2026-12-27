# Plan de implementación — Kiosco, registro legal, ausencias, alertas, offline y turnos

> **Archivado el 2026-12-22.** Implementado según el historial de commits; las casillas sin marcar no son trabajo pendiente.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Convertir la app en un sistema de fichaje apto para una pyme española: tablet compartida en modo kiosco, registro de jornada defendible ante Inspección, ausencias con tipos/medios días/rangos, aviso de fichajes incompletos, cola offline y planificación de turnos.

**Architecture:** Se mantiene React 19 + Vite + TypeScript + Tailwind v4 + shadcn/ui + Supabase. La base de datos sigue siendo `database/setup.sql` (script de reset). Se añade una capa de dominio por feature (`clock-service.ts`, `absences.ts`, `corrections.ts`, `shifts.ts`) y se separan las pantallas grandes en componentes. Todo el registro de fichajes pasa por RPCs de Postgres con hora de servidor e idempotencia; `clock_entries` y `breaks` quedan como resumen de un log inmutable (`punch_events`).

**Tech Stack:** React 19, Vite 8, TypeScript, Tailwind v4, shadcn/ui, Supabase (Postgres + GoTrue + RLS), `pdf-lib`, `exceljs`, `date-fns`, `sonner`. Sin dependencias nuevas: la cola offline usa `localStorage`.

**Spec:** Este documento. No hay spec previo; las decisiones de producto están abajo.

---

## Decisiones de producto

1. **Kiosco = tablet compartida con código + PIN por fichaje.** No se crea cuenta de dispositivo ni se salta GoTrue: cada empleado inicia sesión, ficha y la app cierra sesión inmediatamente. No se muestra la lista de empleados. Para salir del modo kiosco hace falta código + PIN de admin. Motivo: reutiliza la autenticación existente y no añade una superficie nueva.
2. **Registro legal con hora de servidor.** Se elimina el redondeo a 30 min y el clamp 9:00–21:00 de `roundClockTime`: se guarda la hora exacta de `now()` en Postgres. El trabajador no puede escribir directamente en `clock_entries`/`breaks`; solo lee. Las escrituras van por RPC. Los fichajes son inmutables: los cambios del admin quedan en `audit_logs` y en `punch_events` se conserva el original.
3. **Ausencias sobre la tabla `holidays` existente.** Se amplía `type`, se añade `half_day`, `group_id`, `note` y `created_by`. Una fila = un día. Los rangos se expanden a filas diarias en un RPC y se agrupan con `group_id`. Así el calendario mensual y el anual siguen funcionando sin reescribir la vista.
4. **Alerta de fichajes incompletos al volver a entrar.** Se muestra al montar `/dashboard` si hay jornadas anteriores sin cerrar. Se puede posponer por sesión, pero reaparece en el siguiente login hasta resolverla.
5. **Offline con cola local y replay idempotente.** `localStorage` por usuario, proyección optimista en UI y RPC `sync_punches` con `client_id` único. El kiosco offline queda fuera de alcance: validar el PIN exige conexión. La carga de la app sin red depende de las instrucciones PWA que aporte el usuario.
6. **Turnos con tabla propia `shifts`.** Planificación semanal, estados `draft`/`published`, turnos nocturnos (`end_time < start_time`), comparación planificado vs real. Sin nómina ni costes.

## Restricciones globales

- **Sin tests automáticos.** La verificación de cada tarea es `pnpm run build && pnpm run lint` + el QA manual indicado. No se añade Vitest en este plan.
- **100% TS/TSX.** Nunca crear `.js` en `src/`.
- **Base de datos:** cualquier cambio va a `database/setup.sql`. Es un script de reset: al re-ejecutarlo se borran fichajes, ausencias y usuarios. Avisar al usuario antes de pedir el re-run.
- **RLS en toda tabla nueva.** Empleado: solo lo suyo. Admin: todo. Ninguna tabla nueva queda sin política.
- **Idioma y zona horaria:** UI en español (`es-ES`), fechas `YYYY-MM-DD`, semana lunes–domingo, zona `Europe/Madrid`.
- **Commits:** Conventional Commits, rama `dev`, un commit por tarea, build+lint verdes antes de commitear.
- **Errores:** los toasts muestran `e instanceof Error ? e.message : String(e)`; nunca mensajes genéricos.
- **PIN:** `PIN_PADDING = 'Aa!9xZ'` se mueve a `src/lib/pin.ts` y debe seguir coincidiendo con `crypt(pin || 'Aa!9xZ')` de `setup.sql`.

## Review Focus

Estos son los cinco fallos que más probablemente aparecerán aunque el build pase. Cada uno tiene su QA en la tarea que lo posee.

1. **Sesión de kiosco que sobrevive.** Si el empleado cierra la pestaña entre el fichaje y el auto-logout, la sesión queda en `localStorage`. Al montar `/kiosk` debe cerrarse cualquier sesión preexistente antes de mostrar el idle. QA en Tarea 1.4.
2. **Replay offline duplicado o desordenado.** Un `out` que llega antes que su `in`, o un reintento que reenvía lo ya aplicado. `punch_events.client_id` unique + orden por `occurred_at` + RPC transaccional. QA en Tarea 5.4.
3. **Corrección que pisa el original sin rastro.** Aprobar una corrección debe actualizar el resumen, guardar `edited_at/by/reason` y dejar el valor viejo en `audit_logs`; el libro de jornada debe marcar la fila como corregida. QA en Tareas 2.3 y 2.6.
4. **Saldo de vacaciones mal contado.** Medio día debe contar 0,5; los rangos no deben contar fines de semana ni festivos; dos ausencias solapadas deben rechazarse. QA en Tarea 4.5.
5. **Turno nocturno mal comparado.** Un turno 22:00–06:00 pertenece al día de inicio y su salida cae al día siguiente; la adherencia no debe marcarlo como ausencia. QA en Tarea 6.5.

## Orden de ejecución y dependencias

| Fase | Punto | Depende de | Por qué |
| --- | --- | --- | --- |
| 0 | Base técnica | — | RPC de fichaje, `punch_events`, permisos y tipos |
| 1 | Punto 1: kiosco | Fase 0 | Usa `punch_clock` y el cierre de sesión |
| 2 | Punto 2: registro legal | Fase 0 | Correcciones, horas extra, libro de jornada |
| 3 | Punto 4: alerta | Fase 2 (correcciones) | El aviso enlaza con «Solicitar corrección» |
| 4 | Punto 3: ausencias | — | Solo toca `holidays` y sus pantallas |
| 5 | Punto 5: offline | Fase 0 | Reutiliza `clock-service` y `punch_events` |
| 6 | Punto 7: turnos | — | Tabla y pantallas independientes |

Cada fase se puede ejecutar y mergear por separado. Recomendado: 0 → 1 → 2 → 3 → 4 → 5 → 6.

---

# Fase 0 — Base técnica compartida

## Tarea 0.1 — Esquema, log inmutable y RPC `punch_clock`

**Files:**
- Modify: `database/setup.sql` (sección 2, RLS y funciones)
- Modify: `src/lib/database.types.ts`

**Interfaces:**
- Consumes: nada.
- Produces: tablas `punch_events`, `correction_requests` (solo esquema y RLS; la función de revisión llega en 2.2), columnas nuevas de `profiles`/`clock_entries`, y `public.punch_clock(p_action text, p_device jsonb default null) returns public.clock_entries`.

- [ ] **Paso 1: añadir configuración de jornada a `profiles`.** `weekly_hours numeric(5,2) not null default 40 check (weekly_hours > 0 and weekly_hours <= 60)`, `daily_hours numeric(4,2) not null default 8 check (daily_hours > 0 and daily_hours <= 24)`, `overtime_enabled boolean not null default true`. Mantener `flexible_hours` (dejará de usarse en 0.2) para no romper el build entre commits.
- [ ] **Paso 2: añadir metadatos de edición a `clock_entries`.** `source text not null default 'online' check (source in ('online','offline','kiosk','admin'))`, `edited_at timestamptz`, `edited_by uuid references public.profiles(id)`, `edit_reason text`. No añadir `client_id` aquí: la idempotencia vive en `punch_events`.
- [ ] **Paso 3: crear `punch_events`.** Columnas: `id uuid pk`, `client_id uuid not null unique`, `user_id uuid not null references profiles(id) on delete cascade`, `action text check in ('in','break_start','break_end','out')`, `occurred_at timestamptz not null`, `recorded_at timestamptz default now()`, `source text check in ('online','offline','kiosk','admin')`, `entry_id uuid references clock_entries(id) on delete set null`, `break_id uuid references breaks(id) on delete set null`, `device_info jsonb`. Índice `(user_id, occurred_at desc)`. Trigger de auditoría no: la tabla ya es el log. Revocar `update, delete` a `authenticated`.
- [ ] **Paso 4: endurecer RLS de fichajes.** Sustituir `clock_entries_all_own` y `breaks_all_own` por políticas **solo select** (`using (user_id = auth.uid())` y el `exists` equivalente para breaks). Mantener las políticas admin `for all`. Revocar `insert, update, delete` de `clock_entries` y `breaks` a `authenticated`, y `all` de `punch_events` salvo `select`. Las escrituras pasan por RPC `security definer`.
- [ ] **Paso 5: crear `public.apply_punch(p_user_id uuid, p_action text, p_occurred_at timestamptz, p_client_id uuid, p_source text, p_device jsonb) returns public.clock_entries`.** `security definer`, `set search_path = public`, sin grant a `authenticated`. Reglas:
  - `p_user_id` debe ser `auth.uid()`; si no, `raise exception 'No autorizado'`.
  - Si ya existe `punch_events.client_id = p_client_id`, devolver la entry asociada sin aplicar nada (idempotencia).
  - `in`: rechazar si el usuario ya tiene una entry con `status in ('working','paused')`; crear entry con `work_date = (p_occurred_at at time zone 'Europe/Madrid')::date`, `clock_in = p_occurred_at`, `status='working'`, `source=p_source`.
  - `break_start`: buscar la entry abierta del usuario (`status in ('working','paused')`, la más reciente, `for update`); exigir `working`; crear break con `started_at=p_occurred_at`; pasar entry a `paused`.
  - `break_end`: exigir entry `paused` y break abierto; cerrar break con `ended_at=p_occurred_at` y `duration_minutes = greatest(round(extract(epoch from (p_occurred_at - started_at))/60)::int, 0)`; sumar a `total_break_minutes`; pasar a `working`.
  - `out`: buscar entry abierta; si hay break abierto, cerrarlo y sumar; calcular `total_minutes = greatest(gross - break_minutes, 0)`; guardar `clock_out=p_occurred_at`, `status='off'`.
  - Insertar siempre la fila de `punch_events` con `entry_id`, `break_id` (si aplica) y `device_info`.
  - Validar `p_occurred_at` entre `now() - interval '7 days'` y `now() + interval '5 minutes'`; si no, `raise exception 'Fecha de fichaje fuera de rango'`.
- [ ] **Paso 6: crear `public.punch_clock(p_action text, p_device jsonb default null) returns public.clock_entries`.** `security definer`; deriva `p_source` de `coalesce(p_device->>'source','online')` validando que sea `online`/`kiosk`/`admin`; llama a `apply_punch(auth.uid(), p_action, now(), gen_random_uuid(), p_source, p_device)`. `grant execute` a `authenticated`.
- [ ] **Paso 7: actualizar `src/lib/database.types.ts`.** Añadir `EntrySource`, las columnas nuevas y las tablas `punch_events` y `correction_requests` (Row/Insert/Update). Añadir a `Functions`: `punch_clock`.
- [ ] **Paso 8: verificar.** Ejecutar `pnpm run build` y `pnpm run lint`. Ambos deben pasar (los tipos nuevos no rompen nada todavía). Revisar que `setup.sql` no tenga errores de sintaxis con un dry-run visual.
- [ ] **Paso 9: commit.** `git add database/setup.sql src/lib/database.types.ts && git commit -m "feat(db): add immutable punch log and server-side punch rpc"`.

## Tarea 0.2 — `clock-service` y refactor de `use-clock`

**Files:**
- Create: `src/lib/clock-service.ts`
- Modify: `src/hooks/use-clock.ts`
- Modify: `src/pages/Dashboard.tsx` (solo si cambian nombres de acciones)

**Interfaces:**
- Consumes: `punch_clock` de 0.1.
- Produces: `PunchAction = 'in' | 'break_start' | 'break_end' | 'out'`; `punch(action: PunchAction, device?: Json | null): Promise<ClockEntry>`; `getDeviceInfo(): Json`.
- `useClock()` conserva `clockIn`, `startBreak`, `endBreak`, `clockOut`, `elapsedMinutes`, `status`, `activeBreak`, `entry`, `breaks`, `busy`.

- [ ] **Paso 1: crear `src/lib/clock-service.ts`.** Mover `getDeviceInfo()` desde `use-clock.ts`. Implementar `punch(action, device)` con `supabase.rpc('punch_clock', { p_action: action, p_device: device ?? null })`; si `error`, lanzar `new Error(error.message)`; devolver `data`.
- [ ] **Paso 2: refactorizar `use-clock.ts`.** Eliminar `flexibleHours`, `roundClockTime` y los cálculos de escritura. `clockIn` → `run(() => punch('in', getDeviceInfo()))`; `startBreak` → `punch('break_start')`; `endBreak` → `punch('break_end')`; `clockOut` → `punch('out')`. Mantener `elapsedMinutes` y el refresco posterior.
- [ ] **Paso 3: comprobar que no quedan usos de `roundClockTime`/`flexible_hours` en escritura.** `grep` sobre `src`; `format.ts` puede conservar `roundClockTime` si no se usa, pero mejor eliminarlo en esta tarea si no tiene consumidores.
- [ ] **Paso 4: QA manual.** Con el SQL aplicado: fichar entrada, pausa, reanudar y salida. Verificar en Supabase que `clock_in`/`clock_out` son la hora exacta (sin clamp 9–21), que hay 4 filas en `punch_events` y que `source='online'`.
- [ ] **Paso 5: verificar.** `pnpm run build && pnpm run lint`.
- [ ] **Paso 6: commit.** `git add src/lib/clock-service.ts src/hooks/use-clock.ts src/pages/Dashboard.tsx src/lib/format.ts && git commit -m "refactor(clock): route punches through server-side rpc"`.

---

# Fase 1 — Punto 1: modo kiosco

## Tarea 1.1 — Ajuste de kiosco y panel de admin

**Files:**
- Create: `src/lib/kiosk.ts`
- Create: `src/components/admin/KioskSettings.tsx`
- Modify: `src/pages/Admin.tsx`

**Interfaces:**
- Produces: `KIOSK_STORAGE_KEY`, `isKioskEnabled(): boolean`, `setKioskEnabled(enabled: boolean): void`.

- [ ] **Paso 1: crear `src/lib/kiosk.ts`.** Clave `control-horario:kiosk`; leer/escribir `'1'`/`'0'` en `localStorage` con `try/catch` (modo privado).
- [ ] **Paso 2: crear `KioskSettings.tsx`.** Card con `Checkbox` «Activar modo kiosco en este dispositivo», texto de ayuda («la tablet quedará bloqueada en la pantalla de fichaje; para salir necesitas un admin»), botón `Link` a `/kiosk` y aviso de que es una preferencia local del navegador.
- [ ] **Paso 3: añadir pestaña «Kiosco» en `Admin.tsx`.** Icono `Monitor`, `TabsTrigger value="kiosk"`, `TabsContent` con `KioskSettings`.
- [ ] **Paso 4: QA.** Activar, recargar, comprobar que persiste; desactivar. `pnpm run build && pnpm run lint`.
- [ ] **Paso 5: commit.** `git add src/lib/kiosk.ts src/components/admin/KioskSettings.tsx src/pages/Admin.tsx && git commit -m "feat(kiosk): add per-device kiosk setting"`.

## Tarea 1.2 — Pantalla kiosco: idle, código y PIN

**Files:**
- Create: `src/pages/Kiosk.tsx`
- Create: `src/lib/pin.ts`
- Modify: `src/pages/Login.tsx` (importar el PIN compartido)
- Modify: `src/App.tsx` (ruta pública `/kiosk`)

**Interfaces:**
- Consumes: `get_login_user`, `useAuthStore.signIn`, `Keypad`, `isKioskEnabled`.
- Produces: `PIN_PADDING`, `pinLengthForRole(role: UserRole): 4 | 6`.

- [ ] **Paso 1: crear `src/lib/pin.ts`.** Mover `PIN_PADDING = 'Aa!9xZ'` y `pinLengthForRole`; actualizar `Login.tsx` para importarlos. Actualizar la nota de `AGENTS.md` sobre la ubicación del PIN (se hará en la tarea final de docs).
- [ ] **Paso 2: crear `Kiosk.tsx` con fase `idle`.** Reloj grande en vivo (1 s), fecha, nombre de la app y botón «Toca para fichar». Sin menú ni enlaces. Si `isKioskEnabled()` es falso, mostrar un aviso con enlace a `/login`.
- [ ] **Paso 3: fases `code` y `pin`.** Reutilizar `Keypad`; `lookup(code)` con `get_login_user`; `signIn(email, pin + PIN_PADDING)`; errores verbatim; botón «Cambiar de usuario». Al montar, si hay una sesión de Supabase, cerrarla (`signOut`) antes de mostrar el idle.
- [ ] **Paso 4: cargar estado del empleado tras el login.** Consultar `clock_entries` del usuario con `status in ('working','paused')` (la más reciente) o la de hoy; guardar `entry`. Si no hay, estado `off`.
- [ ] **Paso 5: añadir ruta pública.** `{ path: '/kiosk', element: <Kiosk /> }` fuera de `ProtectedRoute`, antes del catch-all.
- [ ] **Paso 6: QA.** Con el modo activo, código 02 + PIN 1234 llega a la pantalla de acción; PIN erróneo muestra el error de GoTrue; recargar en medio del flujo vuelve al idle sin sesión.
- [ ] **Paso 7: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/pages/Kiosk.tsx src/lib/pin.ts src/pages/Login.tsx src/App.tsx && git commit -m "feat(kiosk): add shared-tablet code and pin flow"`.

## Tarea 1.3 — Acciones, éxito y auto-logout

**Files:**
- Create: `src/components/kiosk/KioskAction.tsx`
- Create: `src/components/kiosk/KioskSuccess.tsx`
- Modify: `src/pages/Kiosk.tsx`

**Interfaces:**
- Consumes: `punch`, `PunchAction`, `entry` de 1.2.
- Produces: `KioskAction({ entry, onPunch, busy })`, `KioskSuccess({ name, action, entry, onDone, secondsLeft })`.

- [ ] **Paso 1: mapear estado a acciones.** `off` → «Fichar entrada»; `working` → «Iniciar pausa» + «Fichar salida»; `paused` → «Reanudar» + «Fichar salida». Mostrar hora de entrada y total trabajado.
- [ ] **Paso 2: ejecutar `punch`.** Pasar `{ source: 'kiosk', userAgent, platform, language, screen }` como `p_device`. Deshabilitar botones mientras `busy`. Error → toast con el mensaje real, sin cerrar sesión.
- [ ] **Paso 3: pantalla de éxito.** Nombre, acción, hora y total del día; cuenta atrás de 8 s; botón «Fichar otro». Al terminar: `signOut()` y volver a `idle`.
- [ ] **Paso 4: inactividad.** Si están en `code`, `pin` o `action` 60 s sin interacción, resetear a `idle` y cerrar sesión.
- [ ] **Paso 5: QA.** Probar las cuatro acciones; comprobar `punch_events.source='kiosk'`; comprobar que tras 8 s no hay sesión (`supabase.auth.getSession()` null); doble clic no duplica.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/kiosk src/pages/Kiosk.tsx && git commit -m "feat(kiosk): add punch actions and auto sign-out"`.

## Tarea 1.4 — Bloqueo del dispositivo y salida de admin

**Files:**
- Create: `src/components/kiosk/ExitKioskDialog.tsx`
- Modify: `src/App.tsx`
- Modify: `src/pages/Kiosk.tsx`

**Interfaces:**
- Consumes: `isKioskEnabled`, `setKioskEnabled`, `get_login_user`, `signIn`.
- Produces: `KioskGate` (redirección) y `ExitKioskDialog`.

- [ ] **Paso 1: crear `KioskGate`.** En `App.tsx`, envolver el router: si `isKioskEnabled()` y la ruta no es `/kiosk`, redirigir a `/kiosk`. Esto incluye `/login`, `/dashboard` y `/admin`.
- [ ] **Paso 2: salida de admin.** En el idle, botón discreto «Salir del modo kiosco» (engranaje o long-press del logo). Abrir diálogo código + PIN; validar con `get_login_user` y `signIn`; comprobar `role === 'admin'`; si no, error y cerrar sesión. Si es admin: `setKioskEnabled(false)` y navegar a `/admin`.
- [ ] **Paso 3: QA de fuga.** Activar kiosco, intentar `/admin` y `/dashboard` → redirige a `/kiosk`. Empleado no puede salir. Admin sí. Recargar con sesión de empleado abierta → idle sin sesión.
- [ ] **Paso 4: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/kiosk/ExitKioskDialog.tsx src/App.tsx src/pages/Kiosk.tsx && git commit -m "feat(kiosk): lock device routes and add admin exit"`.

---

# Fase 2 — Punto 2: registro de jornada legal

## Tarea 2.1 — Jornada configurable y objetivos reales

**Files:**
- Create: `src/components/admin/WorkConfigDialog.tsx`
- Modify: `src/components/admin/UsersManager.tsx`
- Modify: `src/components/clock/HoursProgress.tsx`
- Modify: `src/pages/Dashboard.tsx`

**Interfaces:**
- Consumes: `profiles.weekly_hours`, `daily_hours`, `vacation_days_year`, `overtime_enabled`.
- Produces: `WorkConfigDialog({ user, onClose, onSaved })`; `HoursProgress({ workedTodayMinutes, dailyHours, weeklyHours })`.

- [ ] **Paso 1: crear `WorkConfigDialog`.** Inputs numéricos `daily_hours` (0.5–24), `weekly_hours` (1–60), `vacation_days_year` (0–60, paso 0.5) y checkbox `overtime_enabled`. Guardar con `supabase.from('profiles').update(...)`; errores verbatim; refrescar la lista.
- [ ] **Paso 2: añadir acción «Jornada» en `UsersManager`.** Botón `Settings2` junto al de PIN; abrir el diálogo con el usuario seleccionado.
- [ ] **Paso 3: parametrizar `HoursProgress`.** Eliminar `DAILY_TARGET_MINUTES = 480` y `WEEK_TARGET_MINUTES = 2400`; recibir `dailyHours` y `weeklyHours`; calcular minutos. Mantener la barra y el fetch de la semana.
- [ ] **Paso 4: pasar los valores desde `Dashboard`.** `profile?.daily_hours ?? 8`, `profile?.weekly_hours ?? 40`.
- [ ] **Paso 5: QA.** Admin pone 6 h/día y 30 h/semana a un empleado; su dashboard muestra 6 h/30 h; el admin sigue con 8/40. `build && lint`.
- [ ] **Paso 6: commit.** `git add src/components/admin/WorkConfigDialog.tsx src/components/admin/UsersManager.tsx src/components/clock/HoursProgress.tsx src/pages/Dashboard.tsx && git commit -m "feat(profiles): make working-time targets configurable"`.

## Tarea 2.2 — Correcciones: tabla, RLS y RPC de revisión

**Files:**
- Modify: `database/setup.sql`
- Modify: `src/lib/database.types.ts`
- Create: `src/lib/corrections.ts`

**Interfaces:**
- Produces: tabla `correction_requests`; `RequestStatus`; RPC `review_correction(p_id uuid, p_status text, p_note text default null)`; `requestCorrection`, `loadMyCorrections`, `loadPendingCorrections`, `reviewCorrection`.

- [ ] **Paso 1: crear `correction_requests`.** `id`, `user_id`, `entry_id` (nullable, `on delete set null`), `work_date date`, `requested_clock_in timestamptz`, `requested_clock_out timestamptz`, `requested_break_minutes integer`, `reason text not null`, `status text default 'pendiente' check`, `reviewed_by`, `reviewed_at`, `review_note`, `created_at`. Índices `(user_id, created_at desc)` y `(status)`.
- [ ] **Paso 2: RLS.** Empleado: `select` propias, `insert` propias con `status='pendiente'`, `update/delete` solo si `status='pendiente'` (retirar). Admin: `for all`. Trigger de auditoría.
- [ ] **Paso 3: crear `review_correction`.** `security definer`, admin-only. Si `p_status='aprobado'`: validar `requested_clock_out > requested_clock_in` y `break >= 0`; buscar entry por `entry_id` o `(user_id, work_date)`; si existe, actualizar `clock_in`, `clock_out`, `total_break_minutes`, `total_minutes`, `edited_at=now()`, `edited_by=auth.uid()`, `edit_reason=coalesce(p_note, reason)`; si no existe, insertar con `source='admin'`. Si `rechazado`, solo cambiar estado. Guardar `reviewed_*` y `review_note`.
- [ ] **Paso 4: crear `src/lib/corrections.ts`.** Tipos y funciones:
  - `CorrectionInput { entryId: string | null; workDate: string; clockIn: string | null; clockOut: string | null; breakMinutes: number; reason: string }`
  - `requestCorrection(input): Promise<void>`
  - `loadMyCorrections(): Promise<CorrectionRequest[]>`
  - `loadPendingCorrections(): Promise<(CorrectionRequest & { employee: string })[]>`
  - `reviewCorrection(id, status, note?): Promise<void>`
- [ ] **Paso 5: verificar tipos.** `pnpm run build && pnpm run lint`; el build puede pasar aunque aún no haya UI.
- [ ] **Paso 6: commit.** `git add database/setup.sql src/lib/database.types.ts src/lib/corrections.ts && git commit -m "feat(db): add employee correction requests"`.

## Tarea 2.3 — UI de correcciones (empleado y admin)

**Files:**
- Create: `src/components/clock/CorrectionRequestDialog.tsx`
- Create: `src/components/admin/CorrectionsReview.tsx`
- Modify: `src/components/clock/MonthlyHistory.tsx`
- Modify: `src/pages/Admin.tsx`

**Interfaces:**
- Consumes: `requestCorrection`, `loadPendingCorrections`, `reviewCorrection`.
- Produces: `CorrectionRequestDialog({ open, entry, onClose, onSaved })`, `CorrectionsReview()`.

- [ ] **Paso 1: crear el diálogo de solicitud.** Campos: fecha (solo lectura si viene de una entry), entrada, salida, minutos de pausa y motivo obligatorio. Precargar la entry; validar en cliente; enviar con `requestCorrection`; toast con el error real.
- [ ] **Paso 2: añadir acción en `MonthlyHistory`.** Botón «Corregir» por fila (icono `Pencil`), visible si la entry es propia; abre el diálogo. Tras guardar, recargar.
- [ ] **Paso 3: crear `CorrectionsReview`.** Tabla de pendientes con empleado, fecha, valores actuales vs solicitados, motivo; botones Aprobar/Rechazar; nota opcional; badge de conteo en la pestaña.
- [ ] **Paso 4: añadir pestaña «Correcciones» en `Admin`.** Icono `Wrench` o `FilePen`; `TabsContent`.
- [ ] **Paso 5: QA.** Empleado solicita corrección de una salida olvidada; admin la ve; aprueba; la entry se actualiza; `audit_logs` tiene `old_data`/`new_data`; la solicitud queda `aprobado`.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/clock/CorrectionRequestDialog.tsx src/components/admin/CorrectionsReview.tsx src/components/clock/MonthlyHistory.tsx src/pages/Admin.tsx && git commit -m "feat(corrections): add request and review interfaces"`.

## Tarea 2.4 — Horas extra y bolsa de horas

**Files:**
- Modify: `database/setup.sql`
- Modify: `src/lib/database.types.ts`
- Create: `src/lib/overtime.ts`
- Create: `src/components/clock/OvertimeCard.tsx`
- Create: `src/components/admin/OvertimeReview.tsx`
- Modify: `src/pages/Dashboard.tsx`
- Modify: `src/pages/Admin.tsx`

**Interfaces:**
- Produces: tabla `overtime_records`; `OvertimeKind = 'extra' | 'compensacion'`; `loadOvertimeBalance(userId)`, `requestOvertime({ workDate, minutes, note })`, `reviewOvertime(id, status)`, `findWeeklyExcess(entries, weeklyHours)`.

- [ ] **Paso 1: crear `overtime_records`.** `id`, `user_id`, `work_date`, `minutes > 0`, `kind`, `status`, `note`, `created_by`, `reviewed_by`, `reviewed_at`, `created_at`. RLS: empleado lee las suyas y crea `extra` en `pendiente`; admin todo.
- [ ] **Paso 2: crear `src/lib/overtime.ts`.** Balance = suma aprobada de `extra` − suma aprobada de `compensacion`. `findWeeklyExcess` agrupa por semana lunes–domingo y devuelve `{ weekStart, minutes }` cuando supera `weeklyHours * 60`.
- [ ] **Paso 3: crear `OvertimeCard`.** Saldo en horas/minutos, botón «Solicitar horas extra» (fecha, minutos, motivo) y lista de las últimas 5. Mostrar solo si `profile.overtime_enabled`.
- [ ] **Paso 4: crear `OvertimeReview`.** Pendientes con empleado, fecha, minutos, tipo y motivo; aprobar/rechazar. Añadir pestaña «Horas extra» en Admin.
- [ ] **Paso 5: detección automática.** En `OvertimeReview`, bloque «Excesos de la semana» con `findWeeklyExcess` sobre las entries de las últimas 8 semanas; botón «Registrar como extra» que abre el formulario precargado.
- [ ] **Paso 6: QA.** Solicitar 60 min, aprobar, ver saldo 1 h; registrar compensación de 30 min, saldo 30 min; desactivar `overtime_enabled` y comprobar que la card desaparece.
- [ ] **Paso 7: verificar y commit.** `pnpm run build && pnpm run lint`; `git add ... && git commit -m "feat(overtime): add extra hours and compensatory balance"`.

## Tarea 2.5 — Libro de jornada exportable

**Files:**
- Create: `src/lib/work-record.ts`
- Create: `src/lib/work-record-pdf.ts`
- Create: `src/lib/work-record-excel.ts`
- Create: `src/components/reports/WorkRecordPanel.tsx`
- Create: `src/pages/MiRegistro.tsx`
- Modify: `src/App.tsx`
- Modify: `src/components/layout/AppShell.tsx`
- Modify: `src/pages/Admin.tsx` (pestaña o enlace)

**Interfaces:**
- Produces:
  - `WorkRecordFilters { userId: string; year: number }`
  - `WorkRecord { employee; year; days: WorkRecordDay[]; events: PunchEvent[]; corrections: CorrectionRequest[]; totals }`
  - `loadWorkRecord(filters): Promise<WorkRecord>`
  - `generateWorkRecordPdf(record, companyName): Promise<void>`
  - `generateWorkRecordExcel(record): Promise<void>`

- [ ] **Paso 1: crear `work-record.ts`.** Cargar entries del año, breaks por entry, `punch_events` del año y `correction_requests` aprobadas. Calcular totales (días, minutos, pausas, extra). Orden ascendente por fecha. Marcar `edited` si `edited_at` no es null.
- [ ] **Paso 2: crear el PDF.** A4 vertical con `pdf-lib`; cabecera «Registro de jornada», empleado, año, tabla diaria (fecha, entrada, salida, pausas, total, marca `*` si corregida), anexo de pausas, anexo de correcciones y eventos, totales, líneas de firma. Hash SHA-256 del JSON canónico con `crypto.subtle` en el pie (16 hex).
- [ ] **Paso 3: crear el Excel.** Hojas «Jornada», «Pausas», «Eventos» y «Correcciones»; cabeceras con el estilo de `excel-report.ts`; autofiltro y panel congelado.
- [ ] **Paso 4: crear `WorkRecordPanel`.** Selector de año; selector de empleado solo si `isAdmin`; resumen; tabla; botones «Descargar PDF» y «Descargar Excel»; estado de carga.
- [ ] **Paso 5: crear `/mi-registro`.** Ruta autenticada; empleado ve lo suyo; admin puede elegir empleado. Añadir entrada «Mi registro» al menú (icono `BookOpenCheck`). En Admin, enlace «Libro de jornada» que abre `/mi-registro`.
- [ ] **Paso 6: QA.** Generar un año con pausas y una corrección; el PDF muestra el asterisco y el anexo; el Excel abre con las 4 hojas; el hash es estable entre descargas.
- [ ] **Paso 7: verificar y commit.** `pnpm run build && pnpm run lint`; `git add ... && git commit -m "feat(reports): add annual work record export"`.

## Tarea 2.6 — Rastro de edición y retención

**Files:**
- Modify: `src/components/admin/EditEntryDialog.tsx`
- Modify: `src/components/admin/EntriesReview.tsx`
- Modify: `AGENTS.md` (se hará también en la tarea final)

**Interfaces:**
- Consumes: `edited_at`, `edited_by`, `edit_reason` de 0.1.

- [ ] **Paso 1: exigir motivo en `EditEntryDialog`.** Añadir textarea «Motivo de la edición» obligatorio; al guardar, `update({ ..., edited_at: new Date().toISOString(), edited_by: profile.id, edit_reason: reason })`. Recalcular `total_minutes`.
- [ ] **Paso 2: mostrar el rastro.** En `EntriesReview`, badge «Editado» con tooltip/fecha y motivo; en `MonthlyHistory` del empleado, marca discreta.
- [ ] **Paso 3: comprobar retención.** `setup.sql` ya revoca `delete` en `clock_entries`/`breaks` y `update/delete` en `punch_events`. Añadir comentario de cabecera: «Conservación mínima 4 años (RD 8/2019); no borrar registros».
- [ ] **Paso 4: QA.** Editar una entry sin motivo → bloqueado; con motivo → guarda y aparece «Editado»; `audit_logs` conserva el valor anterior; el libro de jornada marca la fila.
- [ ] **Paso 5: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/admin/EditEntryDialog.tsx src/components/admin/EntriesReview.tsx AGENTS.md database/setup.sql && git commit -m "feat(record): require edit reason and document retention"`.

---

# Fase 3 — Punto 4: alerta de fichajes incompletos

## Tarea 3.1 — Detección y diálogo al entrar

**Files:**
- Create: `src/lib/incidents.ts`
- Create: `src/components/clock/IncidentAlert.tsx`
- Modify: `src/pages/Dashboard.tsx`

**Interfaces:**
- Produces: `OpenIncident { entry: ClockEntry; daysOpen: number }`; `loadOpenIncidents(userId, lookbackDays = 30): Promise<OpenIncident[]>`.

- [ ] **Paso 1: crear `loadOpenIncidents`.** Query `clock_entries` con `work_date < today`, `work_date >= today - 30`, `status <> 'off'`; orden descendente; calcular `daysOpen` con `diffMinutes`/días. Incluir entries con `clock_out` null.
- [ ] **Paso 2: crear `IncidentAlert`.** `Dialog` con lista: fecha, «Sin salida» o «Jornada abierta», duración. Botón «Solicitar corrección» por fila (abre `CorrectionRequestDialog` con la entry), botón «Más tarde» y enlace «Ver mis fichajes».
- [ ] **Paso 3: integrar en `Dashboard`.** Cargar al montar; abrir si hay incidencias y no se ha pospuesto en esta sesión (`sessionStorage` con clave `incidents-snoozed-${today}`). Tras corregir, recargar y cerrar.
- [ ] **Paso 4: QA.** Crear una entry de ayer sin salida; entrar → diálogo; «Más tarde» → no reaparece en la misma sesión; cerrar sesión y volver → reaparece; corregir → desaparece.
- [ ] **Paso 5: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/lib/incidents.ts src/components/clock/IncidentAlert.tsx src/pages/Dashboard.tsx && git commit -m "feat(clock): alert on incomplete previous shifts"`.

## Tarea 3.2 — Aviso persistente y acceso directo

**Files:**
- Create: `src/components/clock/IncidentBanner.tsx`
- Modify: `src/pages/Dashboard.tsx`
- Modify: `src/components/clock/MonthlyHistory.tsx`

**Interfaces:**
- Consumes: `OpenIncident`, `CorrectionRequestDialog`.

- [ ] **Paso 1: crear `IncidentBanner`.** Banda ámbar compacta sobre el contador: «Tienes N fichajes sin cerrar» + botón «Revisar». Se muestra si el diálogo se pospuso.
- [ ] **Paso 2: conectarlo en `Dashboard`.** Estado `incidents`; al pulsar «Revisar», reabrir el diálogo.
- [ ] **Paso 3: marcar filas abiertas en `MonthlyHistory`.** Badge «Sin cerrar» y botón «Corregir» para esas filas.
- [ ] **Paso 4: QA y commit.** `pnpm run build && pnpm run lint`; `git add src/components/clock/IncidentBanner.tsx src/pages/Dashboard.tsx src/components/clock/MonthlyHistory.tsx && git commit -m "feat(clock): keep incomplete-shift warning visible"`.

---

# Fase 4 — Punto 3: tipos de ausencia, medios días y rangos

## Tarea 4.1 — Esquema de ausencias y RPCs

**Files:**
- Modify: `database/setup.sql`
- Modify: `src/lib/database.types.ts`

**Interfaces:**
- Produces: `AbsenceType`, campos `half_day/group_id/note/created_by`, RPCs `request_absence`, `review_absence`, `cancel_absence`.

- [ ] **Paso 1: ampliar `holidays`.** `type` check: `festivo`, `vacaciones`, `baja`, `permiso_retribuido`, `asuntos_propios`, `formacion`, `maternidad_paternidad`, `ausencia_injustificada`. Añadir `half_day text default 'none' check in ('none','am','pm')`, `group_id uuid`, `note text`, `created_by uuid references profiles(id)`. Cambiar `vacation_days_year` a `numeric(4,1)`.
- [ ] **Paso 2: sustituir el unique `(holiday_date, user_id)`.** Dejar índice parcial `(holiday_date, user_id, half_day) where user_id is not null and status <> 'rechazado'` y un trigger `check_absence_overlap` que rechace: un día completo junto a cualquier medio día, dos medios días iguales, y dos filas del mismo grupo solapadas. Permitir AM + PM el mismo día.
- [ ] **Paso 3: crear `request_absence(p_start, p_end, p_type, p_start_half, p_end_half, p_note, p_include_weekends)`.** `security definer`; valida fechas (máx. 60 días), tipo permitido y usuario. Empleado: tipos `vacaciones`, `permiso_retribuido`, `asuntos_propios`, `formacion`, estado `pendiente`. Admin: cualquier tipo, estado `aprobado`. Expande a filas diarias con `group_id`; salta sábados/domingos y festivos para los tipos laborables (no para `baja`/`maternidad`); aplica medio día al primer y último día insertado; comprueba solapes y saldo de vacaciones (aprobado + pendiente + nuevo ≤ `vacation_days_year`).
- [ ] **Paso 4: crear `review_absence(p_group_id, p_status, p_note)`.** Admin-only; actualiza todas las filas pendientes del grupo; si aprueba vacaciones, revalida saldo.
- [ ] **Paso 5: crear `cancel_absence(p_group_id)`.** Empleado solo puede borrar sus grupos en `pendiente`; admin puede borrar cualquiera.
- [ ] **Paso 6: actualizar RLS y tipos.** Select igual que hoy; insert/delete de empleado limitados a sus solicitudes pendientes; admin all. `database.types.ts`: `AbsenceType`, `HalfDay`, campos nuevos y funciones.
- [ ] **Paso 7: verificar y commit.** `pnpm run build && pnpm run lint`; `git add database/setup.sql src/lib/database.types.ts && git commit -m "feat(absences): add types, half days and ranges schema"`.

## Tarea 4.2 — Librería de ausencias

**Files:**
- Create: `src/lib/absences.ts`

**Interfaces:**
- Produces: `ABSENCE_TYPES: AbsenceTypeMeta[]`; `absenceMeta(type)`; `vacationDayValue(row)`; `countVacationDays(rows)`; `requestAbsence(input)`, `reviewAbsence(groupId, status, note?)`, `cancelAbsence(groupId)`, `loadYearAbsences(year)`.

- [ ] **Paso 1: definir metadatos.** Cada tipo: `value`, `label`, `short`, `color` (clases Tailwind), `countsAsVacation`, `employeeCanRequest`, `requiresJustification`. Colores: vacaciones `primary`, baja `rose`, permiso `sky`, asuntos `amber`, formación `violet`, maternidad `pink`, injustificada `slate`.
- [ ] **Paso 2: implementar las llamadas RPC.** `requestAbsence` con `p_start`, `p_end`, `p_type`, `p_start_half`, `p_end_half`, `p_note`, `p_include_weekends`; devolver `group_id`. `reviewAbsence` y `cancelAbsence` con manejo de error verbatim.
- [ ] **Paso 3: implementar el cálculo de saldo.** `countVacationDays` suma 1 por día completo y 0.5 por medio día, solo `type='vacaciones'` y `status='aprobado'`.
- [ ] **Paso 4: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/lib/absences.ts && git commit -m "feat(absences): add domain helpers and balance"`.

## Tarea 4.3 — Rediseño de `/vacaciones` con tipos y rangos

**Files:**
- Create: `src/components/absences/AbsenceCalendar.tsx`
- Create: `src/components/absences/AbsenceDialog.tsx`
- Create: `src/components/absences/PendingAbsences.tsx`
- Modify: `src/pages/Vacaciones.tsx`

**Interfaces:**
- Consumes: `ABSENCE_TYPES`, `requestAbsence`, `reviewAbsence`, `cancelAbsence`, `countVacationDays`.
- Produces: `AbsenceCalendar({ year, entries, festivos, today, onPick })`, `AbsenceDialog({ open, date, target, onClose, onSaved })`, `PendingAbsences({ groups, onReview })`.

- [ ] **Paso 1: extraer el calendario.** Mover `MonthGrid` a `AbsenceCalendar`; colorear por `absenceMeta(type)`; marcar `AM`/`PM`; leyenda dinámica solo con tipos presentes.
- [ ] **Paso 2: crear `AbsenceDialog`.** Modo «Un día» / «Varios días»; tipo; fecha inicio/fin; medio día inicio/fin (`none`/`am`/`pm`); nota; checkbox «Incluir fines de semana» (solo admin o tipos no laborables); vista previa «X días laborables». Empleado: «Solicitar»; admin: «Añadir aprobado».
- [ ] **Paso 3: agrupar pendientes.** `PendingAbsences` agrupa por `group_id`, muestra empleado, tipo, rango y días; aprobar/rechazar todo el grupo; badge de conteo.
- [ ] **Paso 4: adaptar el saldo.** La card superior cuenta solo vacaciones aprobadas (medio día = 0,5) y pendientes; el resto de tipos se muestran en un desglose «Otras ausencias».
- [ ] **Paso 5: QA.** Solicitar un rango de lunes a viernes que cruce un festivo → 4 días; medio día AM + PM el mismo día → 1 día; solape → error; aprobar → saldo; baja creada por admin → no consume vacaciones.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/absences src/pages/Vacaciones.tsx && git commit -m "feat(absences): add type, half-day and range UI"`.

## Tarea 4.4 — Calendario mensual con tipos

**Files:**
- Modify: `src/pages/Calendario.tsx`
- Modify: `src/components/layout/AppShell.tsx` (etiqueta «Vacaciones y ausencias»)

**Interfaces:**
- Consumes: `absenceMeta`, `Holiday` ampliado.

- [ ] **Paso 1: colorear por tipo.** Sustituir los estilos fijos de vacaciones por `absenceMeta(h.type).color`; mantener festivo, pendiente y rechazado. Añadir `AM`/`PM` en el día.
- [ ] **Paso 2: leyenda dinámica.** Generar la leyenda con los tipos presentes en el mes; no mostrar tipos vacíos.
- [ ] **Paso 3: textos y enlace.** «Festivos, vacaciones y ausencias»; el botón lleva a `/vacaciones` con el texto «Gestionar ausencias».
- [ ] **Paso 4: QA y commit.** `pnpm run build && pnpm run lint`; `git add src/pages/Calendario.tsx src/components/layout/AppShell.tsx && git commit -m "feat(calendar): render absence types and half days"`.

## Tarea 4.5 — QA de saldos y solapes

**Files:**
- Modify: `src/lib/absences.ts` (solo si el QA encuentra un fallo)
- Modify: `AGENTS.md` (se hará en la tarea final)

- [ ] **Paso 1: matriz manual.** (a) 22 días, 1 medio día → quedan 21,5; (b) rango con fin de semana → no cuenta; (c) rango con festivo → no cuenta; (d) dos solicitudes solapadas → rechazo; (e) AM + PM → 1 día; (f) dos empleados el mismo día → permitido; (g) rechazar → libera el saldo; (h) baja → no toca saldo.
- [ ] **Paso 2: corregir lo que falle y repetir.** `pnpm run build && pnpm run lint`.
- [ ] **Paso 3: commit (si hay cambios).** `git add ... && git commit -m "fix(absences): correct balance and overlap edge cases"`.

---

# Fase 5 — Punto 5: fichaje sin conexión

> **Límite de alcance:** esta fase deja la cola y el replay listos. Que la app *cargue* sin red tras cerrar el navegador depende del service worker y del manifest, que se añadirán con las instrucciones PWA del usuario. El kiosco no funciona offline porque el PIN se valida contra GoTrue.

## Tarea 5.1 — RPC `sync_punches` idempotente

**Files:**
- Modify: `database/setup.sql`
- Modify: `src/lib/database.types.ts`

**Interfaces:**
- Produces: `sync_punches(p_punches jsonb) returns jsonb`, con forma `{ synced: string[], conflicts: { client_id: string, reason: string }[] }`.

- [ ] **Paso 1: crear la función.** `security definer`, `set search_path = public`, `auth.uid()` obligatorio. Recibe un array de hasta 200 objetos `{ client_id, action, occurred_at, device_info }`. Ordena por `occurred_at` ascendente.
- [ ] **Paso 2: aplicar cada item.** Llamar a `apply_punch(auth.uid(), action, occurred_at, client_id, 'offline', device_info)` dentro de un bloque `begin ... exception when others then ... end` para que un conflicto no aborte el resto. Si `client_id` ya existe, contar como sincronizado.
- [ ] **Paso 3: validar.** `occurred_at` entre `now() - 7 days` y `now() + 5 minutes`; acción permitida; como máximo 200 items. Devolver conflictos con el mensaje real.
- [ ] **Paso 4: permisos y tipos.** `grant execute` a `authenticated`; añadir `sync_punches` a `Functions`.
- [ ] **Paso 5: verificar y commit.** `pnpm run build && pnpm run lint`; `git add database/setup.sql src/lib/database.types.ts && git commit -m "feat(offline): add idempotent punch sync rpc"`.

## Tarea 5.2 — Cola local y proyección optimista

**Files:**
- Create: `src/lib/offline-queue.ts`
- Create: `src/lib/offline-projection.ts`
- Modify: `src/lib/clock-service.ts`
- Modify: `src/hooks/use-clock.ts`

**Interfaces:**
- Produces:
  - `QueuedPunch { id: string; userId: string; action: PunchAction; occurredAt: string; deviceInfo: Json | null }`
  - `enqueuePunch(input)`, `takeQueue(userId)`, `removePunch(id)`, `queueSize(userId)`, `subscribeQueue(cb)`
  - `punchOrQueue(action): Promise<{ queued: boolean; entry: ClockEntry | null }>`
  - `flushQueue(userId): Promise<{ synced: number; conflicts: number }>`
  - `projectClockState(entry, breaks, queue): { entry; breaks; status; pending }`

- [ ] **Paso 1: crear `offline-queue.ts`.** Clave `control-horario:queue:v1`; array JSON; operaciones atómicas con `try/catch`; notificar a suscriptores con `window.dispatchEvent` o callbacks. Los items se guardan por `userId` para que una tablet compartida no mezcle empleados.
- [ ] **Paso 2: crear `offline-projection.ts`.** Aplicar en orden los punches pendientes sobre la entry/breaks del servidor: `in` crea entry provisional; `break_start` añade break; `break_end` lo cierra; `out` fija `clock_out` y `status='off'`. Devolver `pending` = número de acciones.
- [ ] **Paso 3: ampliar `clock-service.ts`.** `punchOrQueue`: si `navigator.onLine` es false, encolar y devolver `{ queued: true, entry: null }`; si la llamada falla por red (`TypeError`, `Failed to fetch`), encolar; si falla por negocio, lanzar. `flushQueue`: enviar la cola al RPC, eliminar los sincronizados y los conflictos (estos se devuelven para avisar).
- [ ] **Paso 4: adaptar `use-clock.ts`.** Usar `punchOrQueue` y `projectClockState`; exponer `pendingCount`; en `refresh`, si hay cola, proyectar sobre el estado del servidor. No bloquear la UI si el refresh falla por red.
- [ ] **Paso 5: QA.** Con DevTools en offline: entrada, pausa, reanudar y salida; la UI refleja el estado y `queueSize` sube; al volver online se sincroniza y `punch_events.source='offline'`.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/lib/offline-queue.ts src/lib/offline-projection.ts src/lib/clock-service.ts src/hooks/use-clock.ts && git commit -m "feat(offline): queue punches and project optimistic state"`.

## Tarea 5.3 — Aviso de conexión y vaciado de cola

**Files:**
- Create: `src/components/clock/OfflineBanner.tsx`
- Modify: `src/pages/Dashboard.tsx`
- Modify: `src/pages/Kiosk.tsx`
- Modify: `src/components/layout/AppShell.tsx`

**Interfaces:**
- Consumes: `queueSize`, `subscribeQueue`, `flushQueue`, `useClock().pendingCount`.

- [ ] **Paso 1: crear `OfflineBanner`.** Banda con icono `WifiOff` cuando `!navigator.onLine` o `pendingCount > 0`; texto «Sin conexión: tus fichajes se guardarán y se enviarán al reconectar»; contador; botón «Reintentar».
- [ ] **Paso 2: integrar en `Dashboard`.** Mostrar bajo la cabecera; al montar y en el evento `online`, llamar a `flushQueue`; si hay conflictos, toast con el motivo real.
- [ ] **Paso 3: integrar en `Kiosk`.** Mostrar el mismo aviso; si el empleado ficha offline, la acción se encola y la pantalla de éxito indica «Guardado sin conexión». El auto-logout sigue funcionando.
- [ ] **Paso 4: aviso al cerrar sesión.** En `AppShell`, si `queueSize(profile.id) > 0`, confirmar antes de salir: «Tienes N fichajes sin enviar; se enviarán cuando vuelvas a entrar con conexión».
- [ ] **Paso 5: QA.** Offline → banner; online → se vacía; conflicto simulado (borrar una entry en Supabase) → toast y cola limpia.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/clock/OfflineBanner.tsx src/pages/Dashboard.tsx src/pages/Kiosk.tsx src/components/layout/AppShell.tsx && git commit -m "feat(offline): surface connection state and sync queue"`.

## Tarea 5.4 — QA de replay y documentación

**Files:**
- Modify: `AGENTS.md`
- Modify: `src/lib/offline-queue.ts` / `src/lib/offline-projection.ts` (solo fixes)

- [ ] **Paso 1: matriz manual.** (a) in + out offline → 2 eventos; (b) out antes que in en la cola → conflicto claro; (c) reintento del mismo `client_id` → no duplica; (d) dos usuarios en la misma tablet → colas separadas; (e) cambio de día durante el offline → `work_date` correcto; (f) reloj del dispositivo 10 min adelantado → conflicto de rango.
- [ ] **Paso 2: corregir y repetir.** `pnpm run build && pnpm run lint`.
- [ ] **Paso 3: documentar.** En `AGENTS.md`: cola en `localStorage`, límite 7 días, kiosco requiere red, la carga offline completa queda pendiente de PWA.
- [ ] **Paso 4: commit.** `git add AGENTS.md src/lib && git commit -m "docs(offline): document queue limits and pwa dependency"`.

---

# Fase 6 — Punto 7: turnos y planificación

## Tarea 6.1 — Tabla `shifts` y RLS

**Files:**
- Modify: `database/setup.sql`
- Modify: `src/lib/database.types.ts`

**Interfaces:**
- Produces: tabla `shifts`; `ShiftStatus = 'draft' | 'published'`.

- [ ] **Paso 1: crear la tabla.** `id`, `user_id`, `shift_date date`, `start_time time`, `end_time time`, `break_minutes integer default 0`, `location text`, `notes text`, `status text default 'draft' check in ('draft','published')`, `created_by`, `created_at`, `updated_at`. Índices `(user_id, shift_date)` y `(shift_date)`.
- [ ] **Paso 2: RLS.** Empleado: `select` de sus turnos `status='published'`. Admin: `for all`. Trigger de auditoría `trg_audit_shifts`.
- [ ] **Paso 3: tipos.** Añadir `shifts` a `database.types.ts`.
- [ ] **Paso 4: verificar y commit.** `pnpm run build && pnpm run lint`; `git add database/setup.sql src/lib/database.types.ts && git commit -m "feat(shifts): add shift planning table and rls"`.

## Tarea 6.2 — Librería de turnos

**Files:**
- Create: `src/lib/shifts.ts`

**Interfaces:**
- Produces:
  - `ShiftInput { user_id; shift_date; start_time; end_time; break_minutes; location?; notes?; status? }`
  - `shiftMinutes(shift): number`
  - `shiftRange(shift): { start: Date; end: Date }`
  - `loadWeekShifts(weekStart: string): Promise<Shift[]>`
  - `createShift(input)`, `updateShift(id, patch)`, `deleteShift(id)`, `publishWeek(weekStart)`
  - `compareShiftToEntry(shift, entry): { lateMinutes; earlyLeaveMinutes; missing }`

- [ ] **Paso 1: implementar utilidades.** `shiftRange` construye `new Date(`${shift_date}T${start_time}`)`; si `end_time <= start_time`, suma un día. `shiftMinutes` resta `break_minutes` y nunca baja de 0.
- [ ] **Paso 2: implementar CRUD.** `loadWeekShifts` con `gte/lte` sobre `shift_date`; `publishWeek` actualiza a `published` los `draft` de la semana; errores verbatim.
- [ ] **Paso 3: implementar adherencia.** Comparar `entry.clock_in/out` con `shiftRange`; devolver minutos de retraso/salida anticipada y `missing` si no hay entry.
- [ ] **Paso 4: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/lib/shifts.ts && git commit -m "feat(shifts): add planning helpers and adherence"`.

## Tarea 6.3 — Pantalla admin de planificación

**Files:**
- Create: `src/pages/Planificacion.tsx`
- Create: `src/components/shifts/WeekGrid.tsx`
- Create: `src/components/shifts/ShiftDialog.tsx`
- Modify: `src/App.tsx`
- Modify: `src/components/layout/AppShell.tsx`

**Interfaces:**
- Consumes: `loadWeekShifts`, `createShift`, `updateShift`, `deleteShift`, `publishWeek`.
- Produces: ruta `/planificacion` (solo admin).

- [ ] **Paso 1: crear `WeekGrid`.** Filas = empleados; columnas = 7 días; chips de turno con hora y ubicación; contador de cobertura por día; resaltar hoy. Navegación semana anterior/siguiente.
- [ ] **Paso 2: crear `ShiftDialog`.** Empleado, fecha, hora inicio/fin, pausa, ubicación, notas, estado. Validar solapes del mismo empleado; avisar si `end_time <= start_time` («turno nocturno»). Guardar/eliminar.
- [ ] **Paso 3: crear `Planificacion`.** Cargar semana y empleados; botones «Copiar semana anterior» (crea borradores) y «Publicar semana» (confirmación + toast con número de turnos). Mostrar solo borradores si el admin lo elige.
- [ ] **Paso 4: rutas y menú.** `/planificacion` en el bloque admin; icono `CalendarRange` o `CalendarClock`; etiqueta «Planificación».
- [ ] **Paso 5: QA.** Crear turnos, copiar semana, publicar; solape → aviso; empleado no ve borradores.
- [ ] **Paso 6: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/pages/Planificacion.tsx src/components/shifts src/App.tsx src/components/layout/AppShell.tsx && git commit -m "feat(shifts): add weekly planning board"`.

## Tarea 6.4 — Vista del empleado y próximo turno

**Files:**
- Create: `src/pages/MiPlanificacion.tsx`
- Create: `src/components/clock/NextShiftCard.tsx`
- Modify: `src/App.tsx`
- Modify: `src/components/layout/AppShell.tsx`
- Modify: `src/pages/Dashboard.tsx`

**Interfaces:**
- Consumes: `loadWeekShifts`, `shiftRange`.

- [ ] **Paso 1: crear `/mi-planificacion`.** Lista de las próximas 4 semanas con día, hora, pausa y ubicación; estado vacío claro. Solo turnos publicados (RLS).
- [ ] **Paso 2: crear `NextShiftCard`.** Próximo turno en Dashboard: «Hoy 14:00–22:00» o «Mañana…»; si no hay, «Sin turnos publicados».
- [ ] **Paso 3: rutas y menú.** Ruta autenticada; entrada «Mi planificación» para todos.
- [ ] **Paso 4: QA y commit.** `pnpm run build && pnpm run lint`; `git add src/pages/MiPlanificacion.tsx src/components/clock/NextShiftCard.tsx src/App.tsx src/components/layout/AppShell.tsx src/pages/Dashboard.tsx && git commit -m "feat(shifts): add employee schedule view"`.

## Tarea 6.5 — Planificado vs real y QA nocturno

**Files:**
- Create: `src/components/shifts/ShiftAdherence.tsx`
- Modify: `src/pages/Planificacion.tsx`

**Interfaces:**
- Consumes: `compareShiftToEntry`, `loadWeekShifts`.

- [ ] **Paso 1: crear la tabla de adherencia.** Por empleado y día: planificado, fichado, diferencia de entrada/salida, estado (`ok`, `tarde`, `salida anticipada`, `ausente`). Cargar entries de la semana.
- [ ] **Paso 2: integrar como pestaña «Planificado vs real».** En `Planificacion`, `Tabs` con «Cuadrante» y «Adherencia».
- [ ] **Paso 3: QA nocturno.** Turno 22:00–06:00: la salida se compara con el día siguiente; no marcar ausencia si la entry cruza medianoche; turno de 6 h con 30 min de pausa → 5,5 h.
- [ ] **Paso 4: verificar y commit.** `pnpm run build && pnpm run lint`; `git add src/components/shifts/ShiftAdherence.tsx src/pages/Planificacion.tsx && git commit -m "feat(shifts): compare planned and actual time"`.

---

# Cierre — Documentación y verificación global

## Tarea 7.1 — `AGENTS.md` y tipos finales

**Files:**
- Modify: `AGENTS.md`
- Modify: `src/lib/database.types.ts` (si quedó algún tipo pendiente)

- [ ] **Paso 1: actualizar arquitectura.** Rutas nuevas (`/kiosk`, `/mi-registro`, `/planificacion`, `/mi-planificacion`), tablas (`punch_events`, `correction_requests`, `overtime_records`, `shifts`), RPCs (`punch_clock`, `sync_punches`, `request_absence`, `review_absence`, `review_correction`) y la ubicación de `PIN_PADDING`.
- [ ] **Paso 2: documentar reglas.** Registro inmutable, retención 4 años, kiosco requiere red, cola offline 7 días, ausencias y saldo, turnos.
- [ ] **Paso 3: verificación global.** `pnpm run build && pnpm run lint`; comprobar que no hay `.js` en `src`; revisar que `setup.sql` incluye todas las tablas y RLS.
- [ ] **Paso 4: commit.** `git add AGENTS.md src/lib/database.types.ts && git commit -m "docs(agents): document kiosk, legal record, absences and shifts"`.

## Cobertura del encargo

| Punto pedido | Tareas |
| --- | --- |
| 1. Modo kiosco | 1.1, 1.2, 1.3, 1.4 |
| 2. Registro legal completo | 0.1, 0.2, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6 |
| 3. Tipos de baja, medios días y rangos | 4.1, 4.2, 4.3, 4.4, 4.5 |
| 4. Alerta al volver a entrar | 3.1, 3.2 |
| 5. Fichaje sin conexión | 5.1, 5.2, 5.3, 5.4 |
| 7. Turnos y planificación | 6.1, 6.2, 6.3, 6.4, 6.5 |

## Handoff PWA

La fase 5 deja la cola y el replay. Cuando el usuario aporte las instrucciones PWA se añadirá:

- `manifest.webmanifest`, iconos y metadatos.
- Service worker (precache del shell, estrategia para Supabase).
- Pantalla de actualización y modo standalone.
- Prueba de recarga completa sin red.

Hasta entonces, no se instala `vite-plugin-pwa` ni se toca `vite.config.ts`.

## Autocheck del plan

- [x] Cada punto del encargo tiene al menos una tarea.
- [x] Cada tarea termina en build+lint y commit.
- [x] Las interfaces de una tarea coinciden con las que consumen las siguientes.
- [x] Los cinco riesgos del Review Focus tienen QA asignado.
- [x] No hay dependencias nuevas ni tests que el proyecto no tenga.


