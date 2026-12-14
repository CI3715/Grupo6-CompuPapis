# Verificación de calidad, empaquetado e instalación — Entrega 10

Este registro conserva la evidencia de la entrega publicada y distingue los resultados de la rama de correcciones finales.

Este documento registra las comprobaciones de arquitectura, empaquetado, licencias, instalación limpia (`RNF-12`) y actualización.

## 1. Límites del núcleo local

Se verificó el árbol de dependencias con `cargo tree --depth 1` y la ausencia de importaciones de infraestructura (`rusqlite`, `tauri::`, `reqwest`, `keyring`, `std::fs`) dentro de los crates del núcleo:

- **`app/crates/dominio` (`cuentas-claras-dominio`):** depende únicamente de crates puros (`chrono`, `rust_decimal`, `serde`, `serde_json`, `sha2`, `thiserror`, `uuid`, `unicode-normalization`). Sin dependencias hacia `aplicacion`, Tauri, SQLite, red ni sistema de archivos.
- **`app/crates/aplicacion` (`cuentas-claras-aplicacion`):** depende únicamente de `cuentas-claras-dominio` y utilidades puras (`chrono`, `serde`, `serde_json`, `sha2`, `thiserror`, `uuid`). Sin dependencias hacia adaptadores ni frameworks.
- **`app/src-tauri` (`app`):** concentra los adaptadores de entrada (comandos Tauri) y salida (SQLite, cliente HTTP `reqwest`, `keyring`, sistema de archivos), apuntando siempre hacia adentro (`src-tauri` -> `aplicacion` -> `dominio`).

Entre los módulos que siguen esta regla están `patrimonio`, `valoracion_patrimonio`, `saldos_mensuales`, `gastos_por_categoria`, `evolucion_mensual`, `filtros_informes`, `tasas_informes`, `consultas_informes`, `datos_graficas` y `sugerencias`.

## 2. Verificación de empaquetado, licencias y secretos

| Criterio | Requisito | Estado | Evidencia |
| --- | --- | --- | --- |
| Construcción automatizada `.msi`, `.deb`, `.AppImage` y `.apk` desde el mismo commit (`v1.2.0`) | `ESC-11`, `RNF-11`, `RES-03` | Verificado en CI | `.github/workflows/release.yml` y [Release `v1.2.0`](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0) |
| Verificación automática de versión única (`tauri.conf.json`, `Cargo.toml`, `package.json` y tag `v1.2.0`) | `ESC-11` | Verificado en CI | Job `verificar-version` en `release.yml` |
| Firma de `.apk` mediante GitHub Secrets sin llaves en el repositorio | Empaquetado Android | Verificado en CI | Job `build-android` (`zipalign` + `apksigner verify`) |
| Licencia MIT y avisos de terceros compatibles | `RNF-22` | Verificado | `LICENSE` y `THIRD-PARTY-NOTICES` |
| Sumas `SHA-256` generadas y adjuntas al Release | `ESC-11` | Verificado en CI | `SHA256SUMS.txt` en job `publish-release` |
| Manuales de instalación (incluido SmartScreen y AppImage) y rutas de datos por SO | `RNF-12` | Verificado | `docs/instalacion.md` y [ADR 030](adr/030-empaquetado-distribucion-appimage.md) |

## 3. Protocolo de pruebas de instalación limpia y actualización

Al generar un candidato de instalación con la versión acordada, se ejecutan estas dos pruebas en cada plataforma y se registra el resultado en la tabla:

### 3.1. Prueba de instalación limpia (`RNF-12`)
1. Descargar el instalador y `SHA256SUMS.txt` desde GitHub Releases y verificar la suma SHA-256.
2. Instalar en una máquina o perfil limpio sin herramientas de desarrollo (sin Rust, Node.js ni código fuente).
3. Abrir **Cuentas Claras** sin conexión a internet y comprobar la versión en la pantalla **Acerca de**.
4. Crear una cuenta y registrar un gasto, cerrar la aplicación y volver a abrirla para confirmar persistencia en `cuentas_claras.sqlite`.

### 3.2. Prueba de actualización conservando el libro
1. Con la versión anterior instalada y al menos un movimiento guardado en `cuentas_claras.sqlite`, instalar la versión superior encima sin desinstalar.
2. Abrir la aplicación y verificar que la versión en **Acerca de** cambió y que el saldo y los movimientos previos siguen intactos.

