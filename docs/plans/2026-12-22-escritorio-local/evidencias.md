# Evidencias

Aquí se anota la prueba de cada criterio cumplido. Sin entrada, el criterio no cuenta como cumplido.

Formato:

```
### 2-C · 2027-01-15 · commit abc1234
Comando o pasos: ...
Resultado observado: ...
```

## Criterios cumplidos

Ejecutable de producción compilado desde el commit `b9d9484`, en el PC de desarrollo (no es el PC de destino).

### 1-C · 2026-12-22 · b9d9484
Pasos: guardar una fila de prueba, abrir y cerrar la app tres veces.
Resultado: el mismo archivo (mismo identificador en disco), la fila sigue y `integrity_check` devuelve `ok` las tres veces.

### 1-D · 2026-12-22 · b9d9484
Comando: `cargo test failed_migration_leaves_database_unchanged`.
Resultado: pasa. La versión sigue siendo 1, el nombre no cambia y la columna nueva no existe.

### 1-E · 2026-12-22 · b9d9484
Pasos: sustituir la base de datos por 60 000 bytes aleatorios y abrir la app.
Resultado: pantalla «Los datos están dañados»; la huella SHA-256 es la misma antes y después.

### 1-F · 2026-12-22 · b9d9484
Comando: `cargo test rejects_`.
Resultado: UPDATE, DELETE e INSERT OR REPLACE sobre `punch_events` fallan.

### 1-G · 2026-12-22 · b9d9484
Pasos: ejecutar el hook con el código correcto, con un error en Rust y con otro en TypeScript.
Resultado: códigos 0, 2 y 2. Al retirar los errores vuelve a 0.

### 1-H · 2026-12-22 · b9d9484
Referencia para la fase 7, con la base de datos vacía:
- Arranque: 2,2 s la primera vez, que incluye crear los datos; entre 0,26 y 0,37 s las tres siguientes.
- Memoria: entre 338 y 363 MB sumando el conjunto de trabajo de 7 procesos, que cuenta varias veces la memoria compartida; entre 193 y 210 MB de memoria privada.
- Ejecutable: 11,2 MB.

Aviso: la primera cifra de memoria supera el límite de 300 MB de la fase 7. Todavía no se ha optimizado nada.

### 1-B · 2026-12-22 · b9d9484
Pasos: el operador desactiva la red de Windows y abre el ejecutable de producción.
Resultado: captura de las 15:10 con «Datos locales · esquema 1». El inicio de sesión muestra `Failed to fetch` porque aún usa Supabase; se sustituye en la fase 3.

### 1-A · 2026-12-22 · dc80129
Comando: `bash .claude/hooks/check.sh`.
Resultado: `build`, `lint`, `fmt`, `clippy` y 19 pruebas de Rust correctos. Los demás criterios tienen evidencia y no hay fallos conocidos.

Fase 2, comprobada en el commit `44083bf` el 2026-12-22.

### 2-A · 2026-12-22 · 44083bf
Comando: `bash .claude/hooks/check.sh`.
Resultado: `build`, `lint`, `fmt`, `clippy` y 87 pruebas de Rust correctos (84 + 2 + 1). Existen todas las pruebas nombradas en la fase.

### 2-B · 2026-12-22 · 44083bf
Comando: `cargo test domain::punch`.
Resultado: 14 pruebas; cada fila de la tabla de casos tiene la suya. Los cambios de hora de 2027 dan 420 y 540 min.

### 2-C · 2026-12-22 · 44083bf
Comando: `cargo test --test crash`, cinco veces seguidas.
Resultado: 50 muertes forzadas por ejecución, sin fichajes perdidos ni a medias, con `integrity_check` y las dos cadenas correctas. Contraprueba: si se anuncia antes de guardar o se quita la transacción, la prueba falla.

### 2-D · 2026-12-22 · 44083bf
Comando: `cargo test commands::tests`.
Resultado: un empleado recibe `forbidden` en todos los comandos de administrador, llamando a la app real sin ventana. Contraprueba: al permitirlo a propósito, la prueba falla.

