# ADR 021: sugerencias locales y presentación de avisos

## Estado

Implementado en la integración de la entrega 9.

## Contexto

Al registrar gastos, la aplicación necesita sugerir una categoría a partir del historial y avisar de los límites de presupuesto sin bloquear el registro. El libro personal permanece local y debe seguir funcionando con datos de versiones anteriores.

## Decisión

- El dominio contiene las reglas de sugerencias y su índice de búsqueda. La capa de aplicación consulta el historial y las categorías mediante puertos; SQLite y Tauri implementan los adaptadores.
- El adaptador SQLite mantiene un índice en memoria de coincidencias por texto y palabras. Lo reconstruye cuando cambia la base, incluidas las escrituras desde otra conexión. El índice es derivado: los eventos siguen siendo la fuente del libro.
- Las sugerencias consideran gastos personales elegibles y el catálogo activo. La persona puede escoger otra categoría.
- El caso de uso de registro calcula los avisos de presupuesto y los devuelve junto al resultado. La interfaz los presenta después de guardar el movimiento, con acceso a presupuestos; el aviso no impide guardar.
- La configuración de categoría personal de un grupo usa identificadores y afecta a los gastos de grupo posteriores.

## Alternativas y consecuencias

Reconstruir el historial completo en cada consulta simplifica la gestión de la caché, pero aumenta la latencia con muchos movimientos. El índice consume memoria y exige invalidación correcta; por ello se prueban escrituras locales y desde otras conexiones. La medición de rendimiento y sus límites están en [verificación de la entrega 9](../entrega-9-verificacion.md).
