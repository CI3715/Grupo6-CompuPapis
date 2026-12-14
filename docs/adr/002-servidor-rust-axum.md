# ADR 002 - Servidor en Rust con Axum

## Estado

Aceptada e implementada (`server` `v1.2.0`, junto a Cuentas Claras `v1.2.0`).

## Contexto

Cuentas Claras necesita un servidor HTTP independiente para las funcionalidades compartidas entre usuarios.

## Decisión

El servidor será desarrollado en Rust utilizando Axum.

## Alternativas consideradas

- TypeScript con Hono.
- Python con FastAPI.

## Consecuencias

La aplicación y el servidor utilizan el mismo lenguaje para su núcleo.

El equipo debe manejar el modelo asíncrono utilizado por Axum y Tokio.

## Estado definitivo (v1.2.0)

- **Versiones definitivas:** Rust edición `2024`, Axum `0.8.9` sobre Tokio `1.53.2`, con migraciones SQL en PostgreSQL mediante `sqlx 0.8.6`.
- **Referencias relacionadas:** [ADR 003](003-base-datos-postgresql-neon.md), [ADR 005](005-arquitectura-hexagonal.md), [ADR 010](010-autenticacion-servidor-tauri.md) y [ADR 022](022-despliegue-servidor-https.md).
