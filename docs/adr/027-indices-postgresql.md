# ADR 027: Índices de PostgreSQL

## Estado

Implementada.

## Contexto

Mientras más usuarios y gastos de grupo tenemos, las consultas pueden tardar más en responder.

## Decisión

Pusimos los siguientes índices en la migración 015_indices_consultas.sql:

- idx_solicitudes_emisor_pendientes
- idx_solicitudes_destinatario_pendientes
- idx_amistades_usuario2
- idx_gastos_grupo_fecha

Los 2 primeros solo incluyen las solicitudes pendientes. También eliminamos idx_gastos_grupo porque el nuevo índice de gastos ya incluye el id del grupo.

La idea es comparar las consultas antes y después con EXPLAIN (ANALYZE, BUFFERS) y ver que sigan devolviendo los mismos datos.

## Alternativas consideradas

Podíamos dejar los índices que teníamos o agregar índices para más columnas, pero esto último ocuparía más espacio del necesario.

## Consecuencias

Buscamos mejorar el tiempo de las consultas sin cambiar sus resultados. Los índices ocupan espacio extra y también tienen un costo al guardar datos.