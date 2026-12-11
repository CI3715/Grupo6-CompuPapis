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

- cuentas-claras-dominio: contiene modelos, eventos inmutables, proyecciones, reglas de negocio y los puertos `RepositorioEventos`, `Reloj`, `GeneradorId` e `HistorialSugerencias` (28 módulos internos en `v1.1.1`). Su manifiesto no incluye Tauri, SQLite, clientes de red ni llamadas directas a `Utc::now()` o `Uuid::new_v4()`.
- cuentas-claras-aplicacion: contiene los casos de uso y puertos de aplicación (`CifradorRespaldo`, `RepositorioFusion`, `AlmacenSecretos`, `RepositorioSincronizacionPersonal`, `TransporteSincronizacion`, `RepositorioCategoriaGrupo`, `RepositorioSugerencias`, `ArchivoResumenGrupo` y `RepositorioValoracionesGasto`) distribuidos en 24 módulos públicos. La transacción de fusión permanece en el adaptador SQLite.
- app/src-tauri: actúa como adaptador externo (69 comandos `#[tauri::command]`, SQLite en `infraestructura/sqlite_repo.rs` con `integridad.rs`, `migraciones.rs` y `sugerencias.rs`, cliente HTTP `reqwest`, cifrado y llavero), inyectando `RelojSistema` y `GeneradorUuid` explícitamente en los comandos locales.
- app/crates/pruebas-bd: crate auxiliar (`publish = false`) que reutiliza módulos de infraestructura vía `#[path]` para ejecutar pruebas de SQLite sin compilar Tauri.

En el servidor (server/), cada área expone puertos explícitos (pub trait), casos de uso independientes de HTTP/PostgreSQL, adaptadores sobre PgPool y pruebas unitarias con implementaciones falsas en memoria:

- auth: RepositorioIdentidad, ServicioPassword (Argon2) y ServicioToken (JWT), con validación y criptografía separadas de las rutas HTTP.
- social: RepositorioSocial y casos de uso de búsqueda exacta y amistades.
- grupos: RepositorioGrupos y casos de uso de grupos, membresías y aislamiento.
- gastos y sincronizacion: RepositorioGastos (con idempotencia) y RepositorioSincronizacion (GET /cambios), movidos fuera de server/src/main.rs, que queda dedicado al arranque y la composición de rutas.

El dominio se organiza en los módulos `valores`, `eventos`, `proyeccion` y `patrimonio`. Los casos de uso de respaldo y del motor de sincronización están en el crate de aplicación, detrás de puertos; SQLite, cifrado, Git, carpeta y llavero se conectan como adaptadores externos.

Resolución de gastos de grupo en cuentas distintas (ADR 016):

- Dominio: los datos de la resolución (`DatosGastoDeGrupoCuentaResuelta`), `id_evento_gasto_grupo`, la validación del tipo y la proyección (una aplicación por gasto del servidor y aplicación de resoluciones) están en `cuentas-claras-dominio`, sin dependencias de SQLite ni de Tauri.
- Aplicación: `preparar_fusion` (`cuentas-claras-aplicacion`) marca como `resuelto` los conflictos de gastos de grupo que tienen resolución.
- Adaptador: `sqlite_repo.rs` crea el gasto (`aplicar_lote_cambios`, `elegir_cuenta_grupo`) y registra la resolución (`resolver_cuenta_gasto_grupo`, `resolver_conflicto_gasto_grupo`); `lib.rs` expone el comando Tauri.

Separaciones que siguen pendientes:

- La resolución se arma, se valida y se guarda dentro del adaptador SQLite; no existe un caso de uso en `cuentas-claras-aplicacion` ni un puerto para ella. El comando Tauri llama directamente al repositorio concreto.
- `resolver_cuenta_gasto_grupo` usa `Utc::now()` y `Uuid::new_v4()` directamente, en lugar de los puertos `Reloj` y `GeneradorId`. La verificación de `grep` de abajo solo cubre el crate de dominio.
- Siguen existiendo dos implementaciones de gastos de grupo: la usada por la aplicación (`cuentas_grupos`, `pendientes_aplicar`) y el módulo `entrega7_local` (`grupo_cuentas`, `partes_pendientes`, `construir_evento_gasto_grupo`), con su propio esquema y ids aleatorios. Según una búsqueda de usos, solo lo invocan sus propias pruebas. Queda registrado como deuda técnica **D-001** en [docs/deuda-tecnica.md](../deuda-tecnica.md).
- La auditoría de cierre de la Entrega 10 sobre el árbol de dependencias está documentada en [docs/entrega-10-verificacion.md](../entrega-10-verificacion.md).


Para verificar la regla de dependencia y los puertos desde la raíz:

    cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-dominio --depth 1
    cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-aplicacion --depth 1
    grep -rn "pub trait " server/src/
    grep -rn "Utc::now\|Uuid::new_v4" app/crates/dominio/src/
