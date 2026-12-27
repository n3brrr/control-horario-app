# Seguridad

Lo peor que puede pasar: que se pierdan o se alteren registros de jornada sin que nadie se entere, o que una persona vea o cambie los datos de otra.

Las reglas (R1-R39) y sus motivos están en el [diseño](specs/2026-12-22-escritorio-local-design.md). Aquí está contra quién protegen y qué lo prueba.

## Qué se protege

| Qué | Dónde está | Si se filtra o se cambia |
| --- | --- | --- |
| Fichajes, jornadas y auditoría | `control-horario.db`, en la carpeta de datos del usuario de Mint | Se pierde el registro que hay que conservar 4 años |
| Datos del personal (nombre, ausencias, horas) | La misma base de datos, las copias y los archivos exportados | Se exponen datos personales |
| PIN y código de recuperación | Solo su huella Argon2id, en la base de datos y las copias | Alguien puede fichar o administrar en nombre de otro |
| Copias | `copias/`, junto a los datos, y la segunda carpeta | Contienen todo lo anterior |

## Quién podría hacer daño

- **Un empleado en el PC compartido:** puede probar PIN de otros, encontrar una sesión abierta, repetir una acción o abrir la app dos veces. No puede usar `sudo` ni cambiar la hora si el PC se prepara como dice la [guía](guia-instalacion.md).
- **Un administrador:** puede corregir jornadas, siempre con motivo y rastro. No puede borrar fichajes ni auditoría desde la app.
- **Alguien con una copia o con acceso total al PC:** puede leer los datos y rehacer la cadena de huellas entera. La app no lo impide.

## Defensas

Los archivos están en `src-tauri/`.

| Amenaza | Defensa | Prueba |
| --- | --- | --- |
| Ver o cambiar datos de otra persona | Cada comando declara su acceso y el actor sale de la sesión (`src/commands/mod.rs`) | `tests/permissions.rs`, `src/commands/tests.rs` |
| Adivinar un PIN en la app | Cinco fallos bloquean 5 minutos, también tras reiniciar o atrasar el reloj (`src/domain/auth.rs`) | `src/domain/auth_tests.rs` |
| Usar una sesión olvidada | Caduca por inactividad y con el PC suspendido (`src/session.rs`) | `src/session_tests.rs` |
| Falsear la hora | La pone Rust; si el reloj va hacia atrás, el fichaje se marca (`src/clock.rs`, `src/domain/punch.rs`) | `src/domain/punch_tests.rs` |
| Alterar o borrar registros | Triggers en la base de datos y huellas encadenadas (`src/db/migrations/`, `src/domain/chain.rs`) | `src/db/tests.rs`, `src/domain/chain_tests.rs` |
| Perder datos por un corte o un disco roto | SQLite con `synchronous=FULL` y copias verificadas (`src/db/mod.rs`, `src/backup.rs`, `src/restore.rs`) | `tests/crash.rs`, `src/backup_tests.rs`, `src/restore_tests.rs` |
| Dejar un PIN en el registro o la auditoría | Se ocultan los valores secretos (`src/domain/audit.rs`, `src/error.rs`) | `tests/privacy.rs` |
| Fórmulas en un CSV o Excel exportado | Los textos se neutralizan (`src/export/`) | `src/export/tests.rs` |
| Escribir archivos en cualquier sitio | La ruta sale de un diálogo que abre Rust (`src/export/save.rs`) | `src/commands/tests.rs`, solo en parte |
| Sacar datos por la red desde la interfaz | Política de contenido y permisos mínimos (`tauri.conf.json`, `capabilities/`) | Ninguna automática |

## Riesgos aceptados

Los límites conocidos y su mitigación están en el apartado 7 del [diseño](specs/2026-12-22-escritorio-local-design.md). Los que más afectan a una revisión:

- Un PIN de 4 dígitos se puede adivinar fuera de la app si alguien copia el archivo. Por eso el disco va cifrado.
- Adelantar el reloj del sistema acorta un bloqueo de PIN y permite fichar con una hora futura.
- Las copias y las exportaciones no van cifradas: hay que guardarlas en un lugar protegido.
- El paquete `.deb` no va firmado.

## Nunca

- Escribir un PIN, su huella o el código de recuperación en un registro, una auditoría, un error o una exportación legible.
- Aceptar de la interfaz la hora, la persona que actúa en un comando de empleado o la ruta de un archivo.
- Usar datos reales en pruebas, capturas o PR.
- Impedir fichar por un fallo de copia o por un aviso.
