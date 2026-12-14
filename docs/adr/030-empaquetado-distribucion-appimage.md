# ADR 030: Empaquetado multiplataforma, actualización de dependencias y distribución AppImage

## Estado

Aceptada e implementada (`v1.1.0`, `v1.1.1` y **`v1.2.0`**, publicada desde `main` el 14 de diciembre de 2026 con el workspace Cargo unificado en `app/Cargo.toml`). Los cuatro instaladores y `SHA256SUMS.txt` se generaron y publicaron automáticamente en GitHub Actions; las pruebas manuales de instalación limpia y actualización in-place en equipos de destino se documentan en [docs/entrega-10-verificacion.md](../entrega-10-verificacion.md).

## Contexto

La Release inicial `v1.0.0` automatizó en `.github/workflows/release.yml` la generación de paquetes para Windows (`.msi`), Linux Debian/Ubuntu (`.deb`) y Android ARM64 (`.apk` alineado y firmado), junto con `LICENSE`, `THIRD-PARTY-NOTICES` y `SHA256SUMS.txt`. Sin embargo, limitar Linux al formato `.deb` dificultaba el uso de Cuentas Claras en distribuciones Linux no basadas en Debian, como Arch Linux y CachyOS.

Adicionalmente, durante el cierre de la Entrega 10 fue necesario mantener las dependencias del frontend y de integración continua al día (`Next.js 16.5.1` y acciones de GitHub Actions sobre Node 24) y garantizar que la sincronización personal mediante `git` funcionara correctamente cuando la aplicación se ejecuta desde un AppImage montado en Linux.

## Decisión

1. **Empaquetado multiplataforma unificado (`.github/workflows/release.yml`):**
   - Mantener la verificación previa de coherencia de versión (`verificar-version`) entre `app/src-tauri/tauri.conf.json`, `app/package.json`, `app/src-tauri/Cargo.toml` y la etiqueta `v*`, así como la validación obligatoria de `CUENTAS_CLARAS_API_URL` con esquema `https://` ([ADR 022](022-despliegue-servidor-https.md)).
   - Generar desde un mismo commit cuatro paquetes de distribución: `.msi` (Windows x64), `.deb` (Linux amd64), `.AppImage` (Linux x86_64) y `.apk` (Android arm64 alineado con `zipalign` y firmado/verificado con `apksigner` usando secretos de GitHub), acompañados de `LICENSE`, `THIRD-PARTY-NOTICES` y `SHA256SUMS.txt`.
2. **Distribución Linux mediante AppImage (desde `v1.1.0`):**
   - Compilar en el job `build-linux` (`ubuntu-22.04`) ambos formatos mediante `npx tauri build --bundles deb,appimage` con `APPIMAGE_EXTRACT_AND_RUN="1"`, evitando requerir FUSE en el runner de CI y produciendo `Cuentas-Claras-<versión>-linux-x86_64.AppImage` como alternativa portable para distribuciones no basadas en Debian.
3. **Aislamiento de bibliotecas al invocar Git desde AppImage (desde `v1.1.1`):**
   - En `app/src-tauri/src/infraestructura/sincronizacion/personal/git_cli.rs` (`TransporteGit`), filtrar de `LD_LIBRARY_PATH` las rutas internas bajo `APPDIR` (`rutas_fuera_del_appimage`) antes de ejecutar `Command::new("git")`, evitando conflictos de bibliotecas dinámicas empaquetadas en el AppImage con el binario `git` del sistema.
4. **Actualización de dependencias y CI:**
   - Actualizar `next` y `eslint-config-next` a `16.5.1` (resolviendo vulnerabilidades previas detectadas en `16.4.1`) y migrar los workflows de GitHub Actions (`release.yml`, `release-app.yml`, `ci-servidor.yml`) a Node 24 y versiones vigentes de las acciones oficiales.

## Alternativas consideradas

- **Mantener solo `.deb` en Linux:** descartado porque obliga a usuarios de Arch Linux, CachyOS u otras distribuciones no Debian a convertir paquetes manualmente o compilar desde fuente.
- **Publicar paquetes nativos por cada distribución (AUR, Flatpak, RPM):** descartado por el costo de mantenimiento y publicación adicional dentro del alcance del trimestre.
- **No aislar `LD_LIBRARY_PATH` en `TransporteGit`:** descartado porque las bibliotecas internas del montaje AppImage pueden impedir la ejecución del `git` del sistema anfitrión.

## Consecuencias

- **Ventajas:** Cuentas Claras `v1.2.0` ofrece instalación directa en Windows, Debian/Ubuntu, distribuciones Linux x86_64 mediante AppImage portable y Android ARM64 desde una única Release verificable con `SHA256SUMS.txt`.
- **Compromisos:** El archivo `.AppImage` tiene mayor tamaño (~81,64 MiB frente a ~7,26 MiB del `.deb` en `v1.2.0`) al empaquetar sus bibliotecas autocontenidas, y su ejecución depende del entorno gráfico del sistema de destino, por lo que no se afirma compatibilidad universal sin comprobación local.
- **Referencias relacionadas:** [ADR 001](001-stack-aplicacion.md), [ADR 006](006-licencia-mit.md), [ADR 015](015-libro-personal-sincronizado.md), [ADR 022](022-despliegue-servidor-https.md) y [Manual de instalación](../instalacion.md).
