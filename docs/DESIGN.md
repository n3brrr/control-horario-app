# Diseño de la interfaz

Fichar debe costar segundos a cualquiera, en un PC compartido y sin explicación. La administración puede tener más detalle, pero dice siempre qué pasa y dónde se resuelve.

Qué hace cada pantalla y cuándo se cierra la sesión está en el apartado 5.4 del [diseño de la app](specs/2026-12-22-escritorio-local-design.md).

## Dónde están los estilos

- Colores, letra y radios: `src/index.css`. Usa esos nombres (`bg-primary`, `text-muted-foreground`), no valores sueltos.
- Los estados usan la paleta de Tailwind: `emerald` para bien o trabajando, `amber` para pausa, pendiente o aviso, `red` para error y `slate` para sin fichar.
- Componentes compartidos: `src/components/ui/`. Mira ahí antes de crear uno. Los de cada función están en `src/components/<función>/`.
- Fechas, horas y duraciones: `src/lib/format.ts`.

## Cómo se comportan las pantallas

- **Carga:** texto «Cargando…» en el hueco del contenido. Al cambiar de pantalla se sigue viendo la anterior.
- **Vacío:** una frase que dice qué falta («No hay solicitudes pendientes.») y, si ayuda, qué hacer.
- **Error:** aviso con lo que no se pudo hacer y, debajo, el motivo real con `errorMessage` de `src/lib/api.ts`.
- **Avisos que siguen abiertos:** una franja o tarjeta con `role="alert"`, hasta que se resuelven, con el sitio donde se arreglan. Ejemplo: `src/components/admin/BackupWarning.tsx`.
- **Acciones delicadas:** un diálogo que pregunta con el nombre de la persona, explica la consecuencia y repite el verbo en el botón. Ejemplo: `src/components/admin/ActiveDialog.tsx`. Restaurar una copia pide además el PIN de un administrador.
- **Mientras se guarda:** los botones se desactivan.

## Textos

- Español de España y de tú. Frases cortas, sin palabras técnicas.
- Los botones dicen la acción («Dar de baja»), no «Aceptar».
- Los números de usuario se escriben con dos cifras: `01`.

## Tamaño y accesibilidad

- La ventana mide como mínimo 1024 × 700 (`src-tauri/tauri.conf.json`). Se prueba en 1366 × 768 y 1920 × 1080. No hay versión móvil.
- Todo se puede hacer solo con el teclado: `packaging/linux/smoke.sh` recorre la app así. Si cambia el orden del tabulador, hay que actualizar ese recorrido.
- En la pantalla de fichar, las teclas y los botones principales miden 56 px de alto (`h-14`).
- El destino usa WebKitGTK, no el motor de Windows: lo visual se comprueba también en Linux.
- Pendiente: medir el contraste de los colores.

## No hacer

- Animar o repintar cada segundo en reposo: gastaba más procesador que todo lo demás. El reloj de fichar va sin segundos.
- Ejecutar `pnpm dlx shadcn`. Los componentes nuevos se copian a mano.
- Dar por hecho el modo oscuro: hay colores definidos en `src/index.css`, pero nada lo activa.
