# Manual de desarrollo

Empieza por los [diagramas C4](c4/README.md) y la [guía de pruebas](pruebas/README.md).

1. Define el contexto y sus invariantes en el dominio. En el cliente usa `app/crates/dominio`; en el servidor usa `server/src/dominio`.
2. Implementa el caso de uso y declara los puertos que necesite en aplicación. Prueba la regla con un adaptador en memoria e incluye regresiones sobre los datos históricos cuando cambie una proyección.
3. Conecta la UI por comandos Tauri o rutas HTTP. Implementa la persistencia en el adaptador correspondiente y cubre su contrato con SQLite o PostgreSQL de pruebas. Si cambia una ruta, actualiza `openapi.yaml`.
4. Registra decisiones no triviales en un ADR y enlaza sus efectos en los diagramas y manuales.
5. Valida formato, lint, pruebas y compilación en la rama. Para publicar, sigue el [manual de instalación y publicación](instalacion.md#62-disparar-una-publicación) y verifica los artefactos de GitHub Actions antes de crear la etiqueta definitiva.

Desde la raíz:

```fish
cargo fmt --manifest-path app/Cargo.toml --all -- --check
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo clippy --locked --manifest-path app/Cargo.toml --workspace --all-targets -- -D warnings
cargo clippy --locked --manifest-path server/Cargo.toml --all-targets -- -D warnings
npm --prefix app test
npm --prefix app run lint
```
