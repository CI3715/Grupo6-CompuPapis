# Manual de instalación y publicación — Cuentas Claras

Este documento explica cómo descargar, verificar, instalar y actualizar **Cuentas Claras** en Windows, Linux (`.deb` para Debian/Ubuntu y `.AppImage` portable para distribuciones no basadas en Debian como Arch Linux y CachyOS) y Android, dónde se almacenan los datos locales del usuario y cómo el equipo publica nuevas versiones desde GitHub Actions.

**Versión publicada:** [Cuentas Claras v1.2.0](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0)

## 1. Descarga y verificación de integridad (SHA-256)

Cada versión publicada en **[GitHub Releases](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0)** incluye los instaladores compilados desde el mismo commit junto con las licencias y el archivo de sumas de verificación:

- `Cuentas-Claras-1.2.0-windows-x64.msi` (Windows 64 bits)
- `Cuentas-Claras-1.2.0-linux-amd64.deb` (Linux Debian/Ubuntu 64 bits)
- `Cuentas-Claras-1.2.0-linux-x86_64.AppImage` (Linux x86_64 portable, alternativa para distribuciones no basadas en Debian como Arch Linux y CachyOS)
- `Cuentas-Claras-1.2.0-android-arm64.apk` (Android ARM64, firmado)
- `LICENSE` (licencia MIT del proyecto)
- `THIRD-PARTY-NOTICES` (avisos y licencias de dependencias de terceros)
- `SHA256SUMS.txt` (huellas SHA-256 de todos los archivos)

### Verificar la suma SHA-256 antes de instalar

En **Windows (PowerShell)**:

    Get-FileHash .\Cuentas-Claras-1.2.0-windows-x64.msi -Algorithm SHA256

Compara el valor obtenido con la línea correspondiente en `SHA256SUMS.txt`.

En **Linux**:

    sha256sum -c --ignore-missing SHA256SUMS.txt

Debe mostrar `OK` junto al archivo descargado.

## 2. Instalación en Windows (`.msi`)

### Requisitos
- Windows 10 u 11 de 64 bits (WebView2 viene preinstalado en versiones actuales de Windows).

### Pasos
1. Descarga `Cuentas-Claras-<versión>-windows-x64.msi` desde la sección **Releases** del repositorio.
2. Haz doble clic sobre el archivo `.msi`.
3. **Aviso de Windows Defender SmartScreen:** como este instalador universitario no cuenta con un certificado comercial de firma de código, Windows puede mostrar la ventana *"Windows protegió su PC"*. Para continuar:
   - Haz clic en **Más información**.
   - Haz clic en **Ejecutar de todas formas**.
4. Sigue el asistente de instalación hasta finalizar y abre **Cuentas Claras** desde el menú Inicio.

### Actualización y desinstalación
- **Actualizar:** ejecuta el `.msi` de la versión más reciente. El instalador reemplaza la aplicación y conserva intacta tu base de datos local (`cuentas_claras.sqlite`).
- **Desinstalar:** desde **Configuración → Aplicaciones → Aplicaciones instaladas → Cuentas Claras → Desinstalar**. Los datos personales del usuario se conservan en su carpeta de perfil salvo que se eliminen manualmente.

## 3. Instalación en Linux Debian/Ubuntu (`.deb`)

### Requisitos
- Distribución basada en Debian o Ubuntu de 64 bits (Ubuntu 22.04+ / Debian 12+).

### Pasos
Abre una terminal en la carpeta donde descargaste el archivo `.deb` y ejecuta:

    sudo apt update
    sudo apt install ./Cuentas-Claras-<versión>-linux-amd64.deb

Usar `apt install ./archivo.deb` instala automáticamente las dependencias del sistema necesarias (como `libwebkit2gtk-4.1`).

Si prefieres usar `dpkg`:

    sudo dpkg -i Cuentas-Claras-<versión>-linux-amd64.deb
    sudo apt -f install

Luego puedes abrir **Cuentas Claras** desde el lanzador de aplicaciones o ejecutando el binario instalado.

### Actualización y desinstalación
- **Actualizar:** vuelve a ejecutar `sudo apt install ./Cuentas-Claras-<nueva-versión>-linux-amd64.deb`. Tu libro local no se modifica.
- **Desinstalar:** `sudo apt remove cuentas-claras`.

## 4. Instalación en Android (`.apk`)

### Requisitos
- Dispositivo Android 7.0 o superior con arquitectura ARM64 (`arm64-v8a`).

### Pasos
1. Descarga `Cuentas-Claras-<versión>-android-arm64.apk` directamente en tu teléfono desde **GitHub Releases**.
2. Abre el archivo desde el gestor de archivos o las descargas del navegador.
3. Si es la primera vez que instalas un `.apk` fuera de Google Play, Android pedirá permiso para **Instalar aplicaciones desconocidas** para esa app; actívalo y vuelve atrás.
4. Pulsa **Instalar**. Si Google Play Protect muestra un aviso por origen externo, selecciona **Instalar de todas formas**.
5. Abre **Cuentas Claras**.

### Actualización
Al estar firmado con el keystore oficial del equipo (ver [ADR 030](adr/030-empaquetado-distribucion-appimage.md)), puedes instalar una versión superior del `.apk` directamente encima de la anterior sin desinstalar y conservando todos tus datos locales.

