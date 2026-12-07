# ADR 018 - Categorías, presupuestos y valoraciones en el libro local

## Estado

Implementada en feat/bd9 para la Entrega 9, falta integrarlo con el resto del equipo.

## Contexto

En las entregas anteriores guardábamos las categorías por su nombre y teníamos un solo nivel de categorías. Ahora necesitamos manejar categorías y subcategorías, ponerles presupuestos y poder consultar cuánto se ha gastado en cada una.

Uno de los problemas que tenemos es que, si cambiamos el nombre de una categoría, los movimientos que ya estaban guardados pueden seguir teniendo el nombre anterior. Tampoco podemos modificar esos movimientos porque los eventos del libro son inmutables.

Con los presupuestos pasa algo parecido, porque necesitamos saber qué límite tenía una categoría en un mes anterior aunque luego el usuario haya cambiado el monto o quitado el presupuesto.

También está el problema de las tasas de cambio. Si registramos una tasa nueva, no debería cambiar el valor de un gasto que ya habíamos calculado con otra tasa.

Todo esto tiene que servir sin conexión y sin tener que mandar los datos personales al servidor.

## Decisión

### Categorías y subcategorías

Seguimos usando el libro de eventos que ya teníamos en SQLite. En vez de identificar las categorías solo por el nombre, ahora usamos un id que se queda igual aunque la categoría cambie de nombre.

Guardamos los siguientes eventos:

- `CategoriaJerarquicaCreada`
- `CategoriaRenombrada`
- `CategoriaArchivada`
- `CategoriaEliminada`

Para saber si una categoría es principal o una subcategoría usamos el campo `padre_id`. Solo permitimos 2 niveles y las subcategorías deben ser del mismo tipo que su padre.

La idea es que, cuando cambiamos el nombre de una categoría, podamos buscarla por su id y mostrar el nombre nuevo sin tener que cambiar los movimientos anteriores.

Si archivamos una categoría, dejamos de ofrecerla para movimientos nuevos, pero dejamos los gastos que ya tenía. Si tiene subcategorías, estas también quedan archivadas.

Solo se puede eliminar una categoría si ni ella ni sus subcategorías tienen movimientos o presupuestos anteriores, pero incluso en ese caso no borramos sus eventos de la bd, sino que guardamos otro evento que indica que fue eliminada.

Si al sincronizar 2 dispositivos hallamos categorías hermanas con el mismo nombre pero con ids distintos, conservamos ambas y las marcamos como duplicadas.

### Presupuestos

Para los presupuestos usamos 3 tipos de eventos:

- `PresupuestoDefinido`
- `PresupuestoCambiado`
- `PresupuestoQuitado`

En cada presupuesto guardamos el id de la categoría, el monto, la moneda, el porcentaje de aviso y el mes a partir del cual se aplica.

No hace falta guardar una copia del presupuesto cada mes, porque podemos consultar el último cambio que del mes que queremos revisar.

Si el usuario cambia el presupuesto en diciembre, por ejemplo, podemos seguir consultando el límite que tenía en noviembre.

Para revisar los gastos de un mes tomamos en cuenta la fecha de cada gasto y su monto luego de aplicar los ajustes y también podemos incluir los gastos de las subcategorías y de grupo.

Los ingresos y las transferencias no cuentan como gastos del presupuesto.

Los montos y las tasas se manejan con decimales exactos en Rust para asi no perder precisión al hacer las operaciones.

### Tasas y valoraciones

Seguimos guardando las tasas con los eventos `TasaRegistrada` y `TasaEliminada`, pero también tenemos el evento `ValoracionGastoFijada`.

Este nos sirve para saber que tasa usamos al valorar un gasto en otra moneda.

Guardamos el id del gasto, la moneda en la que lo estamos valorando y el id de la tasa que se usa, pero no hace falta volver a guardar el valor de la tasa porque ya tenemos esos datos en el libro.

Cuando buscamos una tasa vemoss cuáles estaban disponibles al registrar el gasto y cuáles eran aplicables a su fecha, siguiendo las reglas de conversión que ya teníamos.

Si no había ninguna tasa que sirviera, buscamos la primera que se haya registrado luego y que sea aplicable a la fecha del gasto. Mientras no haya una tasa válida, no hacemos la conversión.

Cuando guardamos la valoración, seguimos usando esa misma tasa aunque luego se registre otra o se elimine la que usamos.

Por ejemplo, si gastamos 30 USD y usamos una tasa de 887 VES por dólar, el gasto vale 26610 VES, pero ya si luego registramos una tasa de 900 VES, ese gasto sigue valiendo 26610 VES.

El id de la valoración depende del id del gasto y de la moneda en la que lo estamos valorando y así evitamos guardar varias valoraciones para el mismo gasto en una misma moneda.

Lo que hacemos es usar la fecha y el id del dispositivo que registro la tasa, asi si 2 dispositivos usan la misma tsa para un gasto, se geenra el mismo evento en ambos.

### Compatibilidad con los libros anteriores

No queremos que los usuarios pierdan los movimientos que registraron en las otras entregas al empezar a usar las categorías nuevas, por eso, para las categorías viejas generamos un id a partir de su nombre original y su tipo, para asi poder obtener el mismo id en varios dispositivos.

Los movimientos que no tienen `categoria_id` se siguen leyendo a partir de la categoría que tenían guardada.

También dejamos la lectura de los formatos anteriores de movimientos y ajustes que ya usabamos en el ADR 007.

Si abrimos un libro antiguo que tiene gastos y tasas pero no valoraciones guardadas, entonces vemos si podemos completar las que faltan poniendo eventos nuevos.

