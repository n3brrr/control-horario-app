# Guía de instalación y uso en el PC

Para el PC con Linux Mint 22 donde se va a fichar. La instalación necesita la contraseña de administrador de Mint; el uso diario, no.

## 1. Preparar Mint

1. **Usuario para fichar.** En **Menú → Usuarios y grupos**, crea un usuario de tipo **Estándar**, por ejemplo `fichaje`. Así no puede usar `sudo` ni cambiar la hora.
2. **Inicio de sesión automático.** En **Menú → Ventana de inicio de sesión → Usuarios**, escribe `fichaje` en **Nombre de usuario** del inicio de sesión automático.
3. **Hora automática.** En **Menú → Fecha y hora**, elige la zona **Europa/Madrid** y activa la hora de red. Compruébalo en una terminal:

   ```bash
   timedatectl
   ```

   Debe decir `Time zone: Europe/Madrid` y `System clock synchronized: yes`. Sin internet no se sincroniza: revisa la hora a mano cada cierto tiempo. La app avisa si el reloj se atrasa, pero no puede saber si va adelantado.
4. **Pantalla.** Entra como `fichaje` y desactiva la suspensión en **Administración de energía** y el bloqueo en **Salvapantallas**. Si no, habrá que escribir la contraseña de Mint para fichar.

El disco debe estar cifrado, porque los datos son personales. Si pide una contraseña al encender, alguien tendrá que escribirla antes de que se abra la app.

## 2. Instalar

Copia el archivo `.deb` al PC. Desde un usuario administrador, abre una terminal en su carpeta:

```bash
sudo apt install ./Control*.deb
```

Si Mint no tiene WebKitGTK 4.1, esta primera vez hace falta internet. Después la app funciona sin conexión.

## 3. Primer arranque

Entra en Mint como `fichaje`: los datos se guardan en el usuario que abre la app.

1. Abre **Menú → Oficina → Control Horario**.
2. Escribe los datos de la empresa y de la persona administradora, y elige su PIN de 6 cifras.
3. Con **Carpeta de copias**, elige una carpeta en otro disco, por ejemplo un USB que se quede conectado.
4. **Apunta en papel el código de recuperación.** Solo se enseña una vez. Guárdalo fuera del PC.
5. Entra en **Mi espacio** con el número 01 y tu PIN. En **Administración → Este PC**, marca **Abrir la app al iniciar sesión en el sistema**.
6. En **Administración → Usuarios**, da de alta a cada persona.
7. Reinicia el PC. La app debe aparecer sola, a pantalla completa y lista para fichar.

Cambia el arranque automático siempre desde la app, no desde **Aplicaciones al inicio** de Mint: si se desactiva allí, la app lo seguirá mostrando como activado.

Para cerrar la app, usa **Cerrar la aplicación** en la pantalla de fichar o Alt+F4. Pide el PIN de un administrador.

### Cada mes

- **Empleados:** al terminar el mes, la app pide revisar las horas en **Mi espacio → Registro de jornada**. Cada persona marca **Conforme** o **No conforme**, y en ese caso explica por qué.
- **Administrador:** en esa misma pantalla ve quién falta. Si alguien no está conforme, corrige la jornada o responde. Si corrige algo, la app vuelve a pedir la revisión.
- **Avisos:** **Administración → Estado** reúne lo pendiente. El número del menú dice cuántas cosas esperan.
- Esta revisión no es una firma electrónica cualificada. Si tu gestoría pide la firma, usa **PDF del mes**.

## 4. Actualizar

1. En **Administración → Copias**, pulsa **Copiar ahora**.
2. Cierra la app.
3. Instala el `.deb` nuevo igual que la primera vez. Los datos se conservan.
4. Abre la app y comprueba la versión en **Administración → Este PC**.

No instales una versión más antigua encima: puede que no sepa leer los datos.

## 5. Copias y restauración

- La app hace una copia al día en el PC y otra en la segunda carpeta. Si algo falla, los administradores ven un aviso amarillo.
- **Restaurar:** en **Administración → Copias → Restaurar una copia**. La app comprueba el archivo, dice qué se perdería y pide un PIN de administrador. Antes de cambiar nada, guarda los datos actuales.
- **Si los datos están dañados o faltan**, la app ofrece **Restaurar una copia** al abrirse.
- **En un PC nuevo**, instala la app y usa **Restaurar una copia** en la pantalla de primer arranque.

## 6. PIN olvidado

- **De un empleado:** un administrador lo cambia en **Administración → Usuarios**.
- **De un administrador:** lo cambia otro administrador. Si no hay otro, abre **Mi espacio**, pulsa **He olvidado el PIN de administrador** y usa el código de recuperación. La app enseña un código nuevo: apúntalo, porque el anterior deja de servir.

## 7. Desinstalar

```bash
sudo apt remove control-horario
```

Los datos **no se borran**. Siguen en `/home/fichaje/.local/share/es.controlhorario.app/`, y al reinstalar la app vuelven a aparecer. La ley obliga a conservar los registros 4 años.

## 8. Comprobación en el PC real

Apunta el resultado de cada punto. El número entre paréntesis es el criterio del plan.

### Antes de meter datos reales

- [ ] **Medidas (7-E).** Con la app instalada y cerrada, copia la carpeta `pruebas` al PC y ejecuta:

  ```bash
  chmod +x seed && bash medir.sh
  ```

  Tarda unos 6 minutos y usa datos inventados que borra al terminar. Guarda lo que escribe. Todas las líneas deben empezar por `ok:`.
- [ ] **Arranque en frío (7-E).** Con el PC recién encendido y sin haber abierto antes la app, mide con el móvil desde que la abres hasta que se puede pulsar **Fichar**. Límite: 3 segundos.
- [ ] **Fichar (7-E).** La confirmación debe salir al momento, sin espera apreciable. Límite: 0,2 segundos.
- [ ] **Encendido (7-F).** Apaga y enciende el PC. La app debe aparecer lista para fichar sin tocar nada más.
- [ ] **Ventana única (7-D).** Abre la app otra vez desde el menú. No debe aparecer otra ventana.
- [ ] **Corte de luz (7-G).** Ficha una entrada de prueba y, justo al ver la confirmación, desenchufa el PC. Al volver, el fichaje debe estar en el historial, y **Administración → Auditoría → Verificar registro** debe decir que todo es correcto.
- [ ] **Segunda carpeta (7-H).** Pulsa **Copiar ahora**, ficha algo más y restaura la copia desde el USB. El último fichaje debe desaparecer y el resto, seguir.

### Prueba piloto (7-I)

- [ ] Durante 5 días laborables, al menos 2 personas fichan en la app y también apuntan sus horas en papel.
- [ ] Cada día se comparan. Si falta un fichaje, está repetido o tiene otros minutos, avisa y los 5 días empiezan de nuevo.

### Entrega (7-J)

- [ ] El código de recuperación está guardado fuera del PC.
- [ ] Está decidido si los datos de prueba se borran o se conservan.
- [ ] Doy la entrega por aceptada.

Para empezar de cero tras las pruebas, cierra la app y cambia de nombre la carpeta de datos, en lugar de borrarla:

```bash
mv ~/.local/share/es.controlhorario.app ~/datos-de-prueba
```

Al abrir la app, empezará por el primer arranque. Hazlo solo con datos de prueba.
