# Guía de Usuario: Cómo sincronizar con Git o con una carpeta compartida

Esta guía explica cómo respaldar tu libro financiero de **Cuentas Claras** y mantenerlo sincronizado entre varios dispositivos propios (por ejemplo, tu laptop y otra computadora) usando **una carpeta compartida** o **un repositorio Git privado**.

> **Privacidad garantizada:** El servidor de Cuentas Claras no participa en esta sincronización. Tus datos viajan siempre **cifrados de extremo a extremo** con tu frase de paso y solo hacia el destino que tú eliges y controlas.

---

## Antes de empezar: tu frase de paso

Para cifrar tus copias de seguridad y tus lotes de sincronización elegirás una **frase de paso de al menos 12 caracteres** (por ejemplo, cuatro o cinco palabras fáciles de recordar para ti).

- **Todos tus dispositivos deben usar la misma frase de paso** para poder descifrar los lotes de los demás.
- **No la pierdas:** Cuentas Claras no guarda tu frase en ningún servidor y no puede recuperarla si la olvidas.
- Tu frase de paso (y tus credenciales de Git, si usas Git) se guardan únicamente en el **almacén de secretos de tu sistema operativo** (GNOME Keyring/KWallet en Linux, Keychain en macOS, Administrador de Credenciales en Windows).

---

## Opción 1: Sincronizar con una carpeta compartida (Syncthing, Dropbox, Google Drive)

El destino debe ser una **ruta local** accesible desde la aplicación en cada dispositivo; un enlace web de Google Drive no es una ruta y no sirve en este campo. Un programa externo debe mantener sincronizadas las carpetas locales con la misma carpeta compartida. La aplicación no se conecta directamente a Google Drive ni puede comprobar cuándo otro servicio termina de publicar los archivos.

En Android, la versión actual no permite guardar la frase de paso en el almacén de secretos, por lo que esta opción todavía no permite sincronizar con el teléfono. No se ha verificado el comportamiento de todos los montajes o servicios de nube.

Es la forma más sencilla si ya sincronizas una carpeta entre tus equipos.

### En tu primer dispositivo
1. Crea una carpeta vacía dentro de tu carpeta sincronizada (por ejemplo: `~/Dropbox/cuentas-claras-sync` o `~/Sync/cuentas-claras`).
2. Abre **Cuentas Claras** y entra en **Respaldo y Sync** desde la barra lateral (o la barra inferior en móvil).
3. En la sección **Sincronización entre mis dispositivos**:
   - Selecciona **Carpeta compartida**.
   - Escribe la ruta completa de la carpeta que creaste.
   - Escribe tu **frase de paso** (mínimo 12 caracteres) y guarda la configuración.
4. Pulsa **Sincronizar ahora**. Verás el informe con la cantidad de eventos enviados.

### En tu segundo dispositivo
1. Espera a que Syncthing / Dropbox / Google Drive termine de bajar la carpeta compartida.
2. Abre **Cuentas Claras** → **Respaldo y Sync**.
3. Configura **Carpeta compartida** con la ruta de esa misma carpeta en el segundo equipo y escribe **la misma frase de paso**.
4. Pulsa **Sincronizar ahora**: la aplicación descargará y restaurará todos tus eventos, cuentas, movimientos y tasas automáticamente.

> Cada dispositivo escribe únicamente dentro de su propia subcarpeta (`dispositivos/<id-dispositivo>/`), usando archivos inmutables escritos de forma atómica, lo que reduce el riesgo de conflictos; el comportamiento depende del servicio que sincronice la carpeta.

---

## Opción 2: Sincronizar con un repositorio Git privado

Ideal si prefieres controlar el historial en un repositorio privado de GitHub, GitLab, Codeberg o tu propio servidor Git.

### Requisitos
- Tener **Git** instalado en tus dispositivos (`git --version`).
- Crear un **repositorio privado vacío** (por ejemplo, `https://github.com/tu-usuario/mi-libro-cuentas-claras.git`).
- Si usas HTTPS con GitHub o GitLab, genera un **Personal Access Token (PAT)** con permiso de lectura y escritura únicamente sobre ese repositorio.