### 2-E · 2026-12-22 · 44083bf
Comando: `cargo test personal_commands_accept_neither_time_nor_identity a_full_punch` (cada prueba por separado).
Resultado: ningún comando personal acepta hora ni identidad, y los datos añadidos por la interfaz se ignoran.

### 2-F · 2026-12-22 · 44083bf
Comando: `cargo test --test privacy`.
Resultado: ni el registro ni la auditoría contienen PIN, huellas de PIN o códigos de recuperación. Contraprueba: al quitar el filtro, la prueba falla.

### 2-G · 2026-12-22 · 44083bf
Comando: `cargo test chain_reports_first_altered_row`.
Resultado: señala la fila alterada en cuatro tipos de cambio y la siguiente cuando se borra una. Límite conocido: no detecta que falten las últimas filas; por eso cada copia guardará la última huella (R22).

### Reapertura de las fases 1 y 2 · 2026-12-22 · 2d71013
Una revisión independiente (`senior-advisor`) encontró fallos que las pruebas anteriores no cubrían. Ambas fases se reabrieron y se volvieron a cerrar en `2d71013`. Cada corrección tiene una prueba que se vio fallar antes, salvo la de 2-G, donde el código ya era correcto y solo faltaba la prueba.

| Criterio | Qué fallaba | Prueba nueva |
| --- | --- | --- |
| 1-A, 1-E | Al cerrar un archivo dañado se volcaba su `-wal` pendiente y el archivo cambiaba | `damaged_file_with_pending_wal_is_untouched` |
| 1-A | Si faltaba el `.db` y quedaba el `-wal`, se creaba otra base encima | `missing_file_with_leftovers_is_not_recreated` |
| 1-A | Una migración no podía reconstruir una tabla con referencias | `migration_can_rebuild_a_referenced_table` |
| 2-A (R11) | Atrasar el reloj quitaba el bloqueo de PIN | `moving_the_clock_back_keeps_the_lock_for_five_minutes` |
| 2-D | Un administrador en sesión de fichar conservaba todos sus permisos | `kiosk_session_can_only_punch_even_for_an_admin` |
| 2-B | `clock_suspect` se guardaba, pero nada lo mostraba al administrador | `admin_is_warned_about_a_clock_moved_back` |
| 2-B | Un `client_id` repetido con otra acción respondía bien sin fichar | `client_id_reused_for_another_action_is_rejected` |
| 2-G | La prueba alteraba `audit_logs`, no `punch_events` | `chain_reports_first_altered_punch` |

Comando: `bash .claude/hooks/check.sh`. Resultado: `build`, `lint`, `fmt`, `clippy` y 96 pruebas de Rust correctos (93 + 2 + 1).
Prueba manual con la app compilada y una carpeta de datos aparte: sin el `.db` y con un `-wal`, muestra «Falta el archivo de datos», no crea otro y el `-wal` no cambia.
La pantalla que enseña los avisos de reloj se hace en la tarea 3.5.

### 1-I y G7 (fases 1 y 2) · 2026-12-22 · caec7b1
Comando: `bash packaging/linux/package.sh`, sobre el código de `caec7b1`.
Resultado: 96 pruebas correctas en Windows y otras 96 en Ubuntu 24.04. `.deb` de 5,5 MB, instalado en un sistema limpio y abierto con la red cortada: crea los datos, conserva el archivo al reabrir, no toca uno dañado y no sustituye uno ausente. Capturas revisadas a 1366x768.
Contraprueba: con una prueba rota solo en Linux, el comando falla y no queda ningún `.deb`.
Memoria en Ubuntu, sin contar dos veces lo compartido: 399-430 MB, por encima del límite de 300 MB de la fase 7. Se midió sin tarjeta gráfica, así que hay que repetirlo en el PC real.
No comprobado: Linux Mint con su escritorio ni el PC real.

### Fase 3 · 2026-12-22 · 80dd462
Cómo se probó: en Windows, la app compilada con su propia carpeta de datos, sin red, manejada con ratón y teclado simulados, y comparando la pantalla con la base de datos. En Linux, el `.deb` instalado en Ubuntu 24.04 con la red cortada (`packaging/linux/smoke.sh`).

