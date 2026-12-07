# Entrega 9: integración y verificación

La integración reúne categorías jerárquicas, presupuestos mensuales, informes de gastos por categoría, sugerencias locales y categorías personales para grupos. La interfaz permite gestionar presupuestos, consultar informes y mostrar los avisos devueltos al registrar movimientos. Los eventos del libro participan en respaldo y sincronización; el formato se describe en [formato de exportación](formato-exportacion.md).

## Comprobaciones registradas

- En la rama de integración del frontend se ejecutaron `npm test`, `npm run lint` y `npm run build` en `app`; finalizaron correctamente. Las pruebas incluyen utilidades de presupuestos, informes, avisos, categorías y sugerencias. No sustituyen una prueba visual de todos los flujos en Tauri.
- En la ejecución comunicada por el equipo, la prueba release del caso de uso con SQLite y 50.000 movimientos tardó 162,7 ms en la primera consulta; las siguientes tardaron 78 y 19 microsegundos. Esta prueba termina en el backend. En otra medición comunicada, una sugerencia visible tardó 58 ms; corresponde al escenario observado y no representa todas las máquinas o consultas.
- Los resultados anteriores de las pruebas de persistencia de BD y su alcance están en [verificación de BD](entrega-9-verificacion-bd.md). No se volvieron a ejecutar todas las suites de Rust para este cambio de documentación.

## Repetir las comprobaciones

Desde la raíz del repositorio, en fish:

```fish
cd app
npm test
npm run lint
npm run build
cd ..
cargo test --release --manifest-path app/src-tauri/Cargo.toml --lib rendimiento_completo_sqlite -- --ignored --nocapture
```

Para revisar la aplicación en Tauri, inicia `npm run tauri dev` desde `app`, crea o selecciona una categoría de gasto, define un presupuesto y registra un gasto que cruce su umbral. Comprueba el aviso y consulta la pantalla de presupuestos y el informe del período. Los tiempos visibles dependen de los datos y del equipo.

Los escenarios de persistencia y sincronización no prueban por sí solos la interacción completa de estas pantallas. La resolución entre dispositivos con valoraciones distintas mantiene las limitaciones indicadas en [verificación de BD](entrega-9-verificacion-bd.md).
