# ADR 023: Comparación entre períodos

## Estado

Implementada.

## Contexto

Podemos ver los ingresos, gastos y patrimonio en un rango de fechas, pero no podemos comparar directamente los resultados de 2 períodos.

La idea es que el usuario pueda ver si sus ingresos o gastos aumentaron con respecto a otro período.

## Decisión

Usamos las consultas de informes que ya tenemos en Rust.

Consultamos los 2 períodos a partir del mismo libro y sacamos las diferencias, porcentajes y promedios mensuales.

El patrimonio se consulta al final de cada período.

Los porcentajes se calculan dividiendo la diferencia entre el valor absoluto del primer período. Si ese valor es 0, no calculamos el porcentaje.

Para hacer la gráfica usamos barras que se muestran desde React, pero sus valores y tamaños se calculan en Rust.

## Alternativas

Podíamos volver a recorrer los movimientos y calcular todos los montos desde cero, pero decidimos aprovechar las consultas que ya teníamos para no repetir esa parte del código.

## Consecuencias

No necesitamos agregar tablas, cambiar los eventos ni conectarnos al servidor.

Si falta alguna tasa de cambio, mostramos los montos originales por moneda y avisamos cuáles son las tasas que faltan.

Los promedios cuentan los meses incluidos en el rango, aunque alguno de ellos esté incompleto.