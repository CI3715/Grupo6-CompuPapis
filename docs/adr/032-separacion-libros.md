# ADR 032 - Separacion de los libros personales

## Estado

Propuesta para las correcciones de la Entrega 10.

## Contexto

Antes guardabamos el libro personal en un solo archivo SQLite. Aunque teniamos las tablas de grupos separadas por usuario, las cuentas y los movimientos seguian estando en el mismo libro y eso podia hacer que hubieran problemas cuando una persona cerraba sesion y luego entraba otra en el mismo dispositivo.

## Decision

Decidimos usar un archivo SQLite distinto para cada usuario y asi cada persona tiene sus cuentas, movimientos, configuracion, gastos pendientes y datos de sincronizacion en su propio libro. Tambien dejamos un libro para cuando se usa la aplicacion sin iniciar sesion.

Si el usuario ya tenia un libro de antes de esta correccion puede seguir usandolo pero para asociarlo a su cuenta primero debe indicar que los datos le pertenecen y vemos que no tenga tablas de otros usuarios. Si hallamos datos de varios usuarios no hacemos la asociacion ni borramos el archivo anterior.

Cuando vence la sesion dejamos abierto el libro para que se pueda seguir trabajando sin conexion. Si el usuario cierra sesion volvemos al libro local que no tiene un usuario asociado.

Tambien separamos los lotes de sincronizacion personal, configuraciones, secretos y carpetas donde se guardan los respaldos e informes, pero para los lotes seguimos usando los mismos mecanismos de Git, carpetas y cifrado que ya teniamos de antes.

## Alternativas

Podriamos guardar todos los libros en una sola bd y agregar el usuario a cada tabla y evento, pero tendriamos que modificar muchas de las consultas que ya tenemos y ver que todas tomen en cuenta al usuario y estaria el problema de saber a quien pertenecen los eventos anteriores.

## Consecuencias

No tenemos que cambiar los eventos ni borrar los libros anteriores. Cada archivo sigue funcionando con las migraciones de SQLite que ya tenemos.

Si varios usuarios compartieron un libro antes de esta correccion no podemos saber automaticamente a quien pertenece cada evento. En ese caso conservamos el libro para que se puedan revisar y recuperar sus datos.

Los dispositivos deben estar actualizados antes de sincronizar los nuevos libros. Cada usuario debe tener su propio destino de sincronizacion y su propia frase de paso.
