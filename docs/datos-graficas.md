# Datos para las graficas

Las consultas estan en `app/crates/aplicacion/src/datos_graficas.rs`, al final es que el frontend reciba los montos que ya sacamos en Rust y no deba volver a calcularlos.

| Comando que espera el front | Funcion se que puede llamar desde Tauri |
| --- | --- |
| `consultar_informe_patrimonio` | `consultar_grafica_patrimonio` |
| `consultar_informe_gastos` | `consultar_grafica_gastos` |
| `consultar_informe_evolucion` | `consultar_grafica_evolucion` |

Las 3 reciben el repositorio, `desde`, `hasta`, `cuenta_id` y `hoy`. En el front se sigue pasando `desde`, `hasta` y `cuentaId`. Si las fechas no se indican entonces se usa el rango por defecto de cada informe. `hoy` lo pasa el backend, no es un filtro del front.

Los montos van como texto decimal con punto, sin simbolos ni separadores de miles y si un monto es 0 sigue siendo un dato, si llega a faltar una tasa el valor va como `null` y no debe dibujarse como 0. Para saber si no hay datos usamos `sinDatos`, no revisamos si todos los montos son 0 o nulos.

Ahora tambien tomamos en cuenta el inicio y el fin de vigencia de las tasas. Para los ingresos y gastos usamos la tasa segun el dia de cada movimiento y para el patrimonio usamos la del dia que estamos reviando o la del cierre del mes. Si la tasa ya vencio avisamos que falta una para esa fecha y dejamos los montos en su moneda original.

Al registrar la tasa que faltaba podemos volver a revisar los informes, pero sin cambiar el valor de los movimientos que ya tenian una tasa guardada, esto tambien pasa en los presupuestos, los archivos CSV y la comparacion entre periodos, pues todos deben mostrar los mismos montos cuando revisamos los mismos datos.

## Patrimonio

- `monedaBase`, `evolucion`: un punto por cierre con `mes`, `fecha`, `valor`, `tasaFaltante` y `faltantes`.
- `saldoAlFinal`: el saldo hasta la fecha final, que puede ser un dia que no cierra el mes.
- `porCuenta`, `porMoneda`: los saldos de esa fecha, en la moneda original (`saldo`) y en moneda base (`valor`). En `porMoneda` tambien va la tasa que se uso y si fue inversa.
- `monedas`: catalogo para mostrar los simbolos y decimales.

## Gastos

- `monedaBase`, `desde`, `hasta`, `total`, `categorias`: cada categoria tiene `id`, `nombre`, `total`, `subcategorias`, `presupuesto` y `estadoPresupuesto`.
- `detallePresupuesto`: el limite y lo gastado en la moneda del presupuesto, con su estado y las tasas que falten, solo ponemos el limite en `presupuesto` si esta en la misma moneda base, pero ya si es de otra moneda lo mostramos aparte, no en la misma escala de la grafica.
- `limitesPorMes`: los limites originales de cada mes. No sumamos presupuestos de meses distintos. Si `presupuestosAplicables` es falso no comparamos el gasto del rango con un limite mensual.
- `faltantes`, `faltantesPorMes`, `faltantesPresupuestos`: si falta una tasa para el presupuesto eso no quiere decir que no se pueda calcular el gasto.
- `subtotalesPorMoneda`: los subtotales originales aunque no tengamos todas las tasas.

## Evolucion

- `monedaBase`, `decimalesBase`, `totalIngresos`, `totalGastos`, `totalNeto`.
- `meses`: cada uno trae `mes`, `desde`, `hasta`, `ingresos`, `gastos`, `neto`, `cantidadMovimientos`, `porMoneda`, `tasaFaltante` y `faltantes`.

En patrimonio y evolucion dejamos `tasaFaltante` para el primer aviso que ya espera el front, pero tambien mandamos todos los avisos en `faltantes` para que no se pierda ninguno, pero si el monto es `null` por falta de una tasa mostramos el aviso en vez de esconder el mes.

## Informes sin conexion