| Criterio | Resultado |
| --- | --- |
| 3-A | `bash .claude/hooks/check.sh`: `build`, `lint`, `fmt`, `clippy` y 108 pruebas de Rust correctos (105 + 2 + 1). G7, abajo |
| 3-B | Desde cero: configurar, alta, entrada, pausa, vuelta y salida. 3 h 44 min guardados y los mismos en la confirmación, el panel, el historial y las estadísticas. Para no esperar horas, se movieron las horas de entrada y pausa en los datos de prueba |
| 3-C | Tras reiniciar: «Trabajando» con la jornada abierta y «En pausa» con la pausa abierta, cada una solo con sus acciones válidas |
| 3-D | Doble clic en «Fichar entrada»: un evento. Doble clic en «Iniciar pausa» del panel: una pausa, sin reanudar |
| 3-E | «Demasiados intentos. Vuelve a probar en 5:00 min.» Sigue tras reiniciar, también con el PIN bueno, y otra persona ficha mientras tanto |
| 3-F | Cierre a los 7,9 s de fichar, a los 60,0 s sin actividad y a los 5 min en Administración con el refresco de 15 s en marcha. Atrás no enseña datos de la persona anterior |
| 3-G | Al cerrar la ventana se pide PIN: el de empleado no cierra y el de administrador sí. Alt+F4, igual, en Linux |
| 3-H | Un empleado en `/admin` vuelve al inicio, y Rust responde `forbidden` a sus peticiones |
| 3-I | Jornada completa solo con teclado en Linux a 1366x768 y 1920x1080, y solo con ratón en Windows, con dos fichajes a cada tamaño. Sin textos cortados, medido en las pantallas de fichar y usuarios, y capturas revisadas |
| 3-J | Ningún archivo de la fase los importa y el paquete web no contiene `supabase`. Quedan en pantallas de las fases 4 y 5, que no están en el menú |

Fallo encontrado por la prueba de teclado: al cerrar un diálogo, el foco no volvía al botón que lo abrió. Corregido en `src/components/ui/dialog.tsx`; el mismo guion fallaba antes y pasa después.
Contraprueba: si el refresco automático renueva la sesión, o si no se cuenta el tiempo con el PC suspendido, falla la prueba de Rust correspondiente.
Recuperar el acceso: un código erróneo se rechaza y el código nuevo se enseña antes de cambiar nada; cerrar la app en ese punto deja válidos el PIN y el código anteriores.
G7: `bash packaging/linux/package.sh` termina con 0 sobre `80dd462`: 108 pruebas en cada sistema, `.deb` de 5,1 MB y recorrido con teclado correcto a los dos tamaños.
Los recorridos de 3-B, 3-C, 3-E y 3-F se hicieron antes de `397afdc`, que solo cambia la recuperación del acceso; después se repitieron el primer arranque, el fichaje, 3-G y 3-H.
Memoria en Ubuntu sin tarjeta gráfica, ya con pantallas reales: 271-315 MB a 1366x768 y 308-423 MB a 1920x1080. El límite de la fase 7 es 300 MB y se mide en el PC real.
No comprobado: el PC real con Mint, el ratón en Linux ni la suspensión real del equipo.

### Fase 4 · 2026-12-22 · 307f87b
Cómo se probó: en Windows, la app compilada con una carpeta de datos aparte, manejada con ratón y teclado simulados y comparando la pantalla con la base de datos. En Linux, el `.deb` instalado en Ubuntu 24.04 con la red cortada, solo con teclado (`packaging/linux/smoke.sh`).

