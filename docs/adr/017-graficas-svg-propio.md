# ADR 017: Gráficas de informes con SVG propio

**Estado**: Aceptada

**Fecha**: 2026-12-06

**Actualizada**: 2026-12-10 (ver «Actualización»; la decisión no cambia)

**Relacionados**: ADR 001, 005, 007 y 009; `docs/datos-graficas.md`; Especificación de Entrega 10 (informes de patrimonio, gasto por categoría y evolución mensual; filtros por fecha y cuenta; valores exactos consultables; uso a 360 px y sin conexión; los números los calcula el núcleo y la interfaz solo los dibuja).

## Contexto

La Entrega 10 agrega una pantalla de informes con tres gráficas: composición y evolución del patrimonio, gasto por categoría con su presupuesto, e ingresos, gastos y neto por mes. La especificación pide justificar la librería de gráficas en una ADR.

Restricciones que condicionan la elección:

- La aplicación funciona sin conexión: nada puede cargarse desde la red.
- La interfaz solo presenta (Guía Técnica, reglas de la interfaz): los montos llegan de Rust como texto decimal exacto y no se recalculan en el front.
- Un mes con tasa faltante no se dibuja: la gráfica debe cortar la línea en ese punto en lugar de unir los vecinos o dibujar cero.
- Uso a 360 px de ancho, y los valores exactos deben poder consultarse también en pantallas táctiles, sin depender del cursor.
- El estilo debe ser el de la aplicación: paleta índigo, tarjetas, badges y alertas existentes en `globals.css`.

Las gráficas necesarias son pocas y simples: barras horizontales, una línea y barras agrupadas con una línea encima.

## Decisión

Las gráficas se dibujan con **SVG propio**, sin dependencias nuevas.

### 1. Geometría separada del dibujo

`app/lib/graficas.ts` contiene funciones puras que calculan posiciones: barras proporcionales con soporte de negativos (`segmentosBarras`), puntos y trazo de la línea (`puntosLinea`, `trazoLinea`), barras agrupadas con escala común para ingresos, gastos y neto (`geometriaAgrupada`) y etiquetas de meses (`etiquetaMes`, `indicesEtiquetas`). Convierten los montos a número **solo para calcular posiciones**; el texto que se muestra sale siempre del valor exacto recibido, formateado con `formatearMontoLocal`.

### 2. Componentes de dibujo

`app/app/graficas.tsx` define `GraficaBarras`, `GraficaLinea`, `GraficaAgrupada` y `TablaValores`. Los nombres, montos y meses van en HTML y no dentro del SVG, para que se lean a 360 px aunque el SVG se escale.

### 3. Valores exactos

- En las gráficas de barras (composición del patrimonio y gasto por categoría) el monto exacto está escrito junto a cada barra.
- En las gráficas mensuales (evolución del patrimonio y evolución mensual) los valores aparecen al pasar el cursor y, además, en un desplegable «Ver valores exactos» con una tabla que a 360 px se muestra como lista. No se duplica la tabla donde la gráfica ya muestra los montos.

### 4. Tasa faltante y estados

Un valor `null` (tasa faltante) no se dibuja: la barra no aparece y la línea se corta. Un monto en cero es un dato válido y sí se dibuja. Rust entrega en `faltantes` todos los avisos de cada mes (`tasaFaltante` es solo el primero, por compatibilidad) y la interfaz los lista todos con `AvisoTasasFaltantes`. Mientras falta una tasa se muestran además los montos originales por moneda, sin convertirlos ni sumarlos.

El estado «sin datos» lo decide Rust con el campo `sinDatos` de cada informe. La interfaz no lo deduce mirando si los montos son cero o nulos, porque eso ocultaba meses con tasa faltante y saldos válidos de cero. Los estados de carga y de error usan las alertas existentes.

### 5. Contrato con el núcleo

La interfaz llama a `consultar_informe_patrimonio`, `consultar_informe_gastos` y `consultar_informe_evolucion` (`app/lib/informes.ts`) con `desde`, `hasta` y `cuentaId`; la fecha `hoy` la decide el backend. Los comandos de Tauri delegan en `app/crates/aplicacion/src/datos_graficas.rs` y el formato de cada respuesta está en `docs/datos-graficas.md`. Los montos, totales, estados del presupuesto y límites los calcula Rust.