### En tu primer dispositivo
1. Abre **Cuentas Claras** → **Respaldo y Sync**.
2. En **Sincronización entre mis dispositivos**, selecciona **Repositorio Git**.
3. Completa los campos:
   - **Dirección del repositorio (URL):** `https://github.com/tu-usuario/mi-libro-cuentas-claras.git` *(nunca escribas el usuario ni el token dentro de la URL)*.
   - **Rama:** `main` (o la rama que prefieras).
   - **Usuario de Git:** tu nombre de usuario (si el repositorio requiere autenticación HTTPS).
   - **Token / Contraseña de Git:** tu PAT (se guarda en el almacén de secretos del SO, nunca en `.git/config` ni en la base de datos).
   - **Frase de paso de cifrado:** mínimo 12 caracteres.
4. Pulsa **Guardar configuración** y luego **Sincronizar ahora**.

### En tu segundo dispositivo
1. Repite la misma configuración apuntando al **mismo repositorio**, la **misma rama** y la **misma frase de paso**.
2. Pulsa **Sincronizar ahora**. Al abrir la aplicación de ahí en adelante, se sincronizará automáticamente si el destino está configurado, y siempre podrás pulsar **Sincronizar ahora** cuando quieras.

---

## Copias de seguridad manuales (Exportar e Importar)

Además de la sincronización al abrir y bajo demanda, desde **Respaldo y Sync** puedes:

- **Exportar copia de seguridad cifrada (`.ccbackup`):** ingresa tu frase de paso dos veces. El archivo resultante no revela ningún dato si se abre en un editor de texto.
- **Exportar sin cifrar (`.ndjson`):** opción avanzada con advertencia de seguridad, pensada para auditar tus datos o reconstruir saldos fuera de la aplicación (ver [formato-exportacion.md](formato-exportacion.md)).
- **Importar copia de seguridad:** selecciona cualquier respaldo previo (cifrado o en claro). Importar el mismo archivo varias veces es seguro e idempotente, e importar un archivo antiguo nunca borra movimientos locales recientes.

Si el libro no puede proyectarse, en **Mis cuentas** puedes elegir **Revisar eventos** para identificar el primer punto que falla y **Exportar copia** para conservar los eventos legibles. El diagnóstico no cambia los datos; la copia se usa para revisión y puede requerir corrección externa antes de poder importarse.

---

## Gastos de grupo aplicados a cuentas distintas

Cuando descargas un gasto de un grupo, Cuentas Claras lo aplica a la cuenta personal que elegiste para ese grupo **en ese dispositivo**. Si en otro de tus dispositivos elegiste una cuenta distinta (por ejemplo, Efectivo en uno y Banco en el otro) y ambos descargaron el mismo gasto antes de sincronizar entre ellos:

- **No hay conflicto.** Al sincronizar, ambos dispositivos guardan los dos registros y el gasto se descuenta **una sola vez**. Los dos muestran los mismos saldos.
- **La cuenta final puede no ser la que elegiste en ese dispositivo.** Queda en la cuenta del registro que va primero en el orden del libro, que es el mismo en todos tus dispositivos.
- Nada se borra ni se modifica: los dos registros permanecen en el historial.

> **Actualiza todos tus dispositivos a la misma versión antes de seguir sincronizando.** Las versiones anteriores no entienden los registros nuevos y pueden rechazar el libro.

### Resolver un conflicto de gasto de grupo (libros que ya tenían el problema)

Si tus dispositivos ya habían registrado el mismo gasto con cuentas distintas con una versión anterior, la sincronización (o la importación) lo informa como **rechazado**: ese evento tiene el mismo identificador en ambos libros pero contenido distinto. Para estos gastos de grupo aparece el botón **Resolver**:

1. Abre **Respaldo y Sync** y pulsa **Sincronizar ahora** (o importa el archivo).
2. En el informe, busca la línea del evento rechazado y pulsa **Resolver**.
3. En **Cuenta para este gasto**, elige la cuenta donde quieres que quede el gasto. Debe tener la misma moneda que el gasto; si no, verás un mensaje de error y no se guarda nada.
4. Pulsa **Confirmar**.

Qué pasa con tus datos:

- Se agrega un registro nuevo con tu decisión. **No se borra ni se modifica ningún registro existente**, tampoco el que estaba en conflicto.
- En este dispositivo el gasto pasa a la cuenta elegida y los saldos se recalculan. El importe total no cambia: solo se mueve entre tus cuentas, y el gasto se cuenta una sola vez.
- Tu otro dispositivo recibe la decisión en su próxima sincronización y ajusta sus saldos. Hasta entonces, los saldos de los dos dispositivos pueden diferir.
- El evento en conflicto seguirá apareciendo como rechazado, ahora con la marca «Resuelto». Los dos libros conservan su propio registro de ese evento; lo que se iguala son los saldos.
- Si registras varias decisiones para el mismo gasto, vale la más reciente.
- Si no resuelves, no se pierde nada, pero los saldos de cada dispositivo seguirán distintos.

