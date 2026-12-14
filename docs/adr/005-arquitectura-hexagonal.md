# ADR 005 - Arquitectura hexagonal

## Estado

Aceptada. El [ADR 033](033-fronteras-backend.md) documenta la separación posterior de los adaptadores de gastos, cambios y sincronización local.

## Contexto

La guía técnica del proyecto exige separar las reglas de negocio de detalles externos como bases de datos, red e interfaz.

## Decisión

El sistema seguirá una arquitectura hexagonal basada en dominio, aplicación, puertos, adaptadores e infraestructura.

## Alternativas consideradas

- Arquitectura organizada únicamente por tecnología.
- Acceso directo desde la lógica de negocio a infraestructura.

## Consecuencias

Las dependencias deben apuntar hacia las capas internas.

La infraestructura implementará puertos definidos por la aplicación y no será conocida por el dominio.

## Estado de implementación

El workspace del cliente se declara en `app/Cargo.toml` y comparte `app/Cargo.lock` y `app/target/`.

- `app/crates/dominio` contiene eventos, reglas, proyecciones y puertos como `Reloj` y `GeneradorId`.
- `app/crates/aplicacion` contiene casos de uso y puertos de respaldo, sincronización, informes y otras funciones locales.
- `app/src-tauri/src/comandos` agrupa las entradas IPC por funcionalidad. `app/src-tauri/src/lib.rs` conecta los comandos y el estado de Tauri.
- `app/src-tauri/src/infraestructura` implementa SQLite, HTTP, reloj, identificadores, respaldo cifrado, CSV y transportes de sincronización. El adaptador SQLite se divide en eventos, libros, migraciones, integridad, sugerencias y sincronización.
- `app/crates/pruebas-bd` reutiliza adaptadores reales para probar SQLite sin compilar Tauri.

El estado actual de las fronteras del servidor y del adaptador SQLite se describe en el [ADR 033](033-fronteras-backend.md).

Para inspeccionar los límites del núcleo local:

```fish
cargo tree --manifest-path app/Cargo.toml -p cuentas-claras-dominio --depth 1
cargo tree --manifest-path app/Cargo.toml -p cuentas-claras-aplicacion --depth 1
rg -n 'Utc::now|Uuid::new_v4' app/crates/dominio/src
rg -n 'pub trait|use axum|use sqlx' server/src
```