Los informes leen los eventos que tenemos guardados en SQLite. No hace falta iniciar sesion ni consultar al servidor para verlos. Las tasas y las partes de gastos de grupo que ya se aplicaron tambien salen de ese mismo libro y lo que queda en cola o pendiente de aplicar no lo contamos como gasto hasta que llegue a quedar guardado en el libro personal.

Para probarlo en la app, primero guardamos algunos movimientos y recibimos una parte de un gasto de grupo, luego cerramos la app, quitamos la conexion y la volvemos a abrir. Revisamos las 3 graficas con el mismo rango y la misma cuenta, guardamos otro movimiento personal y vemos si cambian los montos, al final la idea es que podamos chequear todo lo que tenemos guardado sin sincronizar y que lo que esta pendiente no se pierda ni repita cuando regrese la conexion.

## Respaldo para probar las graficas

En `tools/generar_respaldo_informes.mjs` dejamos un script que arma un libro de prueba sin usar la bd personal. Tiene datos desde Diciembre de 2025 hasta Noviembre de 2026, con cuentas en dolares y euros, ingresos, gastos, subcategorias, presupuestos, un ajuste, una transferencia y una parte de grupo.

Desde la raiz del repo podemos generar los 2 archivos con estos comandos:

```cmd
node tools/generar_respaldo_informes.mjs "..\respaldo-informes.ndjson"
node tools/generar_respaldo_informes.mjs "..\respaldo-informes-sin-tasa.ndjson" sin-tasa
```

Son datos inventados y los archivos salen sin cifrar, en la carpeta que contiene el repo. No se sobrescribe un archivo que ya exista. Cada vez que armamos uno nuevo se crean ids nuevos, asi que para probar una importacion repetida usamos el mismo archivo, no volvemos a generarlo.

Importamos cada respaldo en un libro de prueba distinto y ponemos el rango del 01/12/2025 al 30/11/2026. En el primero tenemos las tasas de los 12 meses y en el otro falta la de Diciembre de 2025. En este ultimo debemos ver el aviso de EUR a USD, no un monto inventado. Para revisar el presupuesto elegimos un mes completo o desde el primer dia del mes actual hasta hoy, con todas las cuentas. Si necesitamos un respaldo cifrado usamos la opcion de exportar de la app despues de importar los datos de prueba.

## Revisar los datos despues de importar

La prueba `importar_respaldo_anual_y_consultar_informes` genera los 2 archivos con Node en carpetas temporales, los importa en SQLite y revisa las 3 graficas, pero se ejecuta aparte de las pruebas normales porque necesita Node. La prueba `importar_respaldo_cifrado_con_valoraciones_y_datos_locales` ve que se mantengan las tasas de los movimientos y que no se pierdan los datos que ya tenia el libro.

## Al actualizar la app

Al instalar una version nueva usamos el mismo archivo `cuentas_claras.sqlite`. Si venimos de una version con el identificador `com.tauri.dev`, se copia el libro a la carpeta del identificador actual sin borrar el anterior ni pisar una BD que ya exista.

Para probar la actualizacion instalamos una version anterior, guardamos algunos movimientos, tasas y presupuestos y sacamos un respaldo, luego cerramos la app e instalamos la nueva version encima, sin desinstalar ni borrar los datos, despues volvemos a abrir y revisamos las cuentas y las 3 graficas con las mismas fechas. Tambien revisamos que los gastos pendientes sigan ahi y que podamos guardar otro movimiento, pero ojo, esto lo hacemos es en una instalacion de prueba, no en el libro personal.

## Pruebas de los informes

Para correr las pruebas de la bd usamos el crate `pruebas-bd`, que no necesita cargar Tauri. Desde la raiz del repo corremos:

```cmd
cargo test --release --manifest-path app/crates/pruebas-bd/Cargo.toml --target-dir app/src-tauri/target --offline pruebas_bd10 -- --include-ignored --test-threads=1 --nocapture
```

Con `--include-ignored` tambien corremos la prueba que genera los respaldos con Node y la de los 50000 movimientos y justamente esta mide cada informe por separado y falla si tarda 1 segundo o mas. No contamos el tiempo de armar el libro de prueba. Los resultados hay que sacarlos al correr las pruebas.