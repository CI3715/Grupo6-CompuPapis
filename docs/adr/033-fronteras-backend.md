# ADR 033 - Fronteras de gastos, cambios y sincronización local

## Estado

Aceptada. Concreta la dirección del [ADR 005](005-arquitectura-hexagonal.md).

## Contexto

Los controladores Axum de gastos grupales y cambios incrementales compartían archivos con los puertos y casos de uso. Sus modelos se declaraban en PostgreSQL, lo que obligaba a referenciar el adaptador desde la aplicación. El adaptador SQLite agrupaba cola, cursor y resolución de cuentas en el mismo archivo.

## Decisión

- Axum traduce peticiones y respuestas de gastos y cambios en `server/src/infraestructura/http`.
- La capa de aplicación es dueña de los puertos y sus datos de entrada y salida. PostgreSQL implementa esos puertos, conserva las consultas y traduce sus errores.
- SQLite mantiene sus transacciones y organiza la sincronización local en módulos para cola, cursor y resolución. Las reglas de conciliación del libro siguen en el dominio local. El núcleo organiza las operaciones de cuentas, movimientos y catálogo en módulos propios.
- Los casos de prueba extensos viven en módulos hermanos de la implementación.

## Alternativas consideradas

- Mantener archivos por contexto que mezclen puertos, HTTP y SQL. Reduce la cantidad de módulos, pero dificulta verificar quién depende de quién.
- Crear crates de servidor separados en el mismo cambio. Daría aislamiento de compilación, pero obliga a reorganizar todos los contextos y el arranque a la vez.

## Consecuencias

Se conservan los contratos HTTP y los eventos persistidos. El servidor sigue en un crate. Los contextos de autenticación, amistades y administración de grupos todavía requieren separar completamente sus adaptadores de sus casos de uso. La coordinación transaccional de la resolución sigue en SQLite.