## 5. Dónde se guardan los datos del usuario

Cuentas Claras es **local-first**: tu libro contable (`cuentas_claras.sqlite`) y los archivos de sesión locales se almacenan en el directorio de datos de la aplicación definido por el sistema operativo para el identificador `com.compupapis.cuentasclaras`:

| Plataforma | Ruta del libro local (`cuentas_claras.sqlite`) |
| --- | --- |
| **Windows** | `%APPDATA%\com.compupapis.cuentasclaras\cuentas_claras.sqlite` (`C:\Users\<usuario>\AppData\Roaming\com.compupapis.cuentasclaras\cuentas_claras.sqlite`) |
| **Linux** | `~/.local/share/com.compupapis.cuentasclaras/cuentas_claras.sqlite` (o `$XDG_DATA_HOME/com.compupapis.cuentasclaras/cuentas_claras.sqlite`) |
| **Android** | Almacenamiento privado de la app: `/data/data/com.compupapis.cuentasclaras/files/cuentas_claras.sqlite` (aislado por el sistema operativo) |

### Notas adicionales
- **Respaldo manual:** puedes exportar un respaldo cifrado desde la pantalla de **Respaldo** dentro de la aplicación, o copiar el archivo `cuentas_claras.sqlite` en escritorio con la app cerrada.
- **Ruta personalizada (escritorio):** definiendo la variable de entorno `CUENTAS_CLARAS_DATA_DIR` se puede indicar otra carpeta para almacenar el libro (útil para pruebas aisladas).
- **Verificación de versión:** en la pantalla **Acerca de** de la aplicación se muestra la versión instalada, que coincide en Windows, Linux y Android con el tag del Release.

## 6. Guía interna para publicar un Release (GitHub Actions)

El workflow `.github/workflows/release.yml` genera automáticamente los instaladores para Windows, Linux y Android desde un mismo commit al subir un tag `v*` (por ejemplo, `v1.0.0`).

### 6.1. Configurar la firma de Android en GitHub Secrets (una sola vez)

1. Generar el keystore del equipo localmente (nunca subir el archivo `.keystore` al repositorio):

    keytool -genkey -v -keystore cuentas-claras-release.keystore -alias cuentas-claras -keyalg RSA -keysize 2048 -validity 10000

2. Codificar el keystore en Base64:

    base64 -w 0 cuentas-claras-release.keystore

3. Registrar estos **4 Secrets** en **Settings → Secrets and variables → Actions → Secrets**:
   - `ANDROID_KEYSTORE_BASE64`: salida Base64 del archivo `.keystore`.
   - `ANDROID_KEYSTORE_PASSWORD`: contraseña del keystore.
   - `ANDROID_KEY_ALIAS`: alias de la llave (por ejemplo, `cuentas-claras`).
   - `ANDROID_KEY_PASSWORD`: contraseña de la llave.
4. Configurar obligatoriamente `CUENTAS_CLARAS_API_URL` como secreto de repositorio o variable en **Settings → Secrets and variables → Actions**. Para este despliegue la URL pública es `https://cuentas-claras-server-dbo7.onrender.com` (sin barra final). Ambos workflows de publicación requieren una URL HTTPS; la compilación la incorpora en la aplicación. Nunca colocar `DATABASE_URL` ni `JWT_SECRET` en los secretos de compilación del cliente.

### 6.2. Disparar una publicación

El workspace del cliente coloca los artefactos de escritorio en `app/target/release/bundle/`. La compilación manual de **Release Cuentas Claras** permite descargar los artefactos de prueba. Consulta la [verificación de la entrega 10](entrega-10-verificacion.md) antes de publicar.

1. Verificar que `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml` y `app/package.json` tengan la misma versión (por ejemplo, `1.0.0`).
2. Desde el commit final aprobado en `main`, crear y subir el tag que coincida con la nueva versión acordada. Por ejemplo, si se decide `1.0.1` y todavía no existe:

    git tag v1.0.1
    git push origin v1.0.1

3. GitHub Actions compilará `.msi`, `.deb`, `.AppImage` y `.apk` firmada, generará `SHA256SUMS.txt` y publicará el GitHub Release automáticamente.

### AppImage en Linux (distribuciones no basadas en Debian)

Desde `v1.1.0` (y vigente en **`v1.2.0`**), la publicación incluye un archivo **AppImage** `x86_64` como alternativa portable para usuarios de distribuciones Linux no basadas en Debian (como **Arch Linux** y **CachyOS**), evitando limitar la distribución de Linux al formato `.deb`. Desde `v1.1.1` se aisló además `LD_LIBRARY_PATH` al invocar `git` del sistema desde el AppImage ([ADR 030](adr/030-empaquetado-distribucion-appimage.md)).

Después de descargarlo desde [GitHub Releases (`v1.2.0`)](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0), concede permiso de ejecución y ábrelo directamente:

```bash
chmod +x ./Cuentas-Claras-1.2.0-linux-x86_64.AppImage
./Cuentas-Claras-1.2.0-linux-x86_64.AppImage
```

Sustituye el nombre si cambia la versión. La ejecución del AppImage generado depende del entorno de destino y debe comprobarse en el equipo donde se utilice.
