# Verificación de la Entrega 8

Las pruebas de respaldo y sincronización están organizadas por funcionalidad en `app/src-tauri/src/pruebas/respaldo_y_sincronizacion`. Consulta el [catálogo de pruebas](pruebas/README.md) para ejecutarlas con bases SQLite y destinos temporales.

## 1. Resultado de las pruebas automatizadas de esta rama (2026-11-30)

| Comprobación | Resultado |
| --- | --- |
| `cargo test --manifest-path app/src-tauri/Cargo.toml -- --test-threads=1` | 157 pasaron, 0 fallaron, 1 ignorada |
| Módulo de fusión (`pruebas_respaldo_y_sincronizacion::fusion`) | 33 pasaron, 0 fallaron |
| `npx tsc --noEmit` en `app/` | sin errores |

No se volvieron a ejecutar tras este cambio: las pruebas del servidor, las pruebas del frontend ni Clippy.

Verificación previa, antes de este cambio (integración de las ramas de respaldo, base de datos y arquitectura): se ejecutaron 135 pruebas del cliente sin fallos; la prueba del llavero real se ejecutó por separado y pasó usando una sesión privada de D-Bus y un llavero temporal. Las 52 pruebas del servidor, incluidas las de PostgreSQL, pasaron en una base temporal. También pasaron las pruebas y la compilación del frontend, y Clippy sin advertencias para cliente y servidor.

## 2. Escenarios comprobados

- Exportación sin alterar los eventos, encabezado y reconstrucción del saldo con una herramienta independiente.
- Cifrado y descifrado, frase incorrecta, archivo alterado, restauración de cuentas, tasas y saldos.
- Importación repetida y concurrente, rechazo de conflictos, conservación de eventos y rollback ante un fallo de SQLite.
- Sincronización incremental y convergencia entre libros separados, en ambos órdenes, con los adaptadores de memoria, carpeta y un repositorio Git local real. La repetición no duplica eventos.
- Reintentos y publicación fallida simulados, rutas inválidas y comprobaciones de privacidad en los lotes y la configuración.

## 3. Conflicto de gastos de grupo aplicados a cuentas distintas

Cuando dos dispositivos con las mismas cuentas personales elegían cuentas distintas para un grupo y descargaban la misma parte del servidor, generaban eventos con el mismo identificador y distinto contenido. La fusión lo rechazaba y los saldos no convergían. La solución está en el [ADR 016](adr/016-gastos-de-grupo-en-cuentas-distintas.md).

| Escenario | Resultado esperado | Pruebas |
| --- | --- | --- |
| Cuentas distintas, mismo gasto; A → B y luego B → A | Sin rechazos; mismos eventos y mismos saldos | `gasto_de_grupo_en_cuentas_distintas_converge_sincronizando_a_luego_b` |
| Lo mismo empezando por B → A | Igual | `gasto_de_grupo_en_cuentas_distintas_converge_sincronizando_b_luego_a` |
| Repetir la sincronización y volver a descargar la parte | No se duplica el gasto; el conjunto de eventos no cambia | Las dos anteriores |
| Partes pendientes que se aplican al elegir cuenta | Una sola aplicación; no se crea una segunda variante si el gasto ya llegó | `parte_pendiente_con_cuenta_distinta_converge_...`, `parte_pendiente_ya_aplicada_por_fusion_no_crea_una_segunda_variante` |
| Los dos eligieron la misma cuenta (caso previo) | Sigue convergiendo sin duplicar | `gastos_de_grupo_descargados_en_dos_dispositivos_convergen_una_sola_vez`, `parte_pendiente_y_descarga_directa_con_la_misma_cuenta_generan_el_mismo_evento` |
| Conflicto ya existente (mismo id, contenido distinto) | Se informa en ambos sentidos; ningún evento cambia | `conflicto_heredado_se_informa_en_ambos_sentidos_y_no_modifica_los_libros` |
| Resolver ese conflicto | Se agrega un evento nuevo; los saldos convergen; el evento en conflicto no se toca; el informe lo marca como resuelto | `conflicto_heredado_se_resuelve_con_un_evento_nuevo_sin_tocar_el_evento_en_conflicto`, `conflicto_heredado_se_marca_como_resuelto_solo_despues_de_la_resolucion` |
| Interrupción al fusionar, al guardar la resolución y al recibirla | No quedan cambios parciales; se puede reintentar | `fusion_interrumpida_con_conflicto_heredado_no_deja_cambios_parciales`, `interrupcion_al_guardar_la_resolucion_no_deja_cambios_y_se_puede_reintentar`, `interrupcion_al_recibir_la_resolucion_no_deja_cambios_parciales` |
| Resolución a una cuenta inexistente; varias resoluciones | Se ignora sin romper el libro; gana la última | `resolucion_hacia_una_cuenta_inexistente_se_ignora_sin_romper_el_libro`, `con_varias_resoluciones_gana_la_ultima_sin_importar_el_orden_de_llegada` |

