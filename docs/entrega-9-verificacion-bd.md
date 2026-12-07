# Verificación de la bd de la Entrega 9

## Qué probamos

Para esta entrega pusimos pruebas para revisar que las categorías, presupuestos y valoraciones se guarden bien y que podamos seguir usando los libros de las entregas pasadas.

La idea era comprobar que los cambios que hagamos en las categorías o tasas no afecten los movimientos que ya tenemos guardados ni los saldos de las cuentas.

También revisamos qué pasa si hay algún error mientras guardamos o importamos eventos y si al sincronizar 2 libros se llegan a repetir los datos.

Las pruebas están en `app/src-tauri/src/pruebas/cuentas_y_movimientos/pruebas_bd9.rs` y los comandos para correrlas están en la [guía de pruebas](pruebas/README.md#entrega-9-categorías-presupuestos-y-valoraciones).

## Resultados de las pruebas

Primero compilamos el dominio, la aplicación y Tauri con los cambios de la Entrega 9 y la compilación no tuvo errores. Luego corrimos las pruebas del dominio y de aplicación por separado y no hubo fallos.

También creamos el crate `pruebas-bd` para correr las pruebas de la bd sin tener que cargar Tauri. Este usa los mismos archivos de SQLite, respaldo y sincronización que usa la aplicación.

| Pruebas | Resultado |
| --- | --- |
| Compilación del dominio, aplicación y Tauri | Sin errores |
| Pruebas del dominio | Sin fallos en los resultados registrados |
| Pruebas de aplicación | 6 pasaron y 0 fallaron |
| Primeras 12 pruebas de la bd de la Entrega 9 | 12 pasaron y 0 fallaron |
| Pruebas de la bd de la Entrega 9 | 13 pasaron y 0 fallaron |

Para correr las pruebas de la bd usamos:

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml --target-dir app/src-tauri/target --offline pruebas_bd9
```

Las 13 pruebas pasaron sin ningún fallo y tardaron 53.15 segundos en correr.

## Casos que tenemos cubiertos

### Categorías y movimientos anteriores

Creamos libros con movimientos que usan los formatos de las entregas previas y revisamos si podemos abrirlos con los cambios nuevos.

También tenemos pruebas donde cambiamos el nombre de las categorías y las archivamos, pero los movimientos y sus ids siguen iguales.

En la prueba del libro anterior tenemos una cuenta con un saldo de 82.50 USD. La idea es que ese saldo siga siendo el mismo al cambiar el nombre de la categoría, archivarla y volver a abrir el libro.

También comparamos las filas que tenemos guardadas en SQLite para revisar que estos cambios solo agreguen eventos nuevos y no modifiquen los anteriores.

### Presupuestos

Probamos guardar un presupuesto de 100 USD para Octubre, cambiarlo a 160 USD en Noviembre y quitarlo en Diciembre.

Al volver a abrir el libro debemos poder consultar el límite que tenía cada mes sin perder el historial.

También probamos guardar presupuestos con montos, meses y porcentajes inválidos para ver que esos eventos no se guarden.

### Gastos y ajustes

Tenemos una prueba donde registramos un gasto de 20.50 USD y lo corregimos a 12.50 USD.

También registramos un gasto de grupo de 7.25 USD y revisamos las consultas de gastos del mes. Los ingresos y gastos de otros meses no pueden salir en esas consultas.

Asi tambien revisamos que el ajuste cuente para el mes en el que se hizo el gasto y no para el mes en el que lo corregimos.

### Tasas y valoraciones

Probamos un gasto de 30 USD con una tasa de 887 VES por dólar, con un valor en bs de 26610 VES. Luego registramos otras tasas y quitamos la tasa que usamos originalmente del catálogo. El gasto anterior debe seguir usando la tasa de 887 VES por dólar.

También tenemos pruebas para ver qué pasa cuando falta una tasa y cuando necesitamos hacer una conversión inversa.

### Transacciones de SQLite

Para ver qué pasa cuando ocurre un error al guardar datos usamos triggers de SQLite que hacen que algunas operaciones fallen.

En una prueba hacemos que falle el guardado de una valoración y revisamos que no quede guardado el gasto.

En otra hacemos que falle una importación luego de haber empezado a guardar los eventos, en ese caso revisamos que no quede guardada una parte de los eventos y que el libro siga como siempre, luego quitamos los triggers y volvemos a intentar las operaciones.

### Exportación e importación

Probamos exportar los 8 tipos de eventos nuevos de esta entrega en los archivos cifrados y sin cifrar.

También importamos el mismo archivo varias veces, incluso después de cerrar y volver a abrir el libro, para ver que no se guarden los mismos eventos de nuevo.

Si se recibe un evento con un id que ya tenemos pero con datos distintos, chequeamos si se informa del conflicto y si no se cambia el evento original.

### Sincronización

Para probar la sincronización usamos 2 archivos SQLite y una carpeta temporal compartida.

Hacemos cambios desde los 2 libros y los sincronizamos para ver que ambos tengan los mismos eventos, luego cerramos y abrimos los libros y hacemos otra sincronización. Como los 2 ya tienen los mismos eventos, no se deberían mandar ni recibir eventos nuevos.

## Limitaciones y cosas que faltan por revisar

Los resultados son de las pruebas de nuestro componente y no de toda la aplicación integrada.

Las consultas de presupuestos, gastos y valoraciones ya están conectadas con los cálculos de avance, informes y avisos en la integración posterior.

La integración posterior conecta los identificadores de categorías con la selección personal de categorías de grupo.

Si 2 dispositivos usan tasas distintas para valorar un mismo gasto antes de sincronizarse, cada uno guarda la valoración que tenía e informa del conflicto. Faltaria terminar el manejo de esos conflictos para que los 2 libros acaben teniendo la misma valoración.

Las pruebas de sincronización de esta entrega usan una carpeta compartida local.

Estos resultados corresponden a la ejecución histórica de BD; la verificación posterior de la integración se registra en [Entrega 9: verificación](entrega-9-verificacion.md).

## Documentos relacionados

- [Guía de pruebas](pruebas/README.md)
- [Formato de exportación](formato-exportacion.md)
- [ADR de categorías, presupuestos y valoraciones](adr/018-categorias-presupuestos-y-valoraciones.md)