### 3.3. Registro de resultados por plataforma

| Plataforma | Artefacto (`v1.2.0`) | Instalación limpia (`RNF-12`) | Actualización (conserva libro) | Versión en «Acerca de» | Responsable / Fecha |
| --- | --- | --- | --- | --- | --- |
| Windows (x64) | `.msi` | Sin registro de ejecución | Sin registro de ejecución | Pendiente | Maikel |
| Linux Debian/Ubuntu (amd64) | `.deb` | Sin registro de ejecución | Sin registro de ejecución | Pendiente | Equipo (Linux) |
| Linux portable (x86_64) | `.AppImage` | Sin registro de ejecución | N/A (ejecutable portable) | Pendiente | Equipo (Linux) |
| Android (arm64) | `.apk` firmado | Sin registro de ejecución | Sin registro de ejecución | Pendiente | Equipo (Android) |

## 4. Estado del despliegue HTTPS

El servicio en Render respondió `ok` en `https://cuentas-claras-server-dbo7.onrender.com/ping`; la rama desplegada era `integration/e10-final` (commit `41b4f0e`). Neon respondió `SELECT 1` mediante HTTPS y se configuró `CUENTAS_CLARAS_API_URL` en Actions. Después se inició la aplicación Tauri de desarrollo con esa URL y el botón **Probar conexión** mostró `Servidor Cuentas Claras activo` (v0.1.0; respuestas observadas de 296 ms y 351 ms). La interfaz mostró las cuentas locales tras iniciar sesión. Esto confirma el ping desde Tauri y el uso del libro local; no acredita por sí solo que registro o autenticación hayan consultado y persistido datos en Neon. Las instalaciones limpias y actualizaciones por plataforma siguen pendientes y deben registrarse al ejecutarlas.


## 5. Rama de correcciones finales

| Comprobación | Evidencia |
| --- | --- |
| Cobertura del núcleo | En la medición anterior a la reorganización de módulos, el dominio alcanzó 86,20 % de líneas y 81,84 % de regiones. Aplicación alcanzó 83,94 % de líneas y 82,13 % de regiones. Medición con LLVM sobre pruebas unitarias e integración SQLite. |
| Rendimiento con 50.000 movimientos | Medición en modo `release` tras optimizar la proyección en una sola pasada y el parser RFC3339 en SQLite (`v1.2.0`): `rendimiento_informe_anual_con_50000_movimientos` en **328 ms**; `rendimiento_informes_50000_movimientos` en 3 corridas consecutivas: Patrimonio **545–619 ms**, Gasto por categoría **557–594 ms**, Evolución **580–604 ms** (todos con ~400 ms de margen bajo el límite de 1 s). En medición anterior, sugerencia desde SQLite: 55,23 ms (falta cronometrar la aparición en pantalla). |
| Calidad del workspace Rust | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` pasaron con **0 fallos y 0 advertencias**. La prueba del llavero del SO (`contrato_almacen_secretos_so`) detecta colección bloqueada en Linux y reporta `OMITIDA` en lugar de fallar por estado del entorno. |
| Estructura del backend | Gastos y cambios tienen adaptadores HTTP separados y la aplicación posee sus modelos y puertos. Se dividieron los módulos de operaciones del libro y de SQLite. Ver [ADR 033](adr/033-fronteras-backend.md). |
| Empaquetado y publicación (`v1.2.0`) | Cargo y los workflows apuntan a `app/target/` y todos los manifiestos (`tauri.conf.json`, `package.json`, workspace `app/` y `server/Cargo.toml`) están alineados a `1.2.0`. El [Release `v1.2.0`](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0) fue publicado desde `main` el 14 de diciembre de 2026 con los 4 instaladores (`.msi`, `.deb`, `.AppImage`, `.apk`), `LICENSE`, `THIRD-PARTY-NOTICES` y `SHA256SUMS.txt`. Solo resta registrar en la tabla 3.3 las pruebas manuales de instalación limpia y actualización. |

El alcance general de la Especificación de Requerimientos también incluye solicitudes de cobro y liquidaciones con confirmación. La implementación actual no acredita esos flujos. El [diagrama de solicitud de cobro](c4/04-secuencias.md) registra el diseño del escenario ESC-07.
