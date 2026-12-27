# Plan por fases: app de escritorio local

> **Para quien lo ejecute:** usar la skill `executing-plans`, tarea a tarea, en una sola sesión. Leer antes el [diseño](../../specs/2026-12-22-escritorio-local-design.md); las reglas R1-R30 están allí.

**Objetivo:** sustituir la web con Supabase por una app Tauri 2 con Rust y SQLite, para un único PC con Linux Mint 22 y sin internet. Se desarrolla en Windows.

## Estado

Una fase solo puede estar: `Pendiente`, `En curso`, `Bloqueada` o `Finalizada`.

| Fase | Resultado | Tareas | Estado |
| --- | --- | --- | --- |
| [1. Base](fase-1-base.md) | La app abre y guarda datos sin perderlos | 5 | Finalizada |
| [2. Acceso y fichaje](fase-2-acceso-y-fichaje.md) | Las reglas de fichaje funcionan en Rust | 6 | Finalizada |
| [3. Pantallas de fichaje](fase-3-pantallas-fichaje.md) | Se puede fichar de principio a fin | 5 | Finalizada |
| [4. Gestión](fase-4-gestion.md) | Ausencias, correcciones, extras y turnos | 6 | Finalizada |
| [5. Datos](fase-5-datos.md) | Exportar, copiar y restaurar | 6 | Finalizada |
| [6. Limpieza](fase-6-limpieza.md) | No queda nada de Supabase | 4 | Finalizada |
| [7. Entrega](fase-7-entrega.md) | Instalador probado en el PC real | 5 | Bloqueada: faltan las pruebas en el PC real (7-E a 7-J) |

Las fases 8 y 9 están en [otro plan](../2026-12-23-cierre-y-avisos/README.md). La prueba en el PC real se hace con la 0.3.0.

Van en orden. No se empieza una fase si la anterior no está `Finalizada`.

## Reglas de cierre

Una fase está `Finalizada` **solo si se cumplen todas** estas condiciones generales y todos los criterios de su archivo:

- **G1.** Terminan sin errores, en la misma versión del código: `pnpm run build`, `pnpm run lint`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test`. Los de Cargo se ejecutan en `src-tauri/`.
- **G2.** Ninguna prueba está desactivada, omitida ni debilitada para que pase.
- **G3.** Todas las tareas de la fase están hechas. No quedan `TODO`, datos falsos ni botones sin función en lo que la fase entrega.
- **G4.** No queda ningún fallo conocido que incumpla una regla del diseño. Los fallos menores se anotan y los acepta el operador.
- **G5.** Cada criterio tiene evidencia en `evidencias.md`: fecha, commit, comando o pasos, y resultado observado.
- **G6.** El trabajo está en commits de `dev` y `git status` sale limpio.
- **G7.** Al final de cada fase, y solo si G1 a G6 y los criterios de la fase están en verde, se compila para Linux Mint 22 con `bash packaging/linux/package.sh`. El comando repite las pruebas estrictas y se detiene si alguna falla. Después genera el `.deb`, lo instala en un Ubuntu 24.04 limpio y abre la app sin red. La fase no se cierra si esto falla, y el `.deb` se entrega al operador para que lo pruebe cuando tenga el PC.

Además:

- **No hay cierres parciales.** Un 95 % es `En curso`.
- **Lo no comprobado no cuenta.** Si algo no se puede probar, la fase queda `Bloqueada` y se dice qué falta.
- **Los criterios no se rebajan durante el trabajo.** Cambiarlos exige el sí del operador y queda anotado en `evidencias.md`.
- **Si una fase posterior rompe un criterio anterior**, la fase afectada vuelve a `En curso`.

## Cómo se comprueba cada criterio

- **[A]** Automático: una prueba o un comando con resultado claro.
- **[M]** Manual: se hace en la app compilada y abierta, no en un navegador, y se guarda captura o resultado. Se comprueba en Windows y, si afecta a la pantalla, la ventana, los archivos o el arranque, también con el paquete instalado en Ubuntu 24.04.
- **[O]** Operador: solo lo puede confirmar él, por ejemplo en el PC real con Mint.

## Restricciones para todas las tareas

- Primero la prueba que falla y después el código. Un commit por tarea, en `dev`, con Conventional Commits. Sin push ni PR salvo petición expresa.
- `src/` sigue siendo solo TypeScript. Interfaz en español, `es-ES`, semana de lunes a domingo, zona `Europe/Madrid`.
- Las pruebas usan un reloj simulado y una base de datos temporal; nunca la real.
- Instalar algo que no figure en el diseño requiere preguntar.
- La versión web deja de ser utilizable a partir de la fase 3. Antes de empezar la fase 1 se crea la etiqueta local `web-final` para poder volver.
