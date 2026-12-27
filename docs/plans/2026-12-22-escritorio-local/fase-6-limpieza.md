# Fase 6. Limpieza

**Resultado:** el repositorio contiene solo la app de escritorio y su documentación dice la verdad.

## Tareas

### 6.1 Eliminar lo antiguo
- **Requisito previo:** existe la etiqueta `web-final` y apunta a un commit donde la web compila.
- **Eliminar:** `src/lib/supabase.ts`, `src/lib/database.types.ts`, `database/setup.sql`, `public/sw.js`, `public/manifest.webmanifest`, `.env.example`, y el registro del service worker en `src/main.tsx`.
- **No tocar:** el archivo `.env` local del operador ni el proyecto de Supabase. Se le avisa para que decida él.

La cola sin conexión, su aviso y el modo kiosco por dispositivo se eliminaron en la fase 3.

### 6.2 Dependencias
- **Archivos:** `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `src-tauri/Cargo.toml`.
- **Hacer:** quitar `@supabase/supabase-js` y todo lo que no se importe; revisar si las sustituciones de `pnpm-workspace.yaml` siguen haciendo falta; ejecutar `pnpm audit` y `cargo audit` (instalar este último requiere permiso).

### 6.3 Documentación
- **Archivos:** `AGENTS.md`, `CLAUDE.md`, `README.md`, `docs/README.md`.
- **Hacer:** una sola ubicación por regla; quitar Supabase, tablet, PWA y Vercel; explicar instalación, copias, restauración y recuperación del administrador. `README.md` y `AGENTS.md` deben describir el mismo flujo de ramas.

### 6.4 Integración continua
- **Archivos:** `.github/workflows/ci.yml`, `.github/dependabot.yml`.
- **Hacer:** Ubuntu 24.04 con los comandos de G1 repartidos en trabajos paralelos y el `.deb` como archivo descargable; permisos de solo lectura; ecosistema `cargo` en Dependabot.

## La fase 6 está finalizada solo si

- [x] **6-A [A]** Se cumplen G1 a G7 partiendo de un clon nuevo, con `pnpm install --frozen-lockfile` y `cargo build --locked`.
- [x] **6-B [A]** Buscar `supabase`, `PIN_PADDING`, `offline-queue`, `serviceWorker` y `VITE_` en `src/`, `src-tauri/src/`, `public/` y `package.json` devuelve cero resultados.
- [x] **6-C [A]** Todas las rutas y comandos citados en `AGENTS.md`, `CLAUDE.md` y `README.md` existen.
- [x] **6-D [M]** Al usar la app durante un recorrido completo, su proceso y los de WebKitGTK no abren conexiones originadas por la app. Si WebKitGTK abre alguna propia, se identifica y se anota.
- [x] **6-E [A]** No quedan vulnerabilidades altas o críticas en dependencias que se distribuyen. Cualquier excepción la acepta el operador.
- [x] **6-F [M]** Se repiten 3-B, 4-D, 4-E y 5-D con el mismo resultado.
- [x] **6-G [O]** El CI pasa en GitHub. Requiere que el operador autorice el push; hasta entonces la fase queda `Bloqueada`.
