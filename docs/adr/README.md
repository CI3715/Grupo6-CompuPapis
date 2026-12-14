# Architecture Decision Records

Este directorio registra decisiones arquitectónicas de Cuentas Claras. Cada ADR recoge contexto, decisión, alternativas y consecuencias. Los documentos retrospectivos describen el comportamiento implementado y distinguen los planes pendientes.



- [ADR 001: stack de la aplicación](001-stack-aplicacion.md)
- [ADR 002: servidor Rust con Axum](002-servidor-rust-axum.md)
- [ADR 003: PostgreSQL local y Neon](003-base-datos-postgresql-neon.md)
- [ADR 004: organización en monorepo](004-monorepo.md)
- [ADR 005: arquitectura hexagonal](005-arquitectura-hexagonal.md)
- [ADR 006: licencia MIT](006-licencia-mit.md)
- [ADR 007: libro local compatible y precisión monetaria](007-libro-local-compatible.md)
- [ADR 008: eventos e historial de tasas](008-tasas-eventos-e-historial.md)
- [ADR 009: patrimonio histórico y precisión decimal](009-patrimonio-historico-precision.md)
- [ADR 010: identidad en el servidor y sesión en Tauri](010-autenticacion-servidor-tauri.md)
- [ADR 011: gastos compartidos y división exacta](011-gastos-compartidos-exactos.md)
- [ADR 012: sincronización de gastos grupales al libro local](012-sincronizacion-libro-grupal.md)
- [ADR 013: cola offline e idempotencia de gastos grupales](013-cola-gastos-idempotencia.md)
- [ADR 014: cifrado autenticado para respaldos y sincronización personal](014-cifrado-respaldo-sincronizacion.md)
- [ADR 015: proyección y sincronización del libro personal](015-libro-personal-sincronizado.md)
- [ADR 016: gastos de grupo elegidos en cuentas distintas](016-gastos-de-grupo-en-cuentas-distintas.md)
- [ADR 017: gráficas de informes con SVG propio](017-graficas-svg-propio.md)
- [ADR 018: categorías, presupuestos y valoraciones en el libro local](018-categorias-presupuestos-y-valoraciones.md)
- [ADR 019: estado de las resoluciones de conflictos](019-estado-resoluciones-conflictos.md)
- [ADR 020: recuperación de sincronizaciones interrumpidas](020-recuperacion-sincronizacion.md)
- [ADR 021: sugerencias locales y presentación de avisos](021-sugerencias-y-avisos.md)
- [ADR 022: despliegue del servidor con HTTPS](022-despliegue-servidor-https.md)
- [ADR 023: comparación entre períodos](023-comparacion-periodos.md)
- [ADR 024: simplificación de deudas](024-simplificar-deudas.md)
- [ADR 025: gráfica del historial de tasas](025-grafica-historial-tasas.md)
- [ADR 026: integridad de SQLite](026-integridad-sqlite.md)
- [ADR 027: índices de PostgreSQL](027-indices-postgresql.md)
- [ADR 028: concurrencia en SQLite](028-concurrencia-sqlite.md)
- [ADR 029: migraciones de SQLite](029-migraciones-sqlite.md)
- [ADR 030: empaquetado multiplataforma, actualización de dependencias y distribución AppImage](030-empaquetado-distribucion-appimage.md)
- [ADR 031: vigencia de las tasas de cambio](031-vigencia-tasas.md)
- [ADR 032: separacion de los libros personales](032-separacion-libros.md)
- [ADR 033: fronteras de gastos, cambios y sincronización local](033-fronteras-backend.md)

## Documentación técnica complementaria

- [Informe final del proyecto (PDF)](../informe-final.pdf).
- [Manual de instalación y publicación](../instalacion.md).
- [Registro de deuda técnica](../deuda-tecnica.md).
- [Entrega 10: verificación de calidad, empaquetado e instalación](../entrega-10-verificacion.md).
- [Entregas 2 y 3: verificación del libro local](../entregas-2-3-verificacion.md).
- [Entrega 4: backend local de monedas, tasas y patrimonio](../entrega-4-backend.md).
- [Formato de exportación y reconstrucción del libro](../formato-exportacion.md).
- [Guía de usuario: cómo sincronizar con Git o con una carpeta](../guia-sincronizacion-personal.md).
- [Guía de pruebas](../pruebas/README.md).
