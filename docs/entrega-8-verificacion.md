# Verificación automatizada de la Entrega 8

Las pruebas de respaldo y sincronización están organizadas por funcionalidad en `app/src-tauri/src/pruebas/respaldo_y_sincronizacion`. Consulta el catálogo de pruebas para ejecutarlas con bases SQLite y destinos temporales.


En la integración de las ramas de respaldo, base de datos y arquitectura se ejecutaron 135 pruebas del cliente sin fallos; la prueba del llavero real se ejecutó por separado y pasó usando una sesión privada de D-Bus y un llavero temporal. Las 52 pruebas del servidor, incluidas las de PostgreSQL, pasaron en una base temporal. También pasaron las pruebas y la compilación del frontend, y Clippy sin advertencias para cliente y servidor.

Los escenarios comprobados incluyen:

- Exportación sin alterar los eventos, encabezado y reconstrucción del saldo con una herramienta independiente.
- Cifrado y descifrado, frase incorrecta, archivo alterado, restauración de cuentas, tasas y saldos.
- Importación repetida y concurrente, rechazo de conflictos, conservación de eventos y rollback ante un fallo de SQLite.
- Sincronización incremental y convergencia entre libros separados, en ambos órdenes, con los adaptadores de memoria, carpeta y un repositorio Git local real. La repetición no duplica eventos.
- Reintentos y publicación fallida simulados, rutas inválidas y comprobaciones de privacidad en los lotes y la configuración.

El contrato de Git se ejecuta sobre un repositorio local temporal. La interrupción de publicación y los errores de conexión se simulan; esta ejecución no comprueba credenciales de Git remotas ni una interrupción real durante el envío. Tampoco acredita la interacción o presentación visual en ventanas Tauri. La [guía de sincronización](guia-sincronizacion-personal.md) describe el flujo con dos instalaciones.

Cuando dos dispositivos aplican el mismo gasto grupal a cuentas diferentes antes de sincronizar, los eventos tienen el mismo identificador y distinto contenido. La fusión informa el conflicto y conserva ambos libros; no existe todavía una operación que reconcilie automáticamente esa elección.
