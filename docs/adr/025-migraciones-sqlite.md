# ADR 025: Migraciones de SQLite

## Estado

Implementada.

## Contexto

Hasta ahora creábamos las tablas al abrir la bd, pero no llevábamos un control de la versión de su esquema.

## Decisión

Usamos PRAGMA user_version para guardar la versión de la bd y dividimos la creación de las tablas en 3 migraciones.

Al abrir la bd revisamos su versión y aplicamos las migraciones que falten dentro de una misma transacción. Si alguna falla, no guardamos los cambios. Tampoco permitimos abrir una versión más reciente que la que reconoce la aplicación.

## Alternativas consideradas

Podíamos seguir creando las tablas como antes o crear otra tabla para guardar la versión, pero SQLite ya nos permite hacer esto con user_version.

## Consecuencias

Podemos actualizar la estructura de la bd sin perder los datos anteriores. Cuando necesitemos cambiarla de nuevo, tendremos que poner otra migración.
