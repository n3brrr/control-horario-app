# Fase 7. Entrega

**Resultado:** la app está instalada y funcionando en el PC donde se ficha.

## Tareas

### 7.1 Comportamiento de escritorio
- **Archivos:** `src-tauri/tauri.conf.json`, `src-tauri/src/lib.rs`.
- **Hacer:** pantalla completa, una sola instancia, arranque al iniciar sesión en Mint activable por el administrador, icono y versión visible.

### 7.2 Rendimiento
- **Archivos:** `src-tauri/Cargo.toml`, `src-tauri/examples/seed.rs`, `src/App.tsx`.
- **Hacer:** perfil de producción con `lto`, `codegen-units = 1` y `strip`; carga diferida de pantallas; generador de datos con 20 empleados y 4 años; medir y optimizar **solo** lo que incumpla un umbral. El generador nunca escribe en la base de datos real.

### 7.3 Instalador
- **Archivos:** `src-tauri/tauri.conf.json`, `packaging/linux/`.
- **Hacer:** paquete `.deb` definitivo para Mint 22, con icono y entrada en el menú. Desinstalar no borra los datos.

### 7.4 Guía de uso
- **Archivos:** `docs/guia-instalacion.md`.
- **Hacer:** instalar, crear el usuario de Mint sin `sudo` con inicio de sesión automático, comprobar la hora automática, actualizar, copiar, restaurar y recuperar al administrador. Lista de comprobación para el PC real.

### 7.5 Prueba en el PC real
- **Quién:** el operador, con la guía de 7.4.

## Umbrales

Son **estimaciones iniciales**. Se miden con 20 empleados y 4 años de datos, en el PC de destino, con la mediana de 5 mediciones. Si uno no se alcanza, se optimiza; si aun así no llega, decide el operador con las cifras delante.

| Medida | Límite |
| --- | --- |
| Arranque en frío hasta poder teclear | 3 s |
| Fichar, desde la pulsación hasta la confirmación | 200 ms |
| Comprobar un PIN | 500 ms |
| Abrir el registro anual o un informe de un mes | 1 s |
| Memoria en reposo, sumando WebKitGTK | 300 MB |
| CPU en reposo durante 5 min | 1 % |
| Ejecutable, sin WebKitGTK | 25 MB |

## La fase 7 está finalizada solo si

- [ ] **7-A [A]** Se cumplen G1 a G7.
- [x] **7-B [M]** El `.deb` se instala en un Ubuntu 24.04 sin Rust ni Node, y la app funciona sin internet. Si el sistema ya tiene WebKitGTK 4.1, la instalación tampoco necesita internet.
- [x] **7-C [M]** Instalar una versión nueva encima conserva todos los datos. Desinstalar y volver a instalar, también.
- [x] **7-D [M]** Abrir la app dos veces deja una sola ventana.
- [ ] **7-E [O]** Se cumplen los umbrales, o el operador acepta por escrito cada excepción.
- [ ] **7-F [O]** Al encender el PC, la app aparece lista para fichar sin tocar nada más.
- [ ] **7-G [O]** Con datos de prueba, se corta la corriente justo después de confirmar un fichaje. Al volver, el fichaje está y la verificación del registro es correcta.
- [ ] **7-H [O]** Se hace una copia en la segunda carpeta real y se restaura desde ella.
- [ ] **7-I [O]** Prueba piloto: 5 días laborables con al menos 2 personas, sin fichajes perdidos, duplicados ni con minutos erróneos frente a un apunte manual. Un fallo de este tipo reinicia los 5 días.
- [ ] **7-J [O]** El operador guarda el código de recuperación fuera del PC y acepta la entrega.

## El proyecto está finalizado solo si

- Las siete fases están `Finalizada` a la vez y sobre la misma versión.
- Los datos de prueba y del piloto se han retirado, o el operador ha decidido conservarlos.
- `docs/README.md` marca este plan como implementado.