| Criterio | Resultado |
| --- | --- |
| 4-A | `bash .claude/hooks/check.sh`: `build`, `lint`, `fmt`, `clippy` y 193 pruebas de Rust correctos (188 + 2 + 2 + 1). G7, abajo. G4: el operador aceptó los tres fallos menores |
| 4-B | `every_command_is_in_the_matrix` compara la tabla con los comandos registrados. Contraprueba: al quitar una fila, falla |
| 4-C | `each_caller_gets_only_what_belongs_to_them` llama a cada comando de cuatro formas. Con el identificador ajeno, la respuesta no contiene datos de la otra persona y sus filas no cambian |
| 4-D | Dos días pedidos y aprobados: 22 al año, 2 aprobados, 20 disponibles. El 28 y el 29 aparecen en el calendario anual y en el mensual |
| 4-E | Jornada de 0 min corregida a 08:00-15:00 con 30 min de pausa: 6 h 30 min. La auditoría enseña la entrada, la salida y el total anteriores. Los dos fichajes originales siguen iguales, con su huella |
| 4-F | El empleado no ve los borradores y sí los publicados. Turno 22:00-06:00 contra fichaje 22:05-06:00: 5 min tarde, 7 h 55 min |
| 4-G | Extra de 120 min y compensación de 30: «Saldo disponible 1 h 30 min» |
| 4-H | «Registro correcto: 2 fichajes y 22 cambios comprobados» tras todo lo anterior |
| 4-I | Nueve errores provocados en pantalla (solape de turnos, día ocupado, sin saldo, fin de semana, más de 60 días, vacaciones en dos años, pausa larga, hora futura y duración cero): cada uno con su motivo |

Contraprueba: nueve reglas rotas a propósito, una a una, en una copia del código. Las nueve hacen fallar alguna prueba.
Tamaño de pantalla: a 1366x768, sin textos cortados ni desborde en las pantallas nuevas.
G7: `bash packaging/linux/package.sh` termina con 0 sobre `307f87b`: 193 pruebas en cada sistema, `.deb` de 5,1 MB y los ciclos de 4-D a 4-H correctos a 1366x768 y 1920x1080.
Memoria en Ubuntu sin tarjeta gráfica: 269-316 MB a 1366x768 y 309-389 MB a 1920x1080.
No comprobado: el PC real con Mint y los campos de fecha en español en Linux. El contenedor está en inglés y los enseña con el mes delante.

### Decisiones tomadas en la fase 4

El diseño no las concretaba. El operador las conoce desde el 2026-12-22 y puede cambiarlas.

| Decisión | Motivo | Coste si no es lo que se quiere |
| --- | --- | --- |
| Los formularios envían hora de Madrid y la convierte Rust | Antes se usaba la zona horaria del PC | Ninguno |
| En una corrección, una salida igual o anterior a la entrada es del día siguiente, y la pantalla lo avisa | Sin esto no se podía corregir un turno de noche | Una errata parece una jornada larga hasta que se revisa |
| También son «estado imposible» (R20): entrada en otra fecha, hora futura, solape con otro día, pausa mayor que la jornada y reabrir la de alguien de baja | Dejarían totales falsos | Hay que corregir antes el otro día |
| Los comandos de empleado no reciben el identificador de una persona | Así no se puede pedir lo ajeno (4-C) | Ninguno |
| Las horas extra desactivadas también se rechazan en Rust | Ocultarlas en la pantalla no es un permiso | Ninguno |
| Rust comprueba la fecha pasada y el motivo de las ausencias | Antes solo lo hacía la pantalla | Ninguno |
| La ausencia injustificada cuenta fines de semana también en la vista previa | Ya se guardaba así (R17) | Ninguno |
| Las ausencias pendientes se listan sean del año que sean | En diciembre no se veían las de enero | Lista más larga |
| El exceso semanal descuenta las extras aprobadas o pendientes de esa semana | Se podía registrar dos veces | Ninguno |
| Un turno se compara con el fichaje por hora, no solo por fecha | El turno de las 22:00 puede ficharse pasada la medianoche | Fichar más de 2 horas antes, en la fecha anterior, no cuenta para ese turno |
| El aviso de jornada abierta espera 16 horas | Un turno de noche no es un olvido | El olvido se avisa más tarde |
| El historial mensual permite pedir un día que falta y ver el estado de lo pedido | No había forma de hacerlo desde la pantalla | Ninguno |

