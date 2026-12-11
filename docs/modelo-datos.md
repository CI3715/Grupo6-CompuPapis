# Modelo de datos

El libro financiero vive en SQLite en cada instalación. PostgreSQL contiene identidad y datos sociales; no es una réplica de cuentas, movimientos, tasas ni saldos personales. Las definiciones vigentes se encuentran en `app/src-tauri/src/infraestructura/sqlite_repo/migraciones.rs`, `app/src-tauri/src/infraestructura/sqlite_repo.rs` y `server/migrations/`.

## SQLite local

| Tabla | Propósito y campos principales | Claves e índices |
| --- | --- | --- |
| `eventos_libro` | Eventos inmutables: `tipo`, `momento_registro`, `dispositivo_origen`, `datos_json` | PK `id`; índice `idx_eventos_libro_tipo`; triggers impiden actualizar y borrar |
| `config_local` | Configuración del dispositivo (`clave`, `valor`) | PK `clave` |
| `cuentas_grupos`, `monedas_grupos`, `categorias_grupos` | Preferencias locales por grupo | PK `grupo_id` en cada tabla |
| `pendientes_aplicar` | Partes recibidas que esperan aplicación (`gasto_id`, `grupo_id`, monto y fecha) | PK `id` |
| `cola_gastos` | Operaciones sociales pendientes, contenido, estado y motivo | PK `clave` |
| `estado_sincronizacion` | Estado local en pares clave/valor | PK `clave` |
| `sync_personal_lotes_leidos` | Lotes importados por destino y fecha | PK (`destino_clave`, `lote_clave`) |
| `sync_personal_eventos_enviados` | Eventos publicados por destino | PK (`destino_clave`, `evento_id`) |
| `sync_personal_conflictos` | Conflictos detectados y motivo | PK (`evento_id`, `tipo`) |
| `grupo_cuentas` | Cuenta y moneda elegidas para un grupo | PK `grupo_id` |
| `partes_pendientes` | Partes sociales pendientes de aplicar, con cursor y datos del gasto | PK `evento_servidor_id`; índice `idx_partes_pendientes_grupo` |
| `estado_sincronizacion_grupos` | Cursor y fecha de última sincronización | PK `id`, restringida a 1 |
| `eventos_grupo_aplicados` | Relación entre evento del servidor, movimiento y cuenta | PK `evento_servidor_id` |
| `cola_gastos_grupo` | Operaciones sociales para reenviar y motivo de rechazo | PK `id`; `idempotency_key` única; índice `idx_cola_gastos_estado_orden` |

Las tablas sociales anteriores corresponden a estructuras existentes distintas; no deben confundirse ni suponerse relacionadas mediante claves foráneas declaradas. Las cuentas, categorías, tasas y movimientos del libro se representan mediante eventos y proyecciones, no como tablas independientes en este esquema.

## PostgreSQL social

| Tabla | Propósito y campos principales | Claves e índices |
| --- | --- | --- |
| `usuarios` | Identidad, nombre, correo y hash de contraseña | PK `id`; nombre único e índice único sobre correo normalizado |
| `solicitudes_amistad` | Emisor, destinatario, estado y fechas | PK `id`; FK a usuarios; índice único parcial para solicitudes pendientes y otros índices de consulta |
| `amistades` | Pares de usuarios y fecha | PK `id`; FK a usuarios; par único e índice por segundo usuario |
| `grupos` | Nombre, moneda y creador | PK `id`; FK `creador_id` |
| `grupo_miembros` | Miembros, rol y estado de invitación | PK (`grupo_id`, `usuario_id`); FK a grupos y usuarios; índice por usuario |
| `gastos` | Concepto, monto, grupo, pagador y fecha | PK `id`; FK a grupo y pagador; índices por grupo y fecha |
| `gasto_participantes` | Parte del gasto asignada a cada usuario | PK (`gasto_id`, `usuario_id`); FK a gasto y usuario; índice por usuario |
| `eventos_usuario` | Eventos de partes de grupo para sincronización incremental | PK `id`; FK compuesta a participantes y FK a grupo; únicos (`usuario_id`, `posicion`) y (`usuario_id`, `gasto_id`) |
| `claves_gastos` | Idempotencia de creación de gastos | PK (`usuario_id`, `clave`); FK a usuario, grupo y gasto |

## Relaciones PostgreSQL

```mermaid
erDiagram
    usuarios ||--o{ grupos : crea
    usuarios ||--o{ grupo_miembros : participa
    grupos ||--o{ grupo_miembros : incluye
    usuarios ||--o{ gastos : paga
    grupos ||--o{ gastos : contiene
    gastos ||--o{ gasto_participantes : divide
    usuarios ||--o{ gasto_participantes : recibe
    gasto_participantes ||--o{ eventos_usuario : genera
    grupos ||--o{ eventos_usuario : identifica
    usuarios ||--o{ solicitudes_amistad : emite_o_recibe
    usuarios ||--o{ amistades : participa
    usuarios ||--o{ claves_gastos : utiliza
    grupos ||--o{ claves_gastos : identifica
    gastos o|--o{ claves_gastos : registra
```

La relación de `eventos_usuario` con `gasto_participantes` es una FK compuesta; el diagrama resume cardinalidades y no reemplaza las migraciones. Los identificadores usados en SQLite para representar objetos del servidor son referencias lógicas entre bases independientes, sin FK entre motores.
