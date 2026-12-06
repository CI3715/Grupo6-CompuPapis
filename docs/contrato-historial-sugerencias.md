# Contrato del historial para sugerencias (Entrega 9)

Definido en `app/crates/dominio/src/sugerencias.rs`.

## Cómo obtenerlo
- Con SQLite: `HistorialSugerencias::historial_para_sugerencias()` en `RepositorioSqlite`.
- Sin base de datos (pruebas del motor): `historial_desde_eventos(&eventos)`.

Ambos aplican las mismas reglas.

## Campos de `EntradaHistorial`
- `texto`: nota del gasto, sin normalizar.
- `categoria`: nombre de la categoría con la que se guardó el gasto.
- `fecha`: `YYYY-MM-DD`; puede faltar en movimientos antiguos.
- `momento_registro`, `dispositivo_origen`, `evento_id`: orden y desempate.
- `movimiento_id`: referencia al movimiento.

## Reglas
- Solo gastos registrados a mano con nota y categoría. No incluye ingresos ni partes de grupo.
- Orden ascendente por (momento_registro, dispositivo_origen, evento_id): ante un empate gana la última entrada.
- Incluye categorías archivadas o inexistentes: el motor debe filtrar con el catálogo activo.
- Se recomienda leerlo una vez al abrir el formulario y reutilizarlo.

## Rendimiento
`cargo test --release --manifest-path app/src-tauri/Cargo.toml rendimiento_historial -- --ignored --nocapture`
mide solo la consulta con 50.000 movimientos. La medición completa de la sugerencia es del motor.