### Fase 5 · 2026-12-23 · 03a0194
Cómo se probó: en Windows, la app compilada con otro identificador y, por tanto, otra carpeta de datos, manejada con clics y teclado simulados y con los diálogos reales del sistema. En Linux, el `.deb` instalado en Ubuntu 24.04 con la red cortada, solo con teclado (`packaging/linux/smoke.sh`), a 1366x768 y 1920x1080.

| Criterio | Resultado |
| --- | --- |
| 5-A | `bash .claude/hooks/check.sh`: `build`, `lint`, `fmt`, `clippy` y 256 pruebas de Rust correctos (251 + 2 + 2 + 1). Están todas las pruebas con nombre de 5.1 a 5.6. G7, abajo. G4: el operador aceptó los tres fallos menores |
| 5-B | `totals_match_entries` y `excel_and_csv_add_up_to_the_same_totals_as_sql` comparan con una suma SQL aparte. En los archivos exportados en Linux: 475 min en SQL y CSV, y 7:55 h en pantalla, Excel y PDF |
| 5-C | Excel de Microsoft y LibreOffice abren el Excel y el CSV sin avisos: `Ana Muñoz`, `Código`, fechas y columnas correctas |
| 5-D | Borrada la carpeta de datos entera y restaurada desde la segunda carpeta: mismas filas en cada tabla, salvo una más en auditoría, que es la propia restauración, y la misma última huella. Después se puede fichar. Hecho en Windows y en Linux |
| 5-E | Al quitar la segunda carpeta sale el aviso y se puede fichar. Al devolverla vacía, la copia aparece sola y el aviso desaparece. Hecho en Windows y en Linux |
| 5-F | `rejects_corrupt_backup`: archivo alterado, cortado, vacío, que no es una base de datos y sin un fichaje. En todos, los datos actuales no cambian |
| 5-G | 83.520 fichajes (4 años, 20 personas), base de datos de 168 MB: 2,9 s, con el código optimizado, en el PC de desarrollo |
| 5-H | Un empleado exporta su registro anual en Linux. Registro ajeno, copia completa y restauración: `forbidden` |
| 5-I | El operador abrió los archivos de ejemplo (Excel, CSV y PDF) y confirmó que se ven bien (2026-12-23) |

Contraprueba: 16 reglas de copia, restauración y copia completa rotas a propósito, una a una, en una copia del código. A la primera, dos no hacían fallar ninguna prueba (borrar copias de otra instalación y el mensaje de una copia más reciente). Se reforzaron esas dos pruebas y ahora fallan las 16.
Fallos encontrados al probar la app y corregidos: el mensaje «Copia restaurada» no llegaba a verse, el aviso tardaba 10 s en irse tras elegir carpeta y, sin carpeta Documentos, el diálogo se abría en la raíz del disco.
G7: `bash packaging/linux/package.sh` termina con 0 sobre `03a0194`: 256 pruebas en cada sistema, `.deb` de 6,7 MB y los recorridos correctos a los dos tamaños.
Memoria en Ubuntu sin tarjeta gráfica: 279-321 MB a 1366x768 y 317-422 MB a 1920x1080. El límite de la fase 7 es 300 MB y se mide en el PC real.
No comprobado: el PC real con Mint, un disco USB de verdad, un corte de luz durante una copia y 5-G en ese PC.

Revisión independiente (`senior-advisor`, 2026-12-23): sin fallos críticos, dos importantes y tres menores, todos corregidos:

- Se podía abrir la app dos veces; tras restaurar en una ventana, lo fichado en la otra se perdía. Ahora los datos se reservan para una sola ventana.
- Unos datos dañados que aún se abren no se podían restaurar. Ahora se guardan tal cual y se restaura.
- Con el reloj atrasado se podía borrar la copia recién hecha.
- No se podía restaurar desde un archivo de solo lectura.
- Faltaba la prueba de un fallo al sustituir el archivo. Ya lo resolvía bien.