Presupuestos: el límite se dibuja en la barra solo cuando está en moneda base; uno en otra moneda se muestra aparte, fuera de la escala de la gráfica. Si el rango abarca varios meses (`presupuestosAplicables` falso) el gasto no se compara con un límite mensual y los límites de cada mes se listan sin sumarse. Una tasa faltante en un presupuesto se avisa por separado y no impide mostrar el gasto.

La composición del patrimonio sigue usando `consultar_patrimonio` (ADR 009). El filtro de cuenta se aplica a toda la pantalla (total, subtotales, lista y composición) con la función pura `aplicarFiltroCuenta`, que no suma nada: usa los valores que Rust ya calculó para esa cuenta.

## Alternativas consideradas

**Librería de gráficas de React (por ejemplo, Recharts)**: resuelve ejes, tooltips y leyendas, pero añade dependencias al paquete de la aplicación y obliga a adaptar su estilo a la paleta existente. Para cuatro gráficas simples, el costo no compensa.

**Librería basada en canvas (por ejemplo, Chart.js)**: el canvas no se escala con el texto ni lo exponen los lectores de pantalla, lo que complica los valores consultables y la accesibilidad.

**Librería cargada desde un CDN**: incompatible con el uso sin conexión.

**Calcular totales o estados del presupuesto en el front**: viola la regla de que la interfaz solo presenta y duplicaría la aritmética del dinero fuera del dominio.

## Consecuencias

**Positivas**: ninguna dependencia nueva, nada que revisar en licencias ni en `THIRD-PARTY-NOTICES`; funciona sin conexión; el estilo es el de la aplicación; la geometría es pura y tiene pruebas (`app/tests/informes.test.mjs`); el corte por tasa faltante y los negativos se controlan exactamente.

**Negativas**: ejes, leyendas, tooltips y adaptación a pantallas pequeñas se mantienen a mano. Una gráfica nueva o más compleja (por ejemplo, con zoom o interacción avanzada) costaría más que con una librería.

### Pendiente o no cubierto

- Las pruebas de rendimiento con 50.000 movimientos y la de importación del respaldo anual están en el crate `pruebas-bd` (`pruebas_bd10`) y se ejecutan aparte de las normales (ver `docs/datos-graficas.md`). Los tiempos medidos hay que registrarlos al correrlas.
- Los componentes de React no tienen pruebas automatizadas (el proyecto no incluye `jsdom` ni Testing Library); se verifican manualmente, incluido el ancho de 360 px. Por eso las reglas con lógica (filtro de cuenta, avisos de tasas por mes) viven en funciones puras de `app/lib/informes.ts`, que sí tienen pruebas.
- Los valores al pasar el cursor usan el `<title>` de SVG, cuyo aspecto depende del motor web; la tabla de valores exactos cubre el caso táctil.

## Actualización (2026-12-10)

Al conectar las pantallas con los comandos reales, la implementación cambió en cuatro puntos, sin tocar la decisión de usar SVG propio:

1. Se eliminó la función de la interfaz que deducía «sin datos» a partir de montos en cero o nulos; ahora se usa el `sinDatos` de Rust.
2. Se muestran todos los avisos de tasa faltante de cada mes, y los montos originales cuando no se puede convertir.
3. Se muestran los límites de presupuesto disponibles, con las reglas de moneda y de varios meses de la sección 5.
4. El filtro de cuenta aplica a toda la pantalla de patrimonio, y la evolución se recarga al cambiar la moneda base.

## Dónde está en el código

| Responsabilidad | Ubicación |
| --- | --- |
| Geometría de las gráficas | `app/lib/graficas.ts` |
| Contrato y llamadas a los informes, filtros por defecto y validación | `app/lib/informes.ts`, `app/lib/tipos.ts` |
| Componentes de gráficas y tabla de valores | `app/app/graficas.tsx` |
| Pantalla de informes y filtros | `app/app/informes.tsx` |
| Informes | `app/app/patrimonio.tsx` (modo embebido), `app/app/informePatrimonio.tsx`, `app/app/informeGastos.tsx`, `app/app/informeEvolucion.tsx`, `app/app/AvisoTasasFaltantes.tsx` |
| Datos de las gráficas en el núcleo | `app/crates/aplicacion/src/datos_graficas.rs`, `docs/datos-graficas.md` |
| Estilos | `app/app/globals.css` (bloque «Gráficas de informes») |
| Pruebas | `app/tests/informes.test.mjs` |