# ADR 005 - Arquitectura hexagonal

## Estado

Aceptada como dirección arquitectónica. La separación por capas debe seguir verificándose en cada módulo; este ADR no certifica conformidad completa.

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

El libro local separa su núcleo en dos crates independientes bajo app/crates/:

- cuentas-claras-dominio: contiene modelos, eventos inmutables, proyecciones, reglas de negocio y los puertos RepositorioEventos, Reloj y GeneradorId (desacoplados entre sí). Su manifiesto no incluye Tauri, SQLite, clientes de red ni llamadas directas a Utc::now() o Uuid::new_v4().
- cuentas-claras-aplicacion: contiene los casos de uso de monedas y tasas, la preparación de la fusión de eventos y el puerto de transporte de sincronización. La transacción de fusión permanece en el adaptador SQLite.
- app/src-tauri: actúa como adaptador externo (SQLite, comandos Tauri, red y llavero), inyectando RelojSistema y GeneradorUuid explícitamente en los comandos locales.

En el servidor (server/), cada área expone puertos explícitos (pub trait), casos de uso independientes de HTTP/PostgreSQL, adaptadores sobre PgPool y pruebas unitarias con implementaciones falsas en memoria:

- auth: RepositorioIdentidad, ServicioPassword (Argon2) y ServicioToken (JWT), con validación y criptografía separadas de las rutas HTTP.
- social: RepositorioSocial y casos de uso de búsqueda exacta y amistades.
- grupos: RepositorioGrupos y casos de uso de grupos, membresías y aislamiento.
- gastos y sincronizacion: RepositorioGastos (con idempotencia) y RepositorioSincronizacion (GET /cambios), movidos fuera de server/src/main.rs, que queda dedicado al arranque y la composición de rutas.

Los tipos y las reglas de identificación y orden de eventos están en el módulo `eventos` del dominio. Queda trabajo para dividir el resto del dominio y separar los casos de uso de respaldo y el motor de sincronización de sus adaptadores concretos.

Para verificar la regla de dependencia y los puertos desde la raíz:

    cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-dominio --depth 1
    cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-aplicacion --depth 1
    grep -rn "pub trait " server/src/
    grep -rn "Utc::now\|Uuid::new_v4" app/crates/dominio/src/