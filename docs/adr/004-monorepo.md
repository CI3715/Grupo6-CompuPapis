# ADR 004 - Organización en monorepo

## Estado

Aceptada.

## Contexto

El proyecto contiene una aplicación cliente, un servidor y documentación que evolucionarán conjuntamente.

## Decisión

Se utilizará un único repositorio con las carpetas principales:

- `app/`
- `server/`
- `docs/`

## Alternativas consideradas

- Repositorios separados para aplicación y servidor.

## Consecuencias

La aplicación, el servidor y la documentación pueden versionarse y revisarse conjuntamente.

Las fronteras arquitectónicas deben mantenerse explícitas dentro del repositorio.

## Workspace Rust del cliente

El manifiesto `app/Cargo.toml` agrupa el ejecutable Tauri, dominio, aplicación y las pruebas de SQLite. Comparten `app/Cargo.lock` y `app/target/`. El servidor conserva su propio manifiesto y lockfile para desplegarse de forma independiente. Los workflows deben resolver los artefactos desde el directorio del workspace correspondiente.
