# Diseño: Control Horario como app de escritorio local

Fecha: 2026-12-22. Estado: **aprobado por el operador el 2026-12-22** y adaptado ese mismo día a Linux Mint 22, a petición suya. Ampliado el 2026-12-23 con el cierre mensual y los avisos (5.8).

Origen de cada decisión: **[O]** la pidió el operador; **[P]** es una propuesta que se da por buena si no se corrige.

## 1. Intención

Todo el personal ficha en **un único PC fijo con Linux Mint 22** [O]. Los datos están **solo en local** [O], se exportan con facilidad [O] y la app consume lo menos posible, usando Rust donde aporte [O]. No hace falta acceso desde otros dispositivos por ahora [O]. No hay datos reales que migrar desde Supabase [O].

### Objetivos
- Fichar, gestionar y exportar sin conexión a internet.
- No perder ni duplicar un fichaje, tampoco ante un corte de luz.
- Conservar el registro de jornada 4 años (RD 8/2019) y poder entregarlo.

### Fuera de alcance
- Acceso por red, móvil o nube; sincronización entre equipos.
- Nóminas, biometría, geolocalización, lector NFC.
- Actualizaciones automáticas: se instala una versión nueva encima.

### Lo que haría fracasar el proyecto aunque «funcione»
- Que una actualización o un disco roto borre los registros.
- Que un empleado pueda ver o cambiar datos de otro.
- Que falle una copia o un fichaje sin que nadie se entere.

## 2. Enfoques valorados

| Enfoque | A favor | En contra | Resultado |
| --- | --- | --- | --- |
| **A. React para pantallas, comandos tipados en Rust, SQLite** | Reutiliza la interfaz; permisos y reglas en un solo sitio, con pruebas | Hay que rehacer el acceso a datos de 32 archivos | **Elegido** |
| B. SQL desde React con un plugin | Menos Rust | Cualquier pantalla podría saltarse los permisos | Descartado |
| C. Interfaz también en Rust | Menor consumo | Se tira toda la interfaz actual | Descartado |

## 3. Arquitectura

```
React (pantallas) ──invoke──> commands/ ──> domain/ ──> SQLite (WAL)
                              sesión y rol   reglas      + copias verificadas
```

- **`src-tauri/src/domain/`**: reglas de negocio. Reciben la conexión, el actor y la hora; no conocen Tauri. Aquí están casi todas las pruebas.
- **`src-tauri/src/commands/`**: capa fina. Exige sesión y rol, y llama al dominio.
- **`src-tauri/src/db/`**: conexión y migraciones numeradas.
- **`src/lib/api.ts`**: único archivo de React que llama a `invoke`. Los tipos se generan desde Rust con `ts-rs`.
- React no accede a SQL, al sistema de archivos ni a la red.

Versiones de partida (consultadas el 2026-12-22): `tauri` 2.13.1, `tauri-build` 2.8.1, plugins `single-instance` 2.5.5, `autostart` 2.7.0 y `dialog` 2.9.0, `rusqlite` 0.43.0 (la 0.44 no es compatible con `rusqlite_migration` 2.9), `rusqlite_migration` 2.9.0, `argon2` 0.6.0, `chrono` 0.4.46, `chrono-tz` 0.10.4, `sha2` 0.11.3, `rust_xlsxwriter` 0.107.0, `csv` 1.4.0, `ts-rs` 12.0.1. No se usa la alfa de Tauri 3. Si dos versiones no son compatibles entre sí, se baja a la estable compatible más reciente y se anota.

### Plataforma