Las cuatro primeras tienen una prueba que fallaba antes del arreglo. Después, sobre `60d3085`, `check.sh` pasa con 261 pruebas y `package.sh` termina con 0: en Linux son 260, porque la del fallo al sustituir el archivo solo existe en Windows. El `.deb` de la versión 0.1.0 sale de ese commit. El recorrido de Windows no se repitió tras estos arreglos.

### Decisiones tomadas en la fase 5

El diseño no las concretaba. El operador puede cambiarlas.

| Decisión | Motivo | Coste si no es lo que se quiere |
| --- | --- | --- |
| Solo se restaura sin sesión si los datos están dañados, faltan o aún no se han creado. El PIN se comprueba con la copia | Sin datos no hay con qué identificarse | En ese modo no se cuentan los PIN erróneos |
| Con una app antigua o un disco sin permisos no se ofrece restaurar | Los datos siguen ahí | Hay que instalar la versión nueva o arreglar los permisos |
| Cada copia lleva su propio resumen y el nombre de su instalación | Se puede verificar sola, y dos instalaciones no se borran las copias | Ninguno |
| La segunda carpeta no puede estar junto a los datos ni se crea si falta | Con el USB desconectado, la copia acabaría en el mismo disco | Ninguno |
| El aviso sale también si no se ha elegido segunda carpeta | Sin ella, una avería del PC lo pierde todo | Aviso permanente hasta elegirla |
| Los totales cuentan solo jornadas cerradas | Una abierta no tiene total | Sus pausas no suman |
| La salida de una noche del 31 de diciembre queda en el año de su jornada | Así cuadra con las horas de ese día | Ninguno |
| El registro anual sale en PDF y Excel, y los informes también en CSV | El CSV es para tratar datos | Añadir un botón |

### Fase 6 · 2026-12-23 · 4a04162
Cómo se probó: desde un clon nuevo. En Windows, la app compilada con otro identificador y datos aparte, manejada con ratón y teclado simulados y con los diálogos reales del sistema. En Linux, el `.deb` instalado en Ubuntu 24.04 (`packaging/linux/smoke.sh`).

