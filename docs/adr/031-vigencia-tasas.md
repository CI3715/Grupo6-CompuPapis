# ADR 031 - Vigencia de las tasas de cambio

## Estado

Implementación hecha tomando en cuenta las correcciones de la Entrega 10.

## Contexto

Antes guardábamos una sola fecha para cada tasa de cambio, tal que al revisar una fecha posterior podíamos seguir usando esa tasa aunque ya no fuera del período consultado.

También tenemos libros que se crearon antes de poner esta corrección, por lo que no queremos perder las tasas que ya tenía el usuario.

## Decisión

Seguimos guardando las tasas como eventos TasaRegistrada dentro del libro local.

Usamos la fecha que ya teníamos como inicio de vigencia y agregamos vigenteHasta para guardar la fecha final cuando el usuario la indique.

La fecha del gasto o consulta debr estar en ese período, incluyendo el primer y último día.

Si hay varias tasas vigentes del mismo par usamos la que tenga el inicio más reciente. Si tienen el mismo inicio usamos la que se registró después.

Seguimos buscando primero la tasa directa y luego la inversa. Si no hallamos ninguna que sirva avisamos que falta una.

Las tasas anteriores que no tengan una fecha final siguen sirviendo como antes. Tampoco cambiamos las valoraciones que ya estaban guardadas.

## Alternativas consideradas

Crear otra tabla para guardar la vigencia de las tasas, pero habria que dejar los mismos datos en 2 sitios.

Modificar los eventos anteriores, pero perderíamos la inmutabilidad del libro.

## Consecuencias

No hace falta cambiar las tablas de SQLite ni borrar las tasas anteriores.

Los respaldos y la sincronización tienen las fechas de vigencia en los mismos eventos.

Los dispositivos que intercambien tasas con fecha final deben tener una versión que entienda este campo, porque las otras versiones no lo tomaban en cuenta.