# ADR 026: Integridad de SQLite

## Estado

Implementada.

## Contexto

Puede pasar que al abrir la bd falte alguna tabla o que tengamos datos que no sean válidos. La idea es ver estos problemas antes de seguir trabajando con el libro.

## Decisión

Usamos PRAGMA integrity_check y comparamos la estructura de la bd con una que creamos en memoria. También revisamos los datos de sincronización, las partes pendientes y la cola de gastos.

Guardamos en config_local cuáles usuarios ya tienen sus tablas completas, tal que si luego falta alguna, podamos detectar el problema.

Para los usuarios que aun tienen la estructura anterior de 5 tablas y no han sido registrados, permitimos crear la tabla de categorías de grupo.

## Alternativas consideradas

Podíamos crear automáticamente las tablas que falten o usar solo integrity_check, pero así podríamos dejar pasar algunos problemas.

## Consecuencias

Si vemos alguna inconsistencia mostramos un error en vez de modificar o borrar los datos.

En los libros antiguos que aun no han sido registrados no siempre podemos saber si una tabla se perdió o si nunca existió.