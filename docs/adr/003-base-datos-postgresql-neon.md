# ADR 003 - PostgreSQL para el servidor y Neon como proveedor administrado

## Estado

Aceptada la elección de PostgreSQL y Neon. El entorno local con Docker está implementado; Neon respondió a una consulta HTTPS y el servidor desplegado respondió a `/ping`. La conexión completa de la aplicación con Neon a través del servidor está pendiente de comprobación.

## Contexto

El servidor necesita persistencia de identidad y, en etapas posteriores, de relaciones y datos compartidos. El desarrollo y la Entrega 5 necesitan además una base accesible localmente y otra independiente para pruebas.

## Decisión

- Usar PostgreSQL en el servidor Rust. `DATABASE_URL` configura la conexión; el servidor ejecuta automáticamente las migraciones versionadas en `server/migrations/` (`001_usuarios.sql` a `015_indices_consultas.sql`, ver [ADR 027](027-indices-postgresql.md)) al iniciar y necesita permisos para crear tablas e índices.
- En desarrollo, `server/compose.yaml` arranca PostgreSQL 16 en `127.0.0.1:55432`, con volumen persistente y bases separadas para la aplicación y las pruebas de integración. Las credenciales de Compose son exclusivamente locales.
- Usar Neon como proveedor administrado para el despliegue HTTPS documentado en la [ADR 022](022-despliegue-servidor-https.md). Neon respondió a una consulta HTTPS de prueba; la autenticación completa desde la aplicación instalada aún debe comprobarse.
- Mantener cuentas financieras, movimientos, saldos y tasas personales en SQLite local; la autenticación del servidor no envía esos datos.

## Alternativas consideradas

- Usar solo un proveedor remoto durante el desarrollo: requiere red y credenciales compartidas incluso para pruebas locales.
- MongoDB Atlas, Turso o Supabase PostgreSQL: no son la elección actual del proyecto.

## Consecuencias

El equipo puede desarrollar sin Neon y ejecutar la prueba de integración en una base separada. PostgreSQL local requiere Docker o una instalación compatible; un volumen persistente no equivale a una estrategia de respaldo. El despliegue requiere gestión de credenciales y verificación de extremo a extremo. Ver [README](../../README.md#servidor-opcional-conexión-y-autenticación) y [ADR 010](010-autenticacion-servidor-tauri.md).
