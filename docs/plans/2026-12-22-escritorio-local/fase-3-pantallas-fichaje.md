# Fase 3. Pantallas de fichaje

**Resultado:** una persona puede instalar desde cero, dar de alta empleados y fichar una jornada completa sin tocar Supabase.

## Tareas

### 3.1 Primer arranque
- **Archivos:** `src/pages/Setup.tsx`, `src/App.tsx`.
- **Hacer:** nombre y CIF de la empresa, primer administrador, PIN y código de recuperación. No se continúa hasta confirmar que el código se ha guardado. La carpeta de copias se añade en la fase 5.
- **Hecho cuando:** cerrar la app a mitad no deja una configuración incompleta ni un código de recuperación perdido.

### 3.2 Sesión en React
- **Archivos:** `src/stores/auth-store.ts`, `src/lib/pin.ts`, `src/pages/Login.tsx`, `src/components/layout/ProtectedRoute.tsx`.
- **Hacer:** usar los comandos de la fase 2; quitar `PIN_PADDING`; volver al inicio cuando Rust dé la sesión por caducada. En `Perfil.tsx`, cambiar el PIN pide también el actual. Pantalla para usar el código de recuperación, que ninguna fase incluía.

### 3.3 Pantalla de inicio y fichaje
- **Archivos:** `src/pages/Kiosk.tsx`, `src/components/kiosk/ExitKioskDialog.tsx`, `src/components/kiosk/KioskGate.tsx`, `src/components/admin/KioskSettings.tsx`, `src/components/layout/AppShell.tsx`, `src/lib/kiosk.ts`.
- **Hacer:** entradas «Fichar» y «Mi espacio»; teclado numérico físico y en pantalla; solo se muestran las acciones válidas; un `client_id` por pulsación. Eliminar `KioskGate`, `KioskSettings` y `kiosk.ts`. Salir exige PIN de administrador, también con Alt+F4.

### 3.4 Panel del empleado
- **Archivos:** `src/pages/Dashboard.tsx`, `src/hooks/use-clock.ts`, `src/lib/incidents.ts`, `src/components/clock/HoursProgress.tsx`, `src/components/clock/MonthlyHistory.tsx`, `src/pages/Estadisticas.tsx`, `src/pages/Perfil.tsx`.
- **Hacer:** cambiar la lectura de datos; quitar el aviso de conexión y la proyección de la cola. Las pantallas de las fases 4 y 5, y sus botones, salen del menú hasta que lean los datos locales.

### 3.5 Administración básica
- **Archivos:** `src/components/admin/UsersManager.tsx`, `SetPinDialog.tsx`, `WorkConfigDialog.tsx`, `TeamStatus.tsx`.
- **Hacer:** alta, baja y reactivación dentro de la app, en lugar del panel de Supabase; estado del equipo; avisos de reloj sospechoso (comando `clock_alerts`). El estado se refresca cada 15 s solo mientras la pantalla está visible, y ese refresco automático no renueva la sesión.

## La fase 3 está finalizada solo si

- [x] **3-A [A]** Se cumplen G1 a G7.
- [x] **3-B [M]** Recorrido completo desde una base de datos vacía y sin red: configurar, crear un empleado, fichar entrada, pausa, vuelta y salida, y ver los mismos minutos en el panel, el historial y las estadísticas.
- [x] **3-C [M]** Reiniciar la app con la jornada abierta y con una pausa abierta: el estado mostrado es el correcto en ambos casos.
- [x] **3-D [M]** Una doble pulsación rápida en «Entrada» crea un solo evento.
- [x] **3-E [M]** Cinco PIN erróneos muestran el bloqueo y el tiempo restante. Sigue bloqueado tras reiniciar y otro empleado puede fichar mientras tanto.
- [x] **3-F [M]** La sesión se cierra a los 8 s de fichar, a los 60 s sin actividad y a los 5 min en Mi espacio. Después no se ven datos de la persona anterior, tampoco con la tecla Atrás.
- [x] **3-G [M]** Alt+F4 y el cierre de la ventana piden PIN de administrador. Con PIN de empleado no se cierra.
- [x] **3-H [M]** Un empleado que escribe la ruta `/admin` no entra y no recibe datos.
- [x] **3-I [M]** Todo el fichaje se puede hacer solo con teclado y solo con ratón, a 1366x768 y 1920x1080, sin textos cortados, también en WebKitGTK.
- [x] **3-J [A]** Ningún archivo de esta fase importa `@/lib/supabase`, `offline-queue` ni `offline-projection`.