- **Destino:** Linux Mint 22, de 64 bits (`amd64`), con base Ubuntu 24.04. Se instala con un paquete `.deb` [O].
- **Desarrollo:** Windows [O]. La app también abre en Windows, pero solo para desarrollar; no se entrega un instalador de Windows.
- `bash packaging/linux/package.sh` compila, prueba y empaqueta dentro de Docker con Ubuntu 24.04. No instala nada en el equipo de desarrollo, aparte de las imágenes de Docker.
- Motor de pantalla: WebKitGTK 4.1 en Mint y WebView2 en desarrollo. No son iguales, así que lo visual se comprueba también en Linux.
- El PC real no está disponible durante el desarrollo [O]. Lo que solo se puede ver allí queda para la fase 7 y para los comentarios del operador.

## 4. Datos

- Base de datos: `~/.local/share/es.controlhorario.app/control-horario.db`, dentro del usuario de Mint que ejecuta la app [P]. En desarrollo, `%LOCALAPPDATA%\es.controlhorario.app\`.
- `journal_mode=WAL`, `synchronous=FULL`, `foreign_keys=ON`. `FULL` es más lento que `NORMAL`, pero un fichaje confirmado sobrevive a un corte de luz.
- Instantes en UTC (texto ISO 8601 con milisegundos). Fechas de jornada `YYYY-MM-DD` calculadas en `Europe/Madrid`. Identificadores UUID v4.
- Las migraciones solo avanzan, nunca borran registros, y hacen una copia antes de aplicarse.

Tablas: `profiles`, `clock_entries`, `breaks`, `punch_events`, `holidays`, `correction_requests`, `overtime_records`, `shifts`, `audit_logs`, `settings` y, desde la 0.3.0, `month_reviews`. Mantienen los campos de `database/setup.sql`, con estos cambios:

- `profiles`: sin `email`; se añaden `pin_hash`, `active`, `failed_attempts` y `locked_until`. El código 01-99 es único **entre usuarios activos**.
- `punch_events` y `audit_logs`: se añaden `seq`, `prev_hash` y `hash`. `punch_events` añade también `clock_suspect`.
- `source` pasa a ser `kiosk`, `app` o `admin`. Desaparece `offline`.

La base de datos rechaza con triggers: UPDATE y DELETE en `punch_events`, `audit_logs` y `month_reviews`; DELETE en `clock_entries`, `breaks` y `profiles`.

## 5. Reglas

### 5.1 Fichaje (se conservan)
- **R1.** Una jornada por persona y fecha, y nunca dos jornadas abiertas a la vez. Nadie trabaja a turno partido: la comida es una pausa [O].
- **R2.** Transiciones válidas: `in`, `break_start`, `break_end`, `out`. Salir en pausa cierra la pausa.
- **R3.** La jornada pertenece a la fecha de entrada en Madrid, aunque cruce medianoche.
- **R4.** Minutos netos = bruto menos pausas, calculado sobre UTC, redondeado al minuto y nunca negativo.
- **R5.** Un mismo `client_id` se aplica una sola vez.
- **R6.** Los fichajes no se borran. Toda corrección exige motivo y queda auditada con el valor anterior y el nuevo.

### 5.2 Hora y manipulación (nuevas)
- **R7.** La hora la pone Rust. La interfaz no puede enviarla.
- **R8.** Si la hora es anterior al último evento guardado, el fichaje **se guarda** con `clock_suspect` y el administrador ve un aviso.
- **R9.** Cada fila de `punch_events` y `audit_logs` incluye la huella SHA-256 de la anterior. La verificación indica la primera fila alterada. Esto ayuda a detectar cambios; no impide que alguien con acceso total al PC rehaga toda la cadena. Por eso cada copia guarda también la última huella.

### 5.3 Acceso
- **R10.** Código 01-99 y PIN: 4 dígitos para empleados, 6 para administradores. PIN con Argon2id (m=19456, t=2, p=1) y sal propia.
- **R11.** Cinco fallos seguidos bloquean a ese usuario 5 minutos. El bloqueo sobrevive a un reinicio de la app y a que se atrase el reloj.
- **R12.** La sesión vive en la memoria de Rust. El actor sale siempre de la sesión, nunca de un parámetro.
- **R13.** Un empleado solo lee y solicita lo suyo. No puede cambiar su rol, jornada, código ni saldo. Esto corrige `profiles_update_own` de `setup.sql`, que no limita columnas.
- **R14.** Siempre queda al menos un administrador activo.
- **R15.** La baja desactiva y conserva los registros. No se permite con una jornada abierta.
- **R16.** En el primer arranque se crea el administrador y se muestra **una vez** un código de recuperación. Se enseña antes de guardar nada, así que cerrar la app a mitad no deja un código perdido. Al usarlo se genera otro, que también se enseña antes de guardar el cambio.

### 5.4 Pantallas y sesión [P]
- La app abre en la pantalla de fichaje, con dos entradas: **Fichar** y **Mi espacio**. Ambas piden código y PIN. La sesión de Fichar solo permite fichar, también a un administrador. Hoy el modo kiosco bloquea el resto de rutas, y con un solo PC eso impediría pedir vacaciones.
- La sesión se cierra a los 8 s de fichar, a los 60 s de inactividad en Fichar y a los 5 min en Mi espacio o Administración.
- La sesión también caduca con el PC suspendido. Los datos que se refrescan solos no la renuevan.
- Tras fichar entrada o salida en Mi espacio, la sesión se cierra.
- Cerrar la app o salir de pantalla completa exige PIN de administrador, salvo si aún no hay ninguno o si los datos no se pueden abrir. Bloquear el acceso al escritorio es tarea de Mint, no de la app.

### 5.5 Ausencias, correcciones, horas extra y turnos
- **R17.** Se conservan las reglas de `request_absence`, `review_absence`, `cancel_absence`, `check_absence_overlap` y `review_correction`: tipos por rol, máximo 60 días de diferencia entre inicio y fin, fines de semana y festivos, medios días, solapes, saldo por año y estados.
- **R18.** Las horas extra las aprueba o registra el administrador. Saldo = extras aprobadas menos compensaciones aprobadas. Solo se revisa una solicitud pendiente.
- **R19.** El empleado solo ve turnos publicados. Rust rechaza turnos solapados; hoy solo lo comprueba la pantalla.
- **R20.** Editar un fichaje no puede dejar un estado imposible. Hoy, reabrir una jornada cerrada la deja «en pausa» sin ninguna pausa abierta: pasará a `working`, y se rechazará si ya hay otra abierta.

### 5.6 Copias
- **R21.** Una copia al día con la API de copia de SQLite, en la carpeta local y en una segunda carpeta elegida por el administrador. Si la app sigue abierta al cambiar de día, también se hace.
- **R22.** Una copia es válida solo si pasa `integrity_check`, coincide el número de filas y coincide la última huella. Se escribe como temporal y se renombra al validarse.
- **R23.** Se conservan 30 copias diarias y la última de cada mes, sin borrar las mensuales.
- **R24.** Si falta la segunda carpeta o falla una copia, el administrador ve un aviso hasta que se resuelva. Fichar nunca se bloquea por ello.
- **R25.** Restaurar exige administrador, valida el archivo, guarda antes una copia del estado actual y queda auditado.

### 5.7 Exportación
- **R26.** Excel y CSV se generan en Rust; el PDF se genera con `pdf-lib`, cargado solo al usarlo, y lo guarda Rust.
- **R27.** Todo informe con varios empleados indica nombre y código en cada fila. El Excel actual no lo hace.
- **R28.** CSV con `;`, UTF-8 con BOM y comillas donde haga falta. Los textos que empiezan por `=`, `+`, `-`, `@`, tabulador o retorno se neutralizan para que Excel no los ejecute.
- **R29.** La copia completa crea una carpeta con la base de datos, un CSV por tabla y un manifiesto con filas y huellas. Los CSV no incluyen `pin_hash` ni el código de recuperación.
- **R30.** El registro anual lleva la huella SHA-256 completa. El actual solo muestra 16 caracteres.

### 5.8 Cierre mensual y avisos
Añadidas el 2026-12-23 para la 0.3.0 [P]. Motivos en su [plan](../plans/2026-12-23-cierre-y-avisos/README.md).

- **R31.** Cada persona puede marcar «Conforme» o «No conforme», con motivo, el resumen de un mes propio terminado y con jornadas. No se puede si queda una jornada abierta o una corrección u hora extra por revisar en ese mes.
- **R32.** La revisión guarda una huella de fechas, horas, pausas, totales, extras y compensaciones. Si algo de eso cambia, deja de valer y se vuelve a pedir. Cambiar otros datos, como el nombre de la empresa, no la afecta. Si la pantalla enseñaba un resumen antiguo, la revisión se rechaza.
- **R33.** Las revisiones solo se añaden y quedan auditadas. El administrador cierra un «No conforme» con una respuesta escrita; la disconformidad se conserva. Un cambio en el mes no la cierra: sigue avisando y se puede responder hasta que haya respuesta o la persona lo revise de nuevo.
- **R34.** De los meses nunca revisados, solo se reclaman los dos últimos terminados. Uno ya revisado que cambia se vuelve a pedir siempre. Quien está de baja no puede entrar, así que no se le reclama nada.
- **R35.** El aviso de revisar el mes nunca impide fichar.
- **R36.** El administrador ve juntas las solicitudes por revisar, las jornadas de más de 16 h sin cerrar, los turnos sin fichar y los meses no conformes. Se refresca sin renovar la sesión.
- **R37.** Un turno publicado de hoy o de ayer sin fichar avisa a los 15 minutos. Lo calla una ausencia aprobada que cubra el turno: de día completo, o de medio día si el turno cae en esa mitad (de mañana si acaba hasta las 15:00, de tarde si empieza desde las 14:00). En un turno de todo el día, media mañana libre retrasa el aviso hasta la mitad. Un festivo no lo calla: un turno publicado ese día es trabajo previsto.
- **R38.** Se avisa de menos de 12 h entre jornadas y de más de 9 h en un día durante 14 días, solo de quien está de alta. Son orientativos, porque el convenio puede fijar otros, y nunca bloquean un fichaje.
- **R39.** Se avisa al llegar al 80 % del tope anual de horas extra: 80 h, en proporción si la jornada semanal es menor de 40 h. No cuentan las compensadas con descanso en los cuatro meses siguientes.

## 6. Errores
- La pantalla muestra el motivo real en español. Los fallos internos se guardan en un registro local sin PIN ni huellas de PIN.
- Si la base de datos no abre o está dañada, la app **no crea otra vacía**: explica el problema y ofrece restaurar una copia. Tampoco la crea si falta el archivo pero quedan restos de uno anterior (`-wal`, `-journal` o una copia previa a una migración).

## 7. Límites conocidos
- WebKitGTK fija un mínimo de memoria que Rust no puede bajar. Los umbrales están en la fase 7.
- Un PIN de 4 dígitos se puede adivinar si alguien copia el archivo y lo ataca fuera de la app. Mitigación: usuario de Mint sin `sudo` y disco cifrado con LUKS. El operador confirma que el disco del PC ya está cifrado (2026-12-22).
- Adelantar el reloj del sistema acaba antes un bloqueo de PIN y permite fichar con una hora futura. Mitigación: usuario de Mint sin `sudo`, que no puede cambiar la hora, y sincronización automática de la hora.
- Las copias contienen datos personales: la segunda carpeta debe estar en un lugar protegido.
- El paquete no va firmado. Instalarlo o actualizarlo pide la contraseña de administrador de Mint.
- El paquete usa WebKitGTK del sistema, así que las actualizaciones de Mint también lo actualizan. En un Mint sin esa librería, instalar necesita internet una vez.
- La app facilita cumplir el registro de jornada, pero no sustituye una revisión legal.
