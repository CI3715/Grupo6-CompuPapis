# ADR 001 - Stack de la aplicación

## Estado

Aceptada e implementada (`v1.2.0`).

## Contexto

Cuentas Claras necesita una aplicación de escritorio con una interfaz web estática y un núcleo local encargado de la lógica y el acceso a recursos del sistema.

## Decisión

Se utilizará Next.js con TypeScript para la interfaz, Tauri 2 para empaquetar la aplicación y Rust para el núcleo local.

Next.js utilizará `output: "export"` y la comunicación entre la interfaz y Rust se realizará mediante comandos de Tauri con `invoke()`.

## Alternativas consideradas

- React con Vite.
- Tauri con TypeScript como núcleo.
- Electron.

## Consecuencias

La aplicación puede compartir una interfaz basada en tecnologías web manteniendo la lógica local en Rust.

La interfaz no puede utilizar API Routes, Server Actions ni depender de un servidor de Next.js en producción.

## Estado definitivo (v1.2.0)

- **Versiones definitivas:** Next.js `16.5.1` (`output: "export"`), React `19.3.0`, TypeScript `5.9.3`, Tailwind CSS `4.3.3`, Vitest `5.1.2` + Testing Library `16.3.3`, Tauri `2.12.1` (sin plugins externos `tauri-plugin-*`) y Rust edición `2024` (`rust-version = "1.90"`).
- **Referencias relacionadas:** [ADR 005](005-arquitectura-hexagonal.md), [ADR 007](007-libro-local-compatible.md), [ADR 017](017-graficas-svg-propio.md) y [ADR 030](030-empaquetado-distribucion-appimage.md).
