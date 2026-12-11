# ADR 025: Gráfica del historial de tasas

## Estado

Implementada como funcionalidad extra.

## Contexto

En la pantalla de tasas podemos ver los valores registrados con sus fechas y fuentes, pero no tenemos una gráfica que nos permita ver cómo han cambiado esos valores con el tiempo.

## Decisión

Usamos los datos del historial de tasas que ya tenemos guardados en el dispositivo.

Desde Rust revisamos las tasas del par seleccionado, filtramos por fechas y sacamos los datos que necesitamos para dibujar la gráfica.

En React usamos SVG para mostrar los puntos y las líneas y ya debajo de la gráfica mostramos los valores originales, sus fechas y fuentes.

## Alternativas consideradas

También podíamos instalar una librería para hacer las gráficas, pero para este caso podemos la vamos a hacer con SVG.

## Consecuencias

No hace falta instalar otra dependencia ni tener conexión a Internet para consultar el historial.

Las tasas eliminadas no salen en la gráfica, pero sus eventos si se conservan en el libro.

La gráfica muestra los valores registrados, no calcula tasas nuevas ni modifica las que tenemos guardadas.