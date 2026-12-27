# Evidencias de las fases 8 y 9

Todo del 23-12-2026, sobre el commit `58ad51b`, en contenedores limpios de Ubuntu 24.04. No sustituye a la prueba en el PC real.

| Criterio | Comando o pasos | Resultado |
| --- | --- | --- |
| G1, G2 | `bash .claude/hooks/check.sh` | Compilación, lint y Rust en verde: 306 pruebas principales y 6 más. Ninguna desactivada |
| G6 | PR 38, fusionado en `dev` (`0cacdd2`) | `dev` tiene los mismos archivos que la rama probada. En GitHub Actions pasan `check`, `rust` y `package` |
| G7 | `bash packaging/linux/package.sh` | Termina sin fallos: 134 comprobaciones y `Control Horario_0.3.0_amd64.deb` |
| 8-B, 9-B | `cargo test` | `months_tests.rs` (R31-R34) y `alerts_tests.rs` (R36-R39). R35 se comprueba en `months.sh`: se ficha con un mes por revisar |
| 8-C | `update.sh` con el `.deb` 0.2.0 de GitHub Actions | De 0.2.0 a 0.3.0, todas las filas de todas las tablas son iguales y se puede fichar |
| 8-D | `src-tauri/tests/permissions.rs` | Cada comando nuevo está en la matriz y responde según quién llama |
| 8-E | `months.sh` | Aviso al fichar, PDF, no conforme, respuesta y conforme. Capturas revisadas |
| 9-C | `watching_the_team_does_not_renew_the_session` | Los avisos no alargan la sesión |
| 9-D | `medir.sh`, con 20 personas y 83.440 fichajes | 253 MB y 0,20 % de procesador en reposo. Los avisos tardan 0,3 ms |

## Revisión

Un revisor independiente encontró nueve fallos. El más grave: un cambio en el mes borraba un «No conforme» sin responder. Los nueve están corregidos en `84f761d`; los de reglas tienen prueba y los de pantalla se han comprobado solo leyendo el código.

## Sin comprobar

- El PC real con Linux Mint 22.
- La 0.3.0 en Windows.
- Restaurar desde la app una copia hecha con la 0.2.0. Solo hay prueba automática de la migración.
