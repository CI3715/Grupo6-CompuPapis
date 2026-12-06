# ADR 017: Gráficas de informes con SVG propio

**Estado**: Aceptada

**Fecha**: 2026-12-06

**Relacionados**: ADR 001, 005, 007 y 009; Especificación de Entrega 10 (informes de patrimonio, gasto por categoría y evolución mensual; filtros por fecha y cuenta; valores exactos consultables; uso a 360 px y sin conexión; los números los calcula el núcleo y la interfaz solo los dibuja).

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

Un valor `null` (tasa faltante) no se dibuja: la barra no aparece y la línea se corta. Cada informe muestra además qué tasa falta. Los estados de carga, error y «sin datos» usan las alertas existentes.

### 5. Contrato con el núcleo

La interfaz llama a `consultar_informe_patrimonio`, `consultar_informe_gastos` y `consultar_informe_evolucion` (`app/lib/informes.ts`) con `desde`, `hasta` y `cuentaId`. Los montos, totales y el estado del presupuesto los calcula Rust; la composición del patrimonio reutiliza `consultar_patrimonio` (ADR 009).

## Alternativas consideradas

**Librería de gráficas de React (por ejemplo, Recharts)**: resuelve ejes, tooltips y leyendas, pero añade dependencias al paquete de la aplicación y obliga a adaptar su estilo a la paleta existente. Para cuatro gráficas simples, el costo no compensa.

**Librería basada en canvas (por ejemplo, Chart.js)**: el canvas no se escala con el texto ni lo exponen los lectores de pantalla, lo que complica los valores consultables y la accesibilidad.

**Librería cargada desde un CDN**: incompatible con el uso sin conexión.

**Calcular totales o estados del presupuesto en el front**: viola la regla de que la interfaz solo presenta y duplicaría la aritmética del dinero fuera del dominio.

## Consecuencias

**Positivas**: ninguna dependencia nueva, nada que revisar en licencias ni en `THIRD-PARTY-NOTICES`; funciona sin conexión; el estilo es el de la aplicación; la geometría es pura y tiene pruebas (`app/tests/informes.test.mjs`); el corte por tasa faltante y los negativos se controlan exactamente.

**Negativas**: ejes, leyendas, tooltips y adaptación a pantallas pequeñas se mantienen a mano. Una gráfica nueva o más compleja (por ejemplo, con zoom o interacción avanzada) costaría más que con una librería.

### Pendiente o no cubierto

- Los tres comandos de informes están definidos como contrato del lado de la interfaz; su implementación en el núcleo está pendiente. Mientras no existan, cada pestaña muestra el error devuelto.
- Los componentes de React no tienen pruebas automatizadas (el proyecto no incluye `jsdom` ni Testing Library); se verifican manualmente, incluido el ancho de 360 px.
- Los valores al pasar el cursor usan el `<title>` de SVG, cuyo aspecto depende del motor web; la tabla de valores exactos cubre el caso táctil.

## Dónde está en el código

| Responsabilidad | Ubicación |
| --- | --- |
| Geometría de las gráficas | `app/lib/graficas.ts` |
| Contrato y llamadas a los informes, filtros por defecto y validación | `app/lib/informes.ts`, `app/lib/tipos.ts` |
| Componentes de gráficas y tabla de valores | `app/app/graficas.tsx` |
| Pantalla de informes y filtros | `app/app/informes.tsx` |
| Informes | `app/app/patrimonio.tsx` (modo embebido), `app/app/informePatrimonio.tsx`, `app/app/informeGastos.tsx`, `app/app/informeEvolucion.tsx` |
| Estilos | `app/app/globals.css` (bloque «Gráficas de informes») |
| Pruebas | `app/tests/informes.test.mjs` |