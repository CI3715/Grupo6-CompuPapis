# Trabajo de base de datos: Entrega 8

Esta rama es una base de trabajo para implementar la exportación y la importación del libro. Las pruebas existentes y los contratos se conservan; las funciones señaladas devuelven un error hasta completar su implementación. La sincronización personal también depende de estas funciones.

## Trabajo por completar

- En `app/src-tauri/src/respaldo.rs`, implementar `serializar_eventos_ndjson` con todos los eventos y su encabezado, y `parsear_eventos_ndjson` con validación completa antes de importar. El contrato del archivo está en [formato-exportacion.md](formato-exportacion.md).
- En `app/src-tauri/src/sqlite_repo.rs`, implementar `fusionar_eventos`: comparar contenido ante IDs repetidos, conservar los eventos locales y fusionar los aceptados en una transacción SQLite. Al finalizar, devolver los contadores y los rechazos con motivo.
- Mantener el cifrado, los comandos existentes y los eventos inmutables. `RepositorioEventos::obtener_eventos` se conserva porque el libro de las entregas anteriores también lo necesita.
- Comprobar restauración de cuentas, movimientos, tasas y saldos; importaciones repetidas y simultáneas; errores y rollback. No alterar las pruebas para ocultar fallos.

Desde la raíz del repositorio:

```fish
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion
cargo test --manifest-path app/src-tauri/Cargo.toml --lib
cargo clippy --manifest-path app/src-tauri/Cargo.toml --all-targets -- -D warnings
```

Mientras existan los puntos de implementación vacíos, las pruebas que usan respaldo o sincronización deben fallar con un mensaje explícito. No integrar esta rama en `dev` hasta completar y verificar el trabajo.
