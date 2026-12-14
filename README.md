# Cuentas Claras - CompuPapis

![Made with Love](https://img.shields.io/badge/Made%20with-Love-pink?style=for-the-badge&logo=data:image/svg%2bxml;base64,PHN2ZyByb2xlPSJpbWciIHZpZXdCb3g9IjAgMCAyNCAyNCIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj48dGl0bGU+R2l0SHViIFNwb25zb3JzIGljb248L3RpdGxlPjxwYXRoIGQ9Ik0xNy42MjUgMS40OTljLTIuMzIgMC00LjM1NCAxLjIwMy01LjYyNSAzLjAzLTEuMjcxLTEuODI3LTMuMzA1LTMuMDMtNS42MjUtMy4wM0MzLjEyOSAxLjQ5OSAwIDQuMjUzIDAgOC4yNDljMCA0LjI3NSAzLjA2OCA3Ljg0NyA1LjgyOCAxMC4yMjdhMzMuMTQgMzMuMTQgMCAwIDAgNS42MTYgMy44NzZsLjAyOC4wMTcuMDA4LjAwMy0uMDAxLjAwM2MuMTYzLjA4NS4zNDIuMTI2LjUyMS4xMjUuMTc5LjAwMS4zNTgtLjA0MS41MjEtLjEyNWwtLjAwMS0uMDAzLjAwOC0uMDAzLjAyOC0uMDE3YTMzLjE0IDMzLjE0IDAgMCAwIDUuNjE2LTMuODc2QzIwLjkzMiAxNi4wOTYgMjQgMTIuNTI0IDI0IDguMjQ5YzAtMy45OTYtMy4xMjktNi43NS02LjM3NS02Ljc1em0tLjkxOSAxNS4yNzVhMzAuNzY2IDMwLjc2NiAwIDAgMS00LjcwMyAzLjMxNmwtLjAwNC0uMDAyLS4wMDQuMDAyYTMwLjk1NSAzMC45NTUgMCAwIDEtNC43MDMtMy4xNjNjLTIuNjc3LTIuMzA3LTUuMDQ3LTUuMjk4LTUuMDQ3LTguNTIzIDAtMi43NTQgMi4xMjEtNC41IDQuMTI1LTQuNSAyLjA2IDAgMy45MTQgMS40NzkgNC41NDQgMy42ODQuMTQzLjQ5NS41OTYuNzk3IDEuMDg2Ljc5Ni40OS4wMDEuOTQzLS4zMDIgMS4wODUtLjc5Ni42My0yLjIwNSAyLjQ4NC0zLjY4NCA0LjU0NC0zLjY4NCAyLjAwNCAwIDQuMTI1IDEuNzQ2IDQuMTI1IDQuNSAwIDMuMjI1LTIuMzcgNi4yMTYtNS4wNDggOC41MjN6Ii8+PC9zdmc+)

Proyecto del laboratorio de Ingeniería de Software I (CI-3715) de la Universidad Simón Bolívar, desarrollado por **CompuPapis**.

**Versión publicada:** [`v1.1.1`](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.1.1) · [Informe final (PDF)](docs/informe-final.pdf) · [Manual de instalación](docs/instalacion.md) · [Deuda técnica](docs/deuda-tecnica.md)

Cuentas Claras permite gestionar cuentas personales multimoneda, movimientos, tasas y patrimonio en el dispositivo sin registro ni conexión. También incorpora usuarios, grupos y gastos compartidos, cuyas partes pueden sincronizarse con el libro personal.

La rama de correcciones finales reorganiza el cliente y servidor, añade el desarchivado de categorías y amplía la precisión de los gastos grupales. Consulta la [verificación de la entrega 10](docs/entrega-10-verificacion.md) para ver qué se verificó en ese código y qué falta antes de publicar otra versión. Los instaladores enlazados abajo corresponden a la versión ya publicada.

Consulta también el [manual de desarrollo](docs/desarrollo.md) y el [manual de grupos](docs/grupos.md).

## Descarga e instaladores (`v1.1.1`)

La versión publicada **[Cuentas Claras v1.1.1](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.1.1)** incluye instaladores generados desde el mismo commit junto con `LICENSE`, `THIRD-PARTY-NOTICES` y `SHA256SUMS.txt`:

- **Windows (x64):** `Cuentas-Claras-1.1.1-windows-x64.msi`
- **Linux Debian/Ubuntu (amd64):** `Cuentas-Claras-1.1.1-linux-amd64.deb`
- **Linux portable (x86_64 — alternativa para distribuciones no basadas en Debian como Arch Linux y CachyOS):** `Cuentas-Claras-1.1.1-linux-x86_64.AppImage`
- **Android (ARM64, firmado):** `Cuentas-Claras-1.1.1-android-arm64.apk`

Consulta los pasos de descarga, verificación SHA-256 e instalación por plataforma en [docs/instalacion.md](docs/instalacion.md).

## Arquitectura y entregas

- **Aplicación:** Next.js + TypeScript, Tauri 2 y Rust. SQLite mediante `rusqlite` almacena el libro local; `rust_decimal` realiza los cálculos monetarios exactos.
- **Entrega 1:** servidor Rust + Axum con `GET /ping`, consultado mediante `Next.js → invoke('ping_servidor') → Tauri/Rust → Axum` desde el botón de conexión.
- **Entrega 2:** inicio en Mis cuentas sin login; creación y validación de efectivo, banco y billetera digital, catálogo VES/USD/EUR/USDT, subtotales por moneda y persistencia local.
- **Entrega 3:** ingresos/gastos, categorías, correcciones mediante ajustes inmutables, composición del saldo e historial. El ejemplo obligatorio produce **1750 USD** conservando el gasto original.
- **Entrega 4 (monedas, tasas y patrimonio):** monedas propias, registro, anulación e historial activo de tasas por par, validaciones de fecha/fuente/valor y moneda base predeterminada USD. La consulta de patrimonio usa saldos y tasas a la fecha elegida, aplica tasas directas o inversas sin cruces y redondea el total una sola vez. Si falta una tasa, muestra los subtotales y el par pendiente sin devolver un total consolidado. Los eventos se conservan en SQLite local.
- **Entrega 5 (usuarios):** Búsqueda de usuarios por nombre, consultas por correo e ID y pruebas para revisar que no se repitan nombres ni correos.
- **Entrega 6 (amistades):** Tablas y consultas para mandar, aceptar y rechazar solicitudes de amistad, evitar solicitudes repetidas, ver los amigos y eliminar amistades.
- **Entrega 7 (sincronización de gastos grupales):** descarga incremental de partes mediante `GET /cambios`, aplicación idempotente en cuentas personales elegidas por el usuario y conservación de partes pendientes. Los gastos registrados sin conexión se guardan en una cola y se reenvían con una clave de idempotencia; el libro personal permanece en el dispositivo. Ver [ADR 012](docs/adr/012-sincronizacion-libro-grupal.md) y [ADR 013](docs/adr/013-cola-gastos-idempotencia.md).
- **Entrega 8 (respaldo y sincronización personal):** exportación e importación del libro por eventos, con cifrado opcional mediante frase de paso y fusión transaccional. La sincronización incremental usa Git o una carpeta compartida elegidos por el usuario, sin enviar el libro al servidor. Consulta la [guía de sincronización](docs/guia-sincronizacion-personal.md), el [formato de exportación](docs/formato-exportacion.md), la [ADR de cifrado](docs/adr/014-cifrado-respaldo-sincronizacion.md) y la [ADR de proyección y sincronización](docs/adr/015-libro-personal-sincronizado.md).
- **Entrega 9 (categorías, presupuestos y sugerencias):** categorías jerárquicas compatibles con el historial, presupuestos mensuales, informes por categoría y sugerencias locales. La interfaz permite gestionar presupuestos, consultar informes y mostrar avisos al registrar gastos. Los cambios se conservan como eventos y participan en respaldos y sincronización. Ver [ADR 018](docs/adr/018-categorias-presupuestos-y-valoraciones.md), [ADR 021](docs/adr/021-sugerencias-y-avisos.md) y [verificación de la entrega 9](docs/entrega-9-verificacion.md).
- **Entrega 10 (informes, funcionalidades adicionales y distribución `v1.1.1`):** gráficas locales SVG de patrimonio, gastos por categoría y evolución mensual, con filtros, detalle de tasas faltantes y datos decimales calculados en Rust. Incluye funcionalidades adicionales fuera del alcance obligatorio —comparación entre períodos ([ADR 023](docs/adr/023-comparacion-periodos.md)), simplificación de deudas grupales ([ADR 024](docs/adr/024-simplificar-deudas.md)), gráfica histórica de tasas ([ADR 025](docs/adr/025-grafica-historial-tasas.md)), exportación CSV de informes y resúmenes de grupo, sugerencias de categorías personalizadas, endurecimiento de SQLite/PostgreSQL ([ADR 026](docs/adr/026-integridad-sqlite.md)–[ADR 029](docs/adr/029-migraciones-sqlite.md)) y distribución portable **AppImage** para distribuciones Linux no basadas en Debian ([ADR 030](docs/adr/030-empaquetado-distribucion-appimage.md))— además de empaquetado para Windows, Linux y Android y despliegue HTTPS del servidor ([ADR 022](docs/adr/022-despliegue-servidor-https.md)). Consulta los [datos de las gráficas](docs/datos-graficas.md), la [verificación de la entrega 10](docs/entrega-10-verificacion.md), los [diagramas de arquitectura](docs/c4/README.md), el [modelo de datos](docs/modelo-datos.md), la [deuda técnica](docs/deuda-tecnica.md) y el [informe final](docs/informe-final.pdf).
- **Servidor:** PostgreSQL + Neon para funcionalidades sociales. Las cuentas, movimientos y saldos personales permanecen en SQLite local y no se envían al servidor.

El libro personal sigue el flujo `Next.js → invoke() → Tauri/Rust → dominio → SQLite`. La sincronización de gastos grupales consulta la API Axum y aplica localmente las partes recibidas; no envía cuentas ni saldos personales. Las decisiones arquitectónicas están en [docs/adr](docs/adr/README.md).

## Instalación

Se requieren Git, Node.js **22.18 o posterior**, npm, Rust/Cargo y las dependencias del sistema requeridas por Tauri 2.

```bash
git clone https://github.com/CI3715/Grupo6-CompuPapis.git cuentas-claras
cd cuentas-claras
```

Desde la raíz del repositorio, instalar las dependencias del frontend:

```bash
cd app
npm ci
```

En las instrucciones siguientes, **raíz** es la carpeta que contiene `app/`, `server/` y este README. Los bloques son independientes y especifican su directorio de partida; desde `app/` se vuelve a la raíz con `cd ..`.

## Ejecución

### Desarrollo de escritorio

Partiendo de la raíz:

```bash
cd app
npm run tauri dev
```

Este modo inicia Next.js como servidor de desarrollo local y abre la ventana Tauri. No requiere iniciar Axum para usar el libro financiero, pero necesita mantener el servidor de desarrollo de Next.js.

### Ejecutable independiente y prueba offline

Partiendo de la raíz, compilar con el frontend estático incluido:

```bash
cd app
npm run tauri -- build --debug --no-bundle
```

En Linux, desde esa misma carpeta `app/`:

```bash
./target/debug/app
```

En otros sistemas, utilizar la ruta que imprime Tauri al terminar. El ejecutable permite usar el libro sin Next.js, sin Axum y sin internet. Es el modo indicado para demostrar autonomía: `tauri dev` no sustituye esa comprobación. La primera compilación puede necesitar internet para descargar dependencias.

Para generar un build release e instaladores, ejecutar `npm run tauri build` desde `app/`. La generación de instaladores se verifica por separado del ejecutable debug.

### Servidor opcional: conexión y autenticación

El servidor usa PostgreSQL. Para desarrollo local, inicia Docker y ejecuta desde la raíz:

```bash
docker compose -f server/compose.yaml up -d
test -f server/.env || cp server/.env.example server/.env
```

Genera un secreto privado de al menos 32 bytes con `python3 -c 'import secrets; print(secrets.token_hex(32))'` y colócalo en `JWT_SECRET` dentro de `server/.env`. Las credenciales incluidas son exclusivamente para el contenedor local. Carga el archivo en la terminal e inicia el servidor:

```bash
set -a
source server/.env
set +a
cargo run --manifest-path server/Cargo.toml
```

Por defecto, los tokens emitidos por el servidor duran **60 minutos**. Para demostrar el vencimiento en un minuto, inicia el servidor con esta opción después de cargar `server/.env`:

```bash
TOKEN_DEMO_1_MINUTO=1 cargo run --manifest-path server/Cargo.toml
```

Inicia una sesión nueva con ese servidor: la duración se fija cuando se emite el token. Para volver al comportamiento normal, detén el servidor y ejecútalo sin la opción; los tokens ya emitidos conservan su vencimiento original.

En **Fish**, desde la raíz, carga el mismo archivo y ejecuta el servidor así:

```fish
bash -c 'set -a; source server/.env; set +a; exec cargo run --manifest-path server/Cargo.toml'
```

La base de pruebas `cuentas_claras_pruebas` se crea junto con la base principal. Los datos persisten en un volumen Docker. El archivo `.env` no se sube a Git. Para despliegue en producción se combina Docker en Render con PostgreSQL administrado en Neon y HTTPS automático (ver [ADR 003](docs/adr/003-base-datos-postgresql-neon.md) y [ADR 022](docs/adr/022-despliegue-servidor-https.md)).

El servidor lee de forma opcional `HOST` y `PORT` (por defecto `0.0.0.0` y `8000`; en `server/.env.example` se sugieren `HOST=127.0.0.1` y `PORT=8000` para desarrollo local). Al iniciar, crea la tabla de usuarios y su índice único; la conexión debe tener permisos para ello. Usar un secreto aleatorio real en `JWT_SECRET`, no un valor de ejemplo. Para Neon, usar la URL de conexión con `sslmode=require` proporcionada por el proveedor.

En la aplicación Tauri, `CUENTAS_CLARAS_API_URL` define la dirección del servidor. En desarrollo local es opcional (toma `http://127.0.0.1:8000` por defecto y puede sobreescribirse en tiempo de ejecución). Al compilar instaladores de producción, debe exportarse con esquema `https://` para incrustarla en el binario mediante `option_env!`, sin incluir `DATABASE_URL` ni `JWT_SECRET` en `app/`:

```bash
# Compila la aplicación apuntando a un servidor remoto con HTTPS.
cd app
CUENTAS_CLARAS_API_URL="https://cuentas-claras-server-dbo7.onrender.com" npm run tauri build
```

Las rutas de autenticación y funciones compartidas están documentadas en [openapi.yaml](openapi.yaml). Para ejecutar las pruebas del servidor y las de PostgreSQL, desde la raíz y después de cargar `server/.env`:

```bash
cargo test --manifest-path server/Cargo.toml
cargo test --manifest-path server/Cargo.toml -- --ignored --test-threads=1
```

La prueba de registro y sesión se ejecuta en la suite normal y requiere PostgreSQL. Ella y las pruebas ignoradas requieren que `E5_TEST_DATABASE_URL` apunte a una base PostgreSQL dedicada de pruebas; crean y eliminan datos de prueba. No usar una base con datos personales. El servidor aplica las migraciones al iniciar.

En la aplicación Tauri, **Amigos y grupos** permite gestionar amistades, invitaciones y gastos compartidos. El servidor verifica la sesión, la membresía y la división; el libro personal permanece en el dispositivo. La sesión actual se conserva en memoria hasta cerrar la aplicación o sesión.

Comprobar desde cualquier terminal:

```bash
curl http://127.0.0.1:8000/ping
```

En la aplicación, abrir **Conexión con el servidor · Entrega 1 → Probar conexión**. El ping muestra estado, mensaje, versión, timestamp y latencia. Apagar Axum no impide usar las cuentas ni los movimientos.

### Interfaz web y build estático

`npm run dev`, desde `app/`, permite trabajar en la interfaz en `http://localhost:3000`. Abrirla solo en el navegador no permite comprobar los comandos Tauri ni SQLite local.

`npm run build`, desde `app/`, compila y comprueba TypeScript, y genera el frontend estático en `app/out/` (ruta desde la raíz). Este comando no genera el ejecutable de escritorio.

## Pruebas y demostración

En la [guía de pruebas](docs/pruebas/README.md) estan los comandos para correr las pruebas, lo que revisamos en cada una y cómo podemos repetir los ejemplos de las entregas pasadas. También explicamos dónde se guarda la bd local y cómo probar la aplicación sin conexión. Para la Entrega 9 añadimos las pruebas de categorías, presupuestos, valoraciones y sincronización de los eventos nuevos.

Para la entrega 10, la [guía de informes](docs/datos-graficas.md) incluye el respaldo anual de prueba y el tratamiento de tasas faltantes. Los resultados de instalación y actualización por plataforma se registran en [verificación de la entrega 10](docs/entrega-10-verificacion.md).

Las pruebas de dominio usan un repositorio en memoria. Las de persistencia y migración usan bases SQLite temporales; no reemplazan la base personal.

El archivo personal `cuentas_claras.sqlite` reside en `app_data_dir` de Tauri. La actualización desde el identificador antiguo conserva la base anterior y no sobrescribe un destino existente; ver la [guía de SQLite](docs/pruebas/README.md#6-sqlite-y-actualización-de-datos-existentes) y el [ADR 007](docs/adr/007-libro-local-compatible.md). No se deben borrar ni editar eventos para preparar las pruebas.

El [informe de verificación de las Entregas 2 y 3](docs/entregas-2-3-verificacion.md) conserva el historial de la integración y los resultados registrados en ese momento. El [informe del backend de Entrega 4](docs/entrega-4-backend.md) documenta requisitos, contratos Tauri, persistencia, consolidación, precisión decimal y verificaciones de tasas y patrimonio.

### Pruebas del backend

Desde la raíz del repositorio, ejecutar toda la suite Rust o filtrar los casos de tasas de cambio y patrimonio:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_tasas_cambio
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_patrimonio
```

El filtro `pruebas_tasas_cambio` ejecuta pruebas de validaciones, historial, anulación,
precisión, consolidación y reapertura de SQLite. La suite completa también
incluye cuentas y movimientos con monedas propias y las regresiones de las
Entregas 2 y 3. El filtro `pruebas_patrimonio` ejecuta **6 regresiones** de
gastos, ajustes históricos, precisión, contrato JSON y persistencia SQLite.
La [verificación de integración del backend](docs/entrega-4-integracion-backend.md)
detalla la resolución de conflictos y las comprobaciones actuales.

Las pruebas y flujos automatizados de respaldo y sincronización se describen en la [verificación de Entrega 8](docs/entrega-8-verificacion.md).

Si queremos correr solo las pruebas de la Entrega 8, hacemos lo siguiente desde la raíz del repositorio:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml --lib pruebas_respaldo_y_sincronizacion
```

Con estas pruebas revisamos que podamos exportar e importar los eventos sin perder ni repetir ninguno y que, al recuperar el libro, los saldos sigan siendo los mismos.

### Pruebas de la Entrega 9

Para esta entrega añadimos pruebas de las categorías, los presupuestos y las valoraciones de los gastos. También chequeamos que los libros de las entregas anteriores se puedan seguir usando y que los eventos nuevos se puedan exportar, importar y sincronizar.

Para correr estas pruebas desde la raíz del repositorio usamos:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml --lib pruebas_bd9
```

También podemos correrlas sin cargar Tauri:

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml pruebas_bd9
```

Esto nos sirve para probar la bd por separado, usando el mismo repositorio SQLite que usa la aplicación.

Las pruebas crean sus propios archivos SQLite temporales, así que no hace falta borrar ni modificar la bd personal del usuario.

En la [guía de pruebas de la Entrega 9](docs/pruebas/README.md#entrega-9-categorías-presupuestos-y-valoraciones) explicamos qué revisamos en cada prueba y cómo repetir los casos por separado.

## Formato

Desde `app/`, `npm run format` aplica Prettier y formato Rust a ambos paquetes. `npm run format:check` verifica sin modificar archivos y `npm run lint` ejecuta ESLint. La secuencia completa de comprobaciones está en la guía de pruebas.

## Estudiantes

- Maikel Delgado — `16-10287` [@Maikelacho](https://github.com/Maikelacho)
- Gabriel Orejarena — `18-10292` [@Arnold-Wesker](https://github.com/Arnold-Wesker)
- Keyber Sequera — `16-11120` [@keybersequera8](https://github.com/keybersequera8)
- Gabriel De Ornelas — `15-10377` [@gabodornelas](https://github.com/gabodornelas)
- Elías El Jaovich — `18-10641` [@ElJaovich](https://github.com/ElJaovich)
- Luis Isea — `19-10175` [@lmisea](https://github.com/lmisea)

## Licencia

Este proyecto está distribuido bajo la licencia [MIT](LICENSE).