En ninguno de estos casos hace falta modificar los eventos que ya estaban guardados.

### Base de datos y sincronización

Seguimos usando la misma tabla `eventos_libro` de SQLite. Añadimos un índice por tipo de evento para poder consultar los eventos que necesitamos sin tener que traer siempre todo el libro.

Las reglas de categorías, presupuestos y valoraciones están en el dominio y el repositorio lee y guarda los eventos.

Al guardar los eventos nuevos revisamos que los datos sean válidos y que se pueda reconstruir el libro. Las escrituras relacionadas se hacen en una misma transacción para que no queden datos guardados a medias si ocurre un error.

Los eventos nuevos también estan en los respaldos y en lotes de sincronización de la entrega 8.

Seguimos usando la versión 1 del formato de exportación y el mismo mecanismo de cifrado que ya teníamos, pero la información personal se deja fuera del servidor de Cuentas Claras.

Los campos de cada evento y la forma en que generamos los ids están explicados en [el formato de exportación](../formato-exportacion.md).

## Alternativas consideradas

### Seguir identificando las categorías por su nombre

El problema de seguir usando los nombres es que pueden cambiar y podemos tener subcategorías con el mismo nombre dentro de categorías distintas.
Por eso es mejor usar un id que no cambie al renombrar una categoría.

### Modificar los movimientos anteriores

Podíamos recorrer todos los movimientos y cambiarles la categoría cada vez que se modificara su nombre, pero no usamos esta opción porque tendríamos que modificar eventos que ya estaban guardados y perderíamos parte del historial original del libro.

### Guardar solamente el presupuesto actual

Otra opción era guardar un solo presupuesto por categoría e ir cambiando su monto cada vez que el usuario lo modificara, pero el problema es que luego no podríamos saber cuál era el límite de los meses anteriores, por eso guardamos los cambios del presupuesto como eventos.

### Calcular los gastos con las tasas que estén activas

Si buscamos una tasa entre las que tenemos activas cada vez que consultamos un gasto, su valoración puede cambiar cuando añadimos o eliminamos una tasa y justamente para evitar esto guardamos la referencia a la tasa que usamos para ese gasto.

### Crear tablas separadas como fuente de los datos

También podíamos guardar las categorías, presupuestos y valoraciones en tablas que se fueran actualizando directamente, pero preferimos seguir usando los eventos como fuente de los datos porque ya tenemos la exportación, la reconstrucción del libro y la sincronización funcionando a partir de ellos y así no necesitamos mantener otra fuente de datos que pueda quedar distinta a lo que tenemos guardado en los eventos.

## Consecuencias

Con estos cambios podemos revisar las categorías y sus presupuestos sin perder los datos de las otras entregas.

Renombrar una categoría no cambia los montos de sus movimientos ni los saldos de las cuentas.

También podemos revisar los límites de los otros meses y dejar la valoración de los gastos aunque las tasas cambien.

Como seguimos guardando los cambios con eventos, el libro va creciendo con el tiempo. También tenemos que revisar más datos al reconstruirlo, sobretodo cuando hay gastos con valoraciones en varias monedas.

Para corroborar que los cambios no afectan lo que ya estaba guardado pusimos pruebas con SQLite real, donde cerramos y volvemos a abrir el libro, revisamos los movimientos originales y chequeamos sus saldos.

También tenemos pruebas de presupuestos por mes, cambios de tasas, importaciones repetidas y sincronización entre 2 libros.

## Pendientes

Falta integrar las consultas de presupuestos y valoraciones con el código que calcula los avances, informes y avisos.

Respecto a los gastos de grupo, nuestra parte puede leer el campo `categoria_id` y usar "Otros gastos" cuando no tiene una categoría asignada, pero aun falta integrar esto con la selección de categorías personales para los grupos, para que solo afecte a los gastos que se descarguen luego.

También puede pasar que antes de sincronizarse los 2 dispositivos hayan usado tasas distintas para un mismo gasto. De momento cada uno se queda con la tasa que uso y avisamos del problema, pero aun falta hacer que los 2 acaben usando la misma tasa.

## Archivos relacionados

- `app/crates/dominio/src/eventos_e9.rs`
- `app/crates/dominio/src/categorias_historicas.rs`
- `app/crates/dominio/src/consultas_movimientos.rs`
- `app/crates/dominio/src/consultas_presupuestos.rs`
- `app/crates/dominio/src/consultas_gastos.rs`
- `app/crates/dominio/src/valoraciones_gastos.rs`
- `app/crates/aplicacion/src/consultas_categorias.rs`
- `app/crates/aplicacion/src/valoraciones_gastos.rs`
- `app/crates/aplicacion/src/fusion_eventos.rs`
- `app/src-tauri/src/infraestructura/sqlite_repo.rs`
- `app/src-tauri/src/pruebas/cuentas_y_movimientos/pruebas_bd9.rs`

## ADR relacionados

- [ADR 005 - Arquitectura hexagonal](005-arquitectura-hexagonal.md)
- [ADR 007 - Compatibilidad del libro local](007-libro-local-compatible.md)
- [ADR 008 - Eventos e historial de tasas](008-tasas-eventos-e-historial.md)
- [ADR 014 - Cifrado de respaldos y sincronización](014-cifrado-respaldo-sincronizacion.md)
- [ADR 015 - Sincronización del libro personal](015-libro-personal-sincronizado.md)
- [ADR 016 - Gastos de grupo en cuentas distintas](016-gastos-de-grupo-en-cuentas-distintas.md)

Las consultas de tasas activas del ADR 008 siguen igual, o que cambia con este ADR es como conservamos la tasa usada para valorar un gasto.