| Criterio | Resultado |
| --- | --- |
| 6-A | En el clon, `pnpm install --frozen-lockfile`, `pnpm build` y `cargo build --locked` terminan con 0. `check.sh`: 261 pruebas. G7, abajo |
| 6-B | Cero resultados para las cinco palabras en `src/`, `src-tauri/src/`, `public/` y `package.json` |
| 6-C | Un guion comprobó cada ruta y enlace de `AGENTS.md`, `CLAUDE.md`, `README.md` y `docs/README.md`. Lo que no existe en el repositorio son rutas de pantalla, carpetas de datos o `pnpm-workspace.yaml`, que se cita como archivo que habría que crear |
| 6-D | Recorrido completo en Linux, con red disponible y `strace` en los 18 arranques de la app y sus procesos de WebKitGTK: ningún socket de internet. WebKitGTK abre dos `AF_NETLINK` por arranque, que solo preguntan al núcleo por el estado de la red. Contraprueba: la misma traza sí muestra una conexión hecha a propósito |
| 6-E | `pnpm audit`: ninguna vulnerabilidad. Los 433 paquetes de `Cargo.lock`, consultados en la base de datos OSV: ninguna vulnerabilidad. Dos avisos de paquetes sin mantenimiento: `chrono` (RUSTSEC-2026-0543) y `chrono-tz` (RUSTSEC-2026-0555). No se ha usado `cargo audit`, porque instalarlo requiere permiso |
| 6-F | 3-B: 3 h 44 min en la confirmación, el panel, el historial y las estadísticas. 4-D: 2 días aprobados, 20 disponibles y marcados en los dos calendarios. 4-E: de 3 h 44 min a 2 h, valor anterior en auditoría y fichajes originales iguales. 5-D: mismas filas, salvo una más en auditoría, misma última huella y se puede fichar. En Windows; en Linux, los mismos ciclos dentro del recorrido |
| 6-G | Los tres trabajos del CI (`check`, `rust` y `package`) pasan en GitHub sobre `380ded4`, con el `.deb` como descarga: [ejecución 51318407757](https://github.com/n3brrr/control-horario/actions/runs/51318407757). El PR 34 se fusionó en `dev` el 2026-12-23 |

G7: `bash packaging/linux/package.sh` termina con 0 desde el clon: 261 pruebas en Windows y 260 en Linux, `.deb` de 6,7 MB y los recorridos correctos a 1366x768 y 1920x1080.
Memoria en Ubuntu sin tarjeta gráfica: 277-317 MB a 1366x768 y 316-422 MB a 1920x1080, como en la fase 5.
Requisito de 6.1: `web-final` compila desde un clon limpio.
No comprobado: el PC real con Mint.

### Decisiones tomadas en la fase 6

| Decisión | Motivo | Coste si no es lo que se quiere |
| --- | --- | --- |
| Quitar el paquete `shadcn` y copiar en `src/shadcn-variants.css` lo que se usaba de su CSS | Es una herramienta de línea de comandos y traía muchas dependencias que la app no usa | Un componente nuevo puede necesitar más CSS |
| Borrar seis componentes de `src/components/ui/` que nadie importaba | Obligaban a mantener tres paquetes | Recuperarlos de Git |
| Quitar todas las sustituciones de versiones y `pnpm-workspace.yaml` | Sin ellas ya se instalan versiones corregidas | Volver a crear el archivo |
| Conservar `chrono` y `chrono-tz` | No tienen fallos conocidos y calculan todas las horas; cambiarlos es un riesgo mayor | Migrar a `jiff` más adelante |

### Fase 7 · 2026-12-23 · 73bdc64
Cómo se probó: el `.deb` instalado en Ubuntu 24.04 sin Rust ni Node y con la red cortada, manejado con el teclado. Las medidas, con 83.440 fichajes (4 años, 20 personas, 205 MB), en un contenedor sin tarjeta gráfica del PC de desarrollo. La fase queda `Bloqueada`.

| Criterio | Resultado |
| --- | --- |
| 7-A | G1: `check.sh` pasa con 264 pruebas. G7, abajo. G6: los commits llegan a `dev` con el PR de `feat/desktop-phase-7`. Se marca al cerrar la fase |
| 7-B | `smoke.sh` pasa entero a 1366x768 y 1920x1080. `update.sh` instala con `apt` sin red cuando WebKitGTK ya está |
| 7-C | `update.sh`: de la 0.1.0 descargada del CI a la 0.2.0, desinstalar con `purge` y reinstalar. El volcado de la base de datos es idéntico en cada paso y después se puede fichar |
| 7-D | `this-pc.sh`: abrirla otra vez termina con 0 y queda un proceso y una ventana. En Windows lo probó el operador el 2026-12-23 con el ejecutable compilado de `58ff1e4`, junto con fichar, «Este PC» y el cierre con PIN: todo correcto |
| 7-E | **Pendiente en el PC real.** En el contenedor se cumplen los umbrales medidos, abajo |
| 7-F | **Pendiente en el PC real.** Comprobado: la casilla crea el archivo de arranque, y su orden abre la app a pantalla completa |
| 7-G a 7-J | **Pendientes.** Los hace el operador con la lista de `docs/guia-instalacion.md` |

| Medida | Límite | 1366x768 | 1920x1080 |
| --- | --- | --- | --- |
| Arranque hasta el primer dibujo, no en frío | 3 s | 1,0 s | 0,5 s |
| Guardar un fichaje en Rust, sin contar la pantalla | 200 ms | 1,6 ms | 2,0 ms |
| Comprobar un PIN | 500 ms | 9,9 ms | 10,4 ms |
| Registro anual | 1 s | 27 ms | 30 ms |
| Informe de un mes | 1 s | 0,3 ms | 0,3 ms |
| Memoria en reposo | 300 MB | 252 MB | 260 MB |
| Procesador en reposo, durante 40 s y no 5 min | 1 % | 0,17 % | 0,23 % |
| Ejecutable | 25 MB | 13,5 MB | 13,5 MB |

Antes de optimizar, el reposo a 1366x768 gastaba un 9,1 % de procesador y 404 MB.
G7: `bash packaging/linux/package.sh` termina bien: 264 pruebas en Windows y 263 en Linux, `.deb` de 6,3 MB (versión 0.2.0) y todos los recorridos correctos.
Fallo encontrado al probar y corregido: si un atajo del escritorio quitaba la pantalla completa, no volvía.
Dependencias: `pnpm audit` no encuentra nada. En la base de datos OSV, los 473 paquetes de `Cargo.lock` no tienen vulnerabilidades. A los dos avisos de la fase 6 se suman tres de paquetes sin mantenimiento por separado, porque ahora forman parte de `zbus` 6: `zbus_names` (RUSTSEC-2026-0371), `zvariant` (RUSTSEC-2026-0370) y `zvariant_derive` (RUSTSEC-2026-0372). Los trae el plugin de ventana única.
No comprobado: el escritorio Cinnamon y todo lo que depende del PC real.

### Decisiones tomadas en la fase 7

| Decisión | Motivo | Coste si no es lo que se quiere |
| --- | --- | --- |
| La hora grande de la pantalla de fichar no enseña los segundos | Redibujarla cada segundo pasaba del 1 % de procesador | Volver a ponerlos y aceptar ese gasto |
| Desactivar la composición 3D de WebKitGTK | Sin tarjeta gráfica gastaba unos 150 MB y casi todo el procesador en reposo | Definir `WEBKIT_DISABLE_COMPOSITING_MODE` antes de abrir la app |
| No hay un modo de ventana: para salir de la pantalla completa se cierra la app con el PIN | Es lo que pide el diseño con menos botones | Añadir un botón |
| El arranque automático no va en las copias, pero cada cambio se audita | Es un ajuste del PC, no de la empresa | Activarlo de nuevo en un PC nuevo |
| Si se desactiva desde los ajustes de Mint, la app lo sigue mostrando activado | El plugin solo mira si existe el archivo. La guía lo avisa | Leer el contenido del archivo |
| La versión pasa a 0.2.0 | La 1.0.0 se reserva para cuando se acepte la entrega | Ninguno |

## Cambios de criterio aprobados por el operador

- **2026-12-22, Linux Mint 22.** El operador indicó que el PC de destino usa Linux Mint, pidió adaptar el diseño a Mint 22 con paquete instalador y seguir desarrollando en Windows, porque ese PC no está disponible. Cambia la plataforma de 3-I, 6-D, 7-B y los umbrales de la fase 7, y se añaden 1-I y la regla G7: compilar para Mint al final de cada fase, si las pruebas estrictas están en verde. Ningún criterio desaparece. Las evidencias anteriores a esta fecha se tomaron en Windows.

## Fallos menores aceptados

Fase 5, aceptados por el operador el 2026-12-23. Siguen sin corregir:

- Los PDF muestran `?` en letras que no son de Europa occidental, como las polacas o chinas. Excel y CSV las conservan.
- Al restaurar sin datos utilizables, los PIN erróneos no se cuentan ni bloquean.
- El tamaño de las copias crece con los datos: unos 168 MB cada una con 4 años y 20 personas.

Fase 4, aceptados por el operador el 2026-12-22. Siguen sin corregir:

- «Planificado vs real» marca «Ausente» a quien tiene un turno publicado y también una ausencia aprobada ese día. Corregido en la 0.3.0.
- Se puede registrar una compensación mayor que el saldo de horas extra, y el saldo queda negativo. La web hacía lo mismo.
- Si una corrección añade minutos de pausa, el panel muestra el total correcto, pero la lista «Pausas de hoy» sigue vacía.

## Comprobaciones previas

- 2026-12-22, commit `fa0dcf8` más cambios de configuración sin commit: `pnpm run build` y `pnpm run lint` terminan con código 0.
- 2026-12-22: Rust instalado (cargo 1.100.1, `x86_64-pc-windows-msvc`); un programa mínimo compila, enlaza y se ejecuta.