Solo los gastos de grupo se pueden resolver desde la aplicación. Para otros tipos de evento rechazados, Cuentas Claras conserva el evento local y no ofrece resolución.

---

## Solución de problemas frecuentes

| Mensaje / Situación | Qué significa y cómo resolverlo |
|---|---|
| **“Frase de paso incorrecta o archivo dañado.”** | La frase no coincide con la usada al cifrar o el archivo fue modificado. Verifica mayúsculas/espacios; tu libro local no se modificó. |
| **Versión de formato no soportada** | El archivo fue creado por una versión más nueva de Cuentas Claras. Actualiza la aplicación e inténtalo de nuevo. |
| **No se pudo llegar al repositorio o a la carpeta; se reintentará.** | Estás sin conexión, la carpeta externa está desmontada o la URL es incorrecta. Tus datos locales siguen seguros y se enviarán en el próximo intento. |
| **Las credenciales de Git fueron rechazadas** | Tu token expiró o no tiene permisos de escritura. Genera un token nuevo y actualízalo en la configuración de sincronización. |
| **Evento rechazado por identificador repetido con contenido distinto** | Un evento recibido tenía el mismo ID que uno local pero distinto contenido. Cuentas Claras protege el evento local y aplica normalmente el resto de eventos válidos. Si es un gasto de grupo, pulsa **Resolver** en el informe (ver «Gastos de grupo aplicados a cuentas distintas»). |

---

## Demostración con dos instancias en la misma computadora

Si deseas probar la sincronización entre dos instalaciones independientes en el mismo equipo, puedes lanzar cada instancia con su propia carpeta de datos usando la variable de entorno `CUENTAS_CLARAS_DATA_DIR`:

```bash
# Instancia 1 (por ejemplo, "Laptop")
CUENTAS_CLARAS_DATA_DIR=/tmp/cuentas-instancia-1 npm run tauri dev

# Instancia 2 (por ejemplo, "Teléfono")
CUENTAS_CLARAS_DATA_DIR=/tmp/cuentas-instancia-2 npm run tauri dev
```

---

## Requisitos y limitaciones de carpetas sincronizadas (Google Drive / nube)

- **Ruta local obligatoria:** el transporte de carpeta compartida opera sobre una **carpeta local del sistema de archivos** sincronizada por el cliente de escritorio (por ejemplo, Google Drive para escritorio, Syncthing o Dropbox). No acepta enlaces web (`https://drive.google.com/...`).
- **Archivos a medio sincronizar:** los archivos temporales sin extensión `.ccsync` (como `.tmp`) se ignoran. Si un archivo `.ccsync` todavía está incompleto o truncado mientras el cliente de nube termina de bajarlo, Cuentas Claras rechaza el lote de forma controlada sin alterar el libro local ni marcarlo como leído, permitiendo recuperarlo automáticamente en el siguiente intento una vez completa la descarga.
- **Limitación en móvil:** Android no expone una carpeta local sincronizada continuamente con Google Drive para aplicaciones externas; en Android el transporte recomendado es **Repositorio Git** (integrado de forma nativa en la APK con `libgit2` y Android Keystore).

---

## Verificación real entre Linux y Android (APK)

Se verificó la sincronización personal mediante **Repositorio Git privado en GitHub** entre **Linux** y **Android (APK instalada en dispositivo real)**:

- Las credenciales de Git y la frase de paso se almacenaron en el llavero del sistema (Secret Service en Linux y **Android Keystore** en Android), sin escribir secretos en SQLite ni en `.git/config`.
- La APK en Android clonó el repositorio privado por HTTPS con validación TLS activa (`webpki-root-certs`), descargó y descifró los lotes `.ccsync` publicados desde Linux, incorporando todas las cuentas, movimientos y eventos del libro personal con saldos consistentes.
- Al repetir la sincronización en el teléfono, el resultado fue idempotente (`0 enviados, 0 recibidos, 0 rechazados`), sin duplicar ni perder eventos.

En Git, una sincronización interrumpida recupera los lotes completos que quedaron en el clon local. El adaptador nativo de Android excluye los archivos temporales, incluso si quedaron preparados para un commit.
