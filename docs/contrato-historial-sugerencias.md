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
- El caso de uso consulta `RepositorioSugerencias`. El adaptador SQLite reutiliza un índice en memoria de coincidencias exactas y por palabras con el catálogo vigente mientras no cambie la versión de la base. Después de una escritura, reconstruye el índice desde los eventos.

## Rendimiento

```fish
cargo test --release --manifest-path app/src-tauri/Cargo.toml --lib rendimiento_completo_sqlite -- --ignored --nocapture
```

Mide el caso de uso contra SQLite con 50.000 movimientos: la primera consulta
incluye la construcción del índice y las siguientes lo reutilizan.
Cada consulta debe responder en menos de 200 ms. La medición abarca el backend
y no incluye el puente de Tauri ni el renderizado de la interfaz.
