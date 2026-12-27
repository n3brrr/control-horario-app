# Plan: cierre mensual y avisos (0.3.0)

Continúa el [plan de escritorio local](../2026-12-22-escritorio-local/README.md) y usa sus mismas reglas de cierre (G1-G7).

**Origen:** el 2026-12-23 el operador dio por terminado el plan anterior y pidió buscar qué ofrece la competencia, hacer un plan, pasarlo a un revisor senior y empezar si lo aprobaba. El revisor lo aprobó con cambios, ya incluidos aquí. La fase 7 sigue `Bloqueada` por las pruebas en el PC real (7-E a 7-J): empezar la 8 antes de cerrarla es una excepción pedida por el operador.

| Fase | Resultado | Estado |
| --- | --- | --- |
| 8. Cierre mensual | Cada persona revisa el resumen de su mes y queda registrado | Finalizada |
| 9. Avisos y límites | El administrador ve en un sitio lo que requiere atención | Finalizada |

## Por qué estas dos

- [Sesame](https://help.sesamehr.com/es_ES/lopd-y-ley-de-control-horario/es-posible-que-los-empleados-validen-los-fichajes) deja que el empleado valide sus fichajes por periodos. El [Estatuto de los Trabajadores](https://www.boe.es/buscar/act.php?id=BOE-A-2015-11430) pide totalizar cada mes la jornada a tiempo parcial (12.4.c) y dar copia del resumen de horas (35.5).
- [Ikelma](https://ikelma.com/funcionalidades/control-horario) avisa de incidencias al administrador.
- El Estatuto fija 12 h entre jornadas y 9 h diarias salvo pacto (34.3), y 80 h extra al año (35.2).
- El real decreto de registro digital [seguía sin aprobar el 24-11-2026](https://registrorario.es/blog/fichaje-digital-obligatorio-real-decreto.html): no se programa nada para él.

## Criterios

### Fase 8
- [x] **8-A** Se cumplen G1 a G7.
- [x] **8-B** Las reglas R31 a R35 del diseño tienen una prueba cada una.
- [x] **8-C** Los datos de la 0.2.0 se actualizan sin perder filas.
- [x] **8-D** Nadie ve ni revisa el mes de otra persona (matriz de permisos).
- [x] **8-E** Recorrido con la app instalada: aviso al fichar, no conforme, respuesta y PDF.

### Fase 9
- [x] **9-A** Se cumplen G1 a G7.
- [x] **9-B** Las reglas R36 a R39 tienen una prueba cada una.
- [x] **9-C** Los avisos se refrescan sin renovar la sesión.
- [x] **9-D** El reposo sigue por debajo de 300 MB y del 1 % de procesador.

## Evidencias

23-12-2026, sobre el commit `58ad51b`. El PR 38 llevó las dos fases a `dev` ese mismo día (`0cacdd2`). La evidencia está en [evidencias.md](evidencias.md).

## Fuera de este plan

- Impedir compensar más horas que el saldo: impediría adelantar descansos.
- Comunicados, plantillas de turnos y foto al fichar.
- La revisión en la app no es una firma electrónica cualificada. El PDF para firmar sigue disponible.
