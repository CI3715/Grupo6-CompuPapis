# ADR 032 - Separacion de los libros personales

## Estado

Propuesta para las correcciones de la Entrega 10.

## Contexto

Antes teniamos un solo archivo SQLite para guardar las cuentas y los movimientos. El problema era que si alguien cerraba sesion y entraba otra persona en el mismo dispositivo se podian acabar mezclando los gastos de los 2.

## Decision

Ahora usamos un archivo SQLite para cada usuario y dejamos otro libro para cuando se usa la app sin iniciar sesion y asi cada usuario tiene sus propias cuentas, movimientos y datos de sincronizacion.

Si alguien ya tenia un libro de antes puede indicar que ese libro le pertenece. Antes de asociarlo vemos que no tenga tablas de otros usuarios. Si hallamos datos de otros usuarios dejamos el archivo anterior como esta y no lo abrimos al entrar sin sesion.

Si se vence la sesion dejamos el libro abierto para que el usuario pueda seguir usando sus cuentas sin conexion. Si cierra sesion volvemos al libro local.

Tambien separamos los lotes de sincronizacion, secretos, respaldos e informes. Seguimos usando Git, carpetas y el cifrado que ya teniamos.

## Alternativas

Otra opcion era seguir usando una sola bd y agregar el usuario a cada tabla, pero tendriamos que cambiar muchas de las consultas que ya tenemos.

## Consecuencias

No tenemos que borrar ni cambiar los eventos anteriores. El problema es que si antes se mezclaron los gastos de varias personas no sabemos directamente de quien era cada gasto.

Por eso tampoco asociamos los lotes viejos de forma automatica. Si sabemos de quien son los datos podemos recuperarlos con los respaldos que ya tenemos.

Cada usuario debe tener su propio destino de sincronizacion y su propia frase de paso asi se evita mezclar los libros en la app, pero eso no impide que alguien con acceso a los archivos del dispositivo pueda abrirlos.