Para repetirlas:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::fusion -- --test-threads=1
```

## 4. Qué cubre cada tipo de verificación

**Pruebas automatizadas con Git local.** El contrato de transporte Git se ejecuta sobre un repositorio local temporal (`contrato_transporte_git_real_ambos_ordenes_y_sin_credenciales_en_disco`). La interrupción de publicación y los errores de conexión se simulan.

**Pruebas de conflicto de gastos de grupo.** Usan dos libros SQLite y llaman directamente a la fusión; no pasan por Git ni por una carpeta compartida.

**Lo que las pruebas automatizadas no acreditan:** credenciales de Git remotas, una interrupción real durante el envío, la interacción ni la presentación visual en ventanas Tauri, y el comando Tauri `resolver_conflicto_gasto_grupo` (no tiene prueba propia; sí la tienen las operaciones del repositorio que invoca). La [guía de sincronización](guia-sincronizacion-personal.md) describe el flujo con dos instalaciones.

## 5. Comprobación visual con dos instalaciones y Git remoto (pendiente)

No se ha ejecutado. Se registra aquí cuando se haga. Cada instancia se lanza con su propia carpeta de datos (`CUENTAS_CLARAS_DATA_DIR`, ver la guía). Las dos instancias deben tener las mismas cuentas (Efectivo y Banco), la misma sesión y el mismo grupo, y apuntar al mismo repositorio Git remoto con la misma frase de paso.

| Paso | Qué observar | Resultado |
| --- | --- | --- |
| 1. En la instancia A elegir Efectivo para el grupo; en B elegir Banco | — | pendiente |
| 2. Registrar un gasto del grupo y que ambas lo descarguen del servidor antes de sincronizar entre ellas | Cada una aplica la parte a su cuenta | pendiente |
| 3. Sincronizar A, luego B, luego A | Sin rechazos; mismos saldos; el gasto cuenta una sola vez | pendiente |
| 4. Repetir la sincronización | Sin cambios ni duplicados | pendiente |
| 5. Conflicto ya existente: abrir una copia con un libro que lo tenga y sincronizar | El informe muestra el rechazado con el botón **Resolver** | pendiente |
| 6. Pulsar **Resolver**, elegir cuenta, **Confirmar**; sincronizar la otra instancia | Los saldos coinciden; el informe marca «Resuelto» | pendiente |
| 7. Confirmar si el informe vuelve a mostrar el conflicto en sincronizaciones posteriores | Anotar el comportamiento observado | pendiente |

## 6. Limitaciones conocidas

- La interfaz solo ofrece **Resolver** sobre eventos que el informe de fusión muestra como rechazados; no hay una pantalla para cambiar la cuenta de un gasto ya aplicado sin conflicto.
- En un libro con el conflicto, los dos libros conservan su propia variante del evento: los saldos convergen, el conjunto de eventos no.
- Las versiones anteriores de la aplicación no leen el evento de resolución. Hay que actualizar todos los dispositivos antes de sincronizar.
