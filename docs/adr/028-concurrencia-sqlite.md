# ADR 028: Concurrencia en SQLite

## Estado

Implementada.

## Contexto

Puede pasar que alguien esté revisando el libro mientras se guardan movimientos o se sincronizan los gastos de grupo.

## Decisión

Activamos WAL para permitir lecturas mientras otra conexión está escribiendo. También ponemos un tiempo de espera de 5 segundos cuando la bd está ocupada, usamos synchronous FULL y transacciones Immediate en las escrituras que lo necesitan.

Si la bd sigue ocupada, mostramos un mensaje para que el usuario pueda volver a intentarlo.

Guardamos los cambios de cada lote de sincronización junto a su cursor en una misma transacción. En el último lote también guardamos la fecha de sincronización exitosa. Además, evitamos que el cursor retroceda.

## Alternativas consideradas

Podíamos dejar el modo anterior de SQLite o guardar los cambios de sincronización por separado, pero esto podría dejarnos con datos incompletos si ocurre algún error.

## Consecuencias

Podemos hacer lecturas mientras se guardan datos, aunque sigue siendo posible hacer una sola escritura a la vez.

Si falla una transacción, no se guardan cambios parciales de ese lote. WAL necesita archivos extra y synchronous FULL puede hacer que las escrituras tarden un poco más.