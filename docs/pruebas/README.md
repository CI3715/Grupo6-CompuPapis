# Guía de pruebas de Cuentas Claras

En esta guía explicamos cómo correr las pruebas de las entregas, qué revisamos en cada una y cómo podemos repetir los ejemplos desde la aplicación. También sirve como complemento del [README del proyecto](../../README.md) y del [informe de verificación de la integración](../entregas-2-3-verificacion.md).

## 1. Preparación y directorios

Se necesitan Rust/Cargo, Node.js 22.18 o posterior, npm y las dependencias del sistema de Tauri 2. La primera instalación o compilación puede necesitar internet para descargar dependencias; el libro financiero de la aplicación funciona localmente.

Clonar el repositorio y entrar en su raíz:

```bash
git clone https://github.com/CI3715/Grupo6-CompuPapis.git cuentas-claras
cd cuentas-claras
```

En esta guía, **raíz** significa la carpeta del repositorio que contiene `app/`, `server/` y `README.md`. Los bloques son independientes: antes de ejecutar uno, situarse en el directorio indicado. Si se está en `app/`, `cd ..` permite volver a la raíz.

Comprobar el estado del checkout sin cambiar de rama:

```bash
git branch --show-current
git status --short
```

No se necesita una rama especial para ejecutar las pruebas. Si hay cambios locales, conservarlos antes de cambiar de checkout.

Para instalar las dependencias JavaScript, **partiendo de la raíz**:

```bash
cd app
npm ci
```

Las pruebas automáticas de Rust no necesitan abrir Tauri ni arrancar Axum. Los tests de dominio usan memoria; los de persistencia crean archivos SQLite temporales con nombres únicos, sin utilizar la base personal.

## 2. Verificación automática completa

### Rust: ejecutar desde la raíz

```bash
cargo check --manifest-path app/src-tauri/Cargo.toml
cargo test --manifest-path app/src-tauri/Cargo.toml
cargo fmt --manifest-path app/src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path app/src-tauri/Cargo.toml -- -D warnings

cargo test --manifest-path app/crates/dominio/Cargo.toml
cargo test --manifest-path app/crates/aplicacion/Cargo.toml
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml pruebas_bd9

cargo check --manifest-path server/Cargo.toml
cargo test --manifest-path server/Cargo.toml
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo clippy --manifest-path server/Cargo.toml -- -D warnings
```

### Frontend: partir de la raíz y entrar en app

```bash
cd app

npm test
npm run lint
npm run format:check
npm run build
```

Ejecutar los comandos uno por uno. Si alguno falla, guardar su salida completa y corregir la causa antes de considerar aprobada la verificación.

| Comando                           | Qué comprueba                                                                                                   | Resultado esperado                                    |
| --------------------------------- | --------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| `cargo check`                     | Que el paquete Rust y sus dependencias compilan para comprobación de tipos. No ejecuta pruebas.                 | Termina con `Finished` sin errores.                   |
| `cargo test` de Tauri             | Validaciones, invariantes, saldos, compatibilidad, persistencia, migración y protección de moneda.              | 51 pruebas unitarias y 1 doctest aprobados.           |
| `cargo test` del servidor         | El contrato del manejador de ping: estado, mensaje, versión y timestamp válido. No hace una petición HTTP real. | 1 prueba aprobada.                                    |
| `cargo fmt ... -- --check`        | Formato Rust sin modificar archivos.                                                                            | Termina sin diferencias; normalmente no imprime nada. |
| `cargo clippy ... -- -D warnings` | Análisis estático Rust; las advertencias se consideran errores.                                                 | Sin errores ni advertencias.                          |
| `npm test`                        | Representación decimal exacta del dinero en la UI.                                                              | 4 pruebas aprobadas.                                  |
| `npm run lint`                    | Reglas de TypeScript/React y hooks mediante ESLint.                                                             | Sin errores ni advertencias.                          |
| `npm run format:check`            | Prettier del frontend y formato de ambos paquetes Rust. No modifica archivos.                                   | Todos los pasos aprobados.                            |
| `npm run build`                   | Compilación de Next.js, comprobación de TypeScript y exportación estática.                                      | Build exitoso; archivos generados en `app/out/`.      |

Los recuentos corresponden a los casos documentados; pueden aumentar cuando se agreguen pruebas. El doctest de moneda usa `compile_fail`: **pasa cuando el compilador rechaza modificar el campo privado**, que es el comportamiento esperado de INV-18. Los bloques que dicen `running 0 tests` para otros targets no significan que se omitieran las 51 pruebas de la biblioteca.

Node puede mostrar un aviso `MODULE_TYPELESS_PACKAGE_JSON` al inferir ESM en `money.ts`; no representa un fallo de las pruebas. Un error de descarga o una dependencia nativa de Tauri ausente bloquea la ejecución: no cuenta como prueba aprobada.

## 3. Qué prueban los casos automatizados

Los archivos Rust están en [`app/src-tauri/src/`](../../app/src-tauri/src/). La siguiente tabla identifica sus pruebas por nombre para poder buscarlas y ejecutarlas por separado.

### Cuentas y dominio: domain.rs

| Prueba                                                       | Qué hace                                                                                                                                                                                                                                         |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `probar_crear_cuentas`                                       | Crea cuentas de distintos tipos/monedas; comprueba nombre vacío/espacios/duplicado, tipo y moneda inválidos, saldo negativo y exceso de decimales. Verifica subtotal USD `0.10 + 0.20 = 0.30`, moneda conservada y replay de un evento repetido. |
| `test_ejemplo_seccion_2_2_correccion_e_inv_04_inv_05`        | Reproduce `1000 + 800 - 500 + 450 = 1750`; comprueba composición, original visible/corregido y referencia del ajuste.                                                                                                                            |
| `test_validaciones_registrar_movimiento`                     | Rechaza cero, negativos, exceso de decimales, categorías vacías/inexistentes/incompatibles y fecha futura.                                                                                                                                       |
| `test_validaciones_corregir_movimiento_y_compensacion_total` | Rechaza corrección negativa y corrección directa de ajustes; compensa a cero y vuelve a corregir el original desde su monto vigente.                                                                                                             |
| Doctest de `Cuenta`                                          | Intenta cambiar directamente la moneda y exige que el código no compile (INV-18).                                                                                                                                                                |

### Movimientos y categorías: pruebas_movimientos.rs

| Prueba                   | Qué hace                                                                                                                                                                                |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `probar_categorias`      | Verifica 7 categorías de gasto y 4 de ingreso, creación con espacios normalizados, rechazo de duplicados y aceptación del mismo nombre para otro tipo. Comprueba los eventos generados. |
| `probar_movimientos`     | Registra ingreso y gasto con categorías del mismo nombre y distinto tipo; comprueba saldos y eventos.                                                                                   |
| `probar_datos_invalidos` | Rechaza tipo, monto, fecha, categoría y cuenta inválidos. Verifica que los rechazos no agreguen eventos.                                                                                |
| `probar_saldos_monedas`  | Registra dos gastos y un ingreso en USD/VES y verifica subtotales independientes.                                                                                                       |
| `probar_evento_repetido` | Guarda otra vez el mismo evento y comprueba que el repositorio en memoria no lo duplica.                                                                                                |

### Regresiones de persistencia y compatibilidad: pruebas_integracion.rs

| Prueba                                                                        | Qué hace                                                                                                                                                                                              |
| ----------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `probar_error_correccion_ingreso_reportado`                                   | Lee un ingreso con formato histórico y lo corrige de 800 a 700; saldo final 1700, ajuste -100.                                                                                                        |
| `probar_correccion_gasto_reportado`                                           | Lee un gasto histórico de 500 y lo corrige a 50; con inicial 1000, saldo final 950, ajuste +450.                                                                                                      |
| `formatos_mixtos_persisten_sin_reescribir_eventos_y_saldo_1750`               | Reproduce el ejemplo con formatos históricos y actuales en SQLite, reabre la base, verifica categorías, composición, original y ajuste, y realiza nuevas correcciones sin cambiar eventos anteriores. |
| `correcciones_multiples_ingresos_y_gastos_preservan_original_inv04_inv05`     | Corrige ingresos y gastos por la secuencia 500 → 50 → 80 → 0 → 25, verificando saldo vigente e inmutabilidad del original.                                                                            |
| `validaciones_corregir_y_categorias_no_escriben_al_fallar`                    | Rechaza monto vacío/inválido/negativo/exceso de decimales/sin cambio, cuentas o movimientos inexistentes, movimiento de otra cuenta y categorías inválidas; comprueba que no se escriba al fallar.    |
| `inv01_inv03_inv18_cantidad_moneda_exactas_y_sin_mutadores`                   | Verifica cantidad + moneda, suma decimal exacta, rechazo de suma entre monedas distintas y moneda conservada después de registrar movimientos.                                                        |
| `fechas_movimiento_ordenadas_con_desempate_estable`                           | Registra fechas fuera de orden y repetidas; exige fecha descendente y último registro primero en empates.                                                                                             |
| `advertencia_decimal_exacta_incluso_mas_alla_de_number`                       | Evalúa un gasto que deja -0.01 usando cantidades superiores al rango exacto de Number; la evaluación no escribe eventos y el registro conserva el centavo.                                            |
| `eventos_incompatibles_y_referencias_invalidas_producen_error_explicito`      | Exige error ante eventos desconocidos, payloads incompatibles o referencias inválidas, evitando mostrar saldos parciales.                                                                             |
| `creacion_rechaza_texto_vacio_invalido_y_fuera_de_rango`                      | Rechaza saldos vacíos, no numéricos y fuera de rango sin agregar cuentas.                                                                                                                             |
| `fecha_civil_caracas_rechaza_manana_aunque_utc_ya_cambio_de_dia`              | Simula el cambio de día UTC cuando en Caracas todavía es el día anterior; rechaza mañana y acepta hoy/pasado.                                                                                         |
| `inv13_reproyectar_eventos_duplicados_no_duplica_movimientos_ni_ajustes`      | Reproyecta eventos repetidos con un repositorio de lectura: mantiene 1750 y tres movimientos; detecta un mismo id con contenido distinto.                                                             |
| `desbordamiento_no_agrega_eventos_ni_deja_saldos_parciales`                   | Intenta exceder el rango decimal y comprueba rechazo antes de guardar.                                                                                                                                |
| `id_reutilizado_con_otro_contenido_es_error_en_memoria_y_sqlite`              | Verifica que ambos repositorios acepten reintentar el mismo evento y rechacen reutilizar su id con otros datos.                                                                                       |
| `ajustes_historicos_de_ingresos_se_encadenan_y_admiten_correccion_actual`     | Aplica ajustes históricos -100 y +50 sobre un ingreso de 800, reconstruye vigente 750 y permite compensarlo a cero mediante el formato actual.                                                        |
| `subtotal_fuera_de_rango_se_rechaza_antes_de_guardar`                         | Rechaza cuentas o ingresos que desbordarían el subtotal de una moneda aunque la cuenta individual admita el monto.                                                                                    |
| `cambio_identificador_copia_wal_sin_alterar_original_ni_sobrescribir_destino` | Migra una base con WAL al directorio nuevo, conserva original y saldo 1750, y comprueba que un segundo intento no sobrescriba los datos nuevos.                                                       |
| `migracion_incompatible_no_publica_destino_y_conserva_origen`                 | Intenta migrar un libro incompatible; exige error, ausencia de destino publicado y origen intacto.                                                                                                    |

### SQLite, servidor y presentación

| Archivo / prueba                                         | Qué hace                                                                                                                                                                        |
| -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pruebas/sqlite/mod.rs`: `probar_inmutabilidad_eventos`         | Intenta UPDATE y DELETE sobre un evento de una base temporal; exige que los triggers lo impidan y el evento permanezca.                                                         |
| `app/src-tauri/src/lib.rs`: pruebas de ping | Comprueban el uso de la URL configurada y la respuesta del cliente cuando el servidor no está disponible. |
| `app/tests/money.test.mjs`: centavos grandes             | Comprueba que el formato local conserva centavos por encima del rango exacto de Number y admite el máximo decimal representable.                                                |
| `app/tests/money.test.mjs`: formato, signos y cero       | Comprueba separadores venezolanos, signo negativo/positivo, símbolos y cero sin signo.                                                                                          |
| `app/tests/money.test.mjs`: texto inválido               | Exige rechazo de exceso de decimales, NaN, notación exponencial, vacío y coma como entrada al formateador canónico. Esto no cambia que el dominio acepte coma en el formulario. |

### Ejecutar un grupo o caso específico

Desde la raíz:

```bash
# Enumerar los casos disponibles sin ejecutarlos.
cargo test --manifest-path app/src-tauri/Cargo.toml -- --list

# Cuentas de Entrega 2.
cargo test --manifest-path app/src-tauri/Cargo.toml probar_crear_cuentas

# Movimientos y categorías.
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_movimientos

# Regresiones de persistencia, invariantes y compatibilidad.
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_integracion

# Ejemplo obligatorio del PDF.
cargo test --manifest-path app/src-tauri/Cargo.toml test_ejemplo_seccion_2_2

# Compatibilidad y reapertura de SQLite.
cargo test --manifest-path app/src-tauri/Cargo.toml formatos_mixtos

# Migración del directorio de datos.
cargo test --manifest-path app/src-tauri/Cargo.toml cambio_identificador

# Protección de SQLite ante UPDATE/DELETE.
cargo test --manifest-path app/src-tauri/Cargo.toml probar_inmutabilidad_eventos

# Doctest que protege la moneda de la cuenta.
cargo test --manifest-path app/src-tauri/Cargo.toml --doc
```

Cargo filtra por fragmentos del nombre. Revisar que el filtro realmente ejecutó casos: `0 passed` con todos filtrados no demuestra ese requisito.

## 4. Compilar y abrir la aplicación para pruebas manuales

Partiendo de la raíz, entrar en `app`:

```bash
cd app
npm run tauri -- build --debug --no-bundle
```

Compila un ejecutable debug con el frontend estático incluido, sin generar instaladores. En Linux se abre así, desde esa misma carpeta:

```bash
./target/debug/app
```

En otros sistemas, usar la ruta del ejecutable que imprime Tauri al terminar. No necesita que Next.js ni Axum estén ejecutándose para usar las cuentas. Compilar no demuestra que se hayan probado la ventana ni sus interacciones.

Para desarrollo también se puede usar `npm run tauri dev` desde `app`; ese modo inicia Next.js localmente. Abrir solo `npm run dev` en el navegador no permite comprobar los comandos Tauri.

## 5. Pruebas manuales y resultados esperados

Usar nombres nuevos para distinguir las cuentas de prueba. No borrar la base personal ni ejecutar SQL de limpieza: el libro es inmutable.

### Entrega 2: cuentas

| Acción                                                          | Qué debe ocurrir                                                                               |
| --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Abrir el ejecutable                                             | Aparece Mis cuentas sin login. Si no hay datos, invita a crear la primera cuenta.              |
| Crear efectivo VES, banco USD y billetera digital USDT          | Aparecen nombre, tipo, moneda y saldo; subtotales separados por moneda, sin total consolidado. |
| Probar también EUR y saldo inicial cero                         | La moneda está disponible y el cero se acepta.                                                 |
| Nombre vacío/espacios o igual al existente cambiando mayúsculas | Se rechaza con error de nombre.                                                                |
| Saldo `-1`, `abc` o `10.555`                                    | Se rechaza con error de saldo inicial; no se crea la cuenta.                                   |
| Cerrar y reabrir                                                | Cuentas y saldos permanecen.                                                                   |

La moneda desconocida y el tipo de cuenta inválido se comprueban automáticamente en el dominio: el selector normal de la UI solo ofrece valores admitidos. No hace falta alterar la base para probarlos.

### Entrega 3: ejemplo obligatorio

Crear una cuenta nueva llamada, por ejemplo, **Prueba entrega 3**, tipo billetera digital, moneda USD:

| Paso | Acción                                                               | Saldo esperado  |
| ---- | -------------------------------------------------------------------- | --------------- |
| 1    | Saldo inicial `1000.00`                                              | 1000.00 USD     |
| 2    | Registrar ingreso `800.00`, categoría Salario, fecha actual o pasada | 1800.00 USD     |
| 3    | Registrar gasto `500.00`, categoría Alimentación                     | 1300.00 USD     |
| 4    | Sobre ese gasto original, elegir Corregir e indicar `50.00`          | **1750.00 USD** |

Verificar composición: inicial 1000, ingresos 800, gastos 500, ajustes +450. El gasto original sigue visible como -500 y marcado como corregido; existe un ajuste +450 que referencia su identificador.

Cerrar y reabrir antes de continuar: el saldo y la relación deben mantenerse. Después se puede corregir el mismo original a 80 (saldo 1720), a cero (saldo 1800) y a 25 (saldo 1775). Estas correcciones agregan ajustes; no editan ni eliminan el original. Los ajustes no deben ofrecer el botón Corregir.

### Validaciones, categorías, advertencia e historial

| Acción                                                                                   | Qué debe ocurrir                                                                                                                     |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Registrar al menos dos gastos y un ingreso en cuentas de monedas distintas               | Cada cuenta cambia exactamente por su monto y mantiene su moneda; subtotales separados.                                              |
| Movimiento con `0`, `-1` o `10.555`                                                      | Error de monto, sin registro nuevo.                                                                                                  |
| Fecha de mañana                                                                          | Error de fecha, sin registro nuevo.                                                                                                  |
| Crear categoría con nombre nuevo; repetir cambiando mayúsculas en el mismo tipo          | La primera se guarda, la duplicada se rechaza. El mismo nombre en el otro tipo se permite.                                           |
| Abrir formulario de ingreso/gasto                                                        | Las categorías ofrecidas corresponden al tipo. Las categorías inexistentes/cruzadas se prueban automáticamente invocando el dominio. |
| Gasto mayor que el saldo y cancelar la advertencia                                       | Antes de guardar aparece la advertencia; cancelar no agrega movimiento ni cambia saldo.                                              |
| Repetir el gasto y confirmarlo                                                           | Se registra y el saldo negativo es exacto.                                                                                           |
| Registrar primero un movimiento del día 20 y luego otro del día 10, usando un mes pasado | El día 20 aparece primero. En fechas iguales, aparece primero el último registrado.                                                  |
| Corregir con negativo, texto inválido o exceso de decimales                              | Error de monto; no se agrega ajuste.                                                                                                 |

### Funcionamiento offline y persistencia

1. Cerrar el ejecutable. Si Axum estaba abierto en una terminal, detenerlo con `Ctrl+C`.
2. Detener también Next.js si se estaba usando en desarrollo. Desactivar la red.
3. Abrir el ejecutable debug generado, no el navegador ni `tauri dev`.
4. Comprobar cuentas, categorías, saldos, historial, marcas de corregido y referencias de ajustes.
5. Crear otra cuenta, registrar un ingreso/gasto y corregirlo. Todo debe funcionar sin red ni login.
6. Cerrar y reabrir otra vez. Los nuevos datos también deben permanecer.

Las pruebas de reapertura del repositorio no sustituyen esta demostración del proceso y la ventana completos.

### Servidor y conexión de Entrega 1

Volver a habilitar la red si se necesita para el resto del entorno; el endpoint usa localhost. En una terminal, desde la raíz:

```bash
cargo run --manifest-path server/Cargo.toml
```

En otra terminal:

```bash
curl http://127.0.0.1:8000/ping
```

Debe devolver JSON con `estado: "ok"`, mensaje, versión y timestamp. En la aplicación, abrir **Conexión con el servidor · Entrega 1** y pulsar **Probar conexión**: debe mostrar esos datos y la latencia.

Apagar Axum con `Ctrl+C` y repetir el botón: debe informar que no está disponible. Crear/listar cuentas y registrar/corregir movimientos deben seguir funcionando. El ping solo se solicita con ese botón y no transporta datos financieros.

## 6. SQLite y actualización de datos existentes

La base se llama `cuentas_claras.sqlite`, dentro del `app_data_dir` de Tauri para `com.compupapis.cuentasclaras`. En Linux suele estar en:

```text
$XDG_DATA_HOME/com.compupapis.cuentasclaras/cuentas_claras.sqlite
```

Si no se definió `XDG_DATA_HOME`, normalmente es `~/.local/share/com.compupapis.cuentasclaras/cuentas_claras.sqlite`. Al iniciar desde terminal, la aplicación imprime la ruta efectiva. Ubicaciones predeterminadas en otros sistemas:

- macOS: `~/Library/Application Support/com.compupapis.cuentasclaras/cuentas_claras.sqlite`.
- Windows: `%APPDATA%\com.compupapis.cuentasclaras\cuentas_claras.sqlite`.

Al cambiar desde `com.tauri.dev`, la aplicación copia y verifica la base anterior si aún no existe la nueva. Conserva el origen y nunca sobrescribe un destino existente. Las pruebas automatizadas comprueban la copia con WAL, el rechazo de datos incompatibles y la preservación de eventos; la actualización sobre la base real del equipo debe comprobarse manualmente conservando una copia de respaldo y con la aplicación cerrada.

No borrar, editar ni eliminar eventos para preparar una demostración. Ante un error de integridad, conservar el archivo y reportar el mensaje; la aplicación evita mostrar un saldo parcial.

## 7. Cómo registrar el resultado

Para cada ejecución guardar: commit probado (`git rev-parse --short HEAD`), sistema operativo, comando o caso manual, resultado y salida/mensaje si falla. No marcar como aprobadas pruebas que no se ejecutaron.

Esta guía describe procedimientos y resultados esperados para las comprobaciones manuales de ventana, red apagada y persistencia en el equipo. Los resultados históricos están en el [informe de verificación](../entregas-2-3-verificacion.md). La generación de instaladores release se prueba por separado con `npm run tauri build` desde `app`; no está incluida en el build debug sin bundle.

## Entrega 4: monedas y tasas

Auditoría, capas técnicas y contratos: [backend local de monedas, tasas y patrimonio](../entrega-4-backend.md).
Todos los comandos siguientes parten de la raíz del repositorio y funcionan
sin depender del nombre de una rama ni de directorios personales.

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_tasas_cambio
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_patrimonio
cargo clippy --manifest-path app/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path app/src-tauri/Cargo.toml -- --check
cargo test --manifest-path server/Cargo.toml
cargo fmt --manifest-path server/Cargo.toml -- --check
cd app
npm test
npm run lint
npx tsc --noEmit
npm run format:check
npm run build
npm run tauri -- build --debug --no-bundle
```

Resultado esperado del backend de Entrega 4: 51 pruebas unitarias Rust y 1
doctest; el filtro `pruebas_tasas_cambio` ejecuta 8 de ellas. Servidor: 1 prueba
del ping. Frontend: 4 pruebas de representación exacta. Todos deben pasar,
sin tests ignorados. Las suites anteriores de E2/E3 siguen incluidas y
comprueban el saldo 1750, formatos históricos, inmutabilidad e idempotencia.

| Caso automatizado de tasas y patrimonio                             | Evidencia esperada                                                                                                                                                |
| ------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `registro_exacto_validaciones_por_campo_y_rechazos_sin_eventos`     | Registro con 8 decimales exactos, catálogo personalizado, fuente recortada; rechazo por origen, destino, valor, fecha y fuente sin eventos nuevos.                |
| `entrada_comando_ausente_o_null_devuelve_campo_sin_escribir`        | Los cinco campos omitidos/null devuelven su nombre; un decimal demasiado largo no se redondea para aceptarlo.                                                     |
| `historial_desempate_anulacion_y_movimientos_intactos`              | Varias fechas y misma fecha, último registro primero; anulación por evento y rechazo de repetida/inexistente sin nuevas escrituras; detalle/movimientos intactos. |
| `ejemplo_23_inv02_inversa_sin_cruces_y_cambio_base`                 | 316100.00 VES, falta USDT→USD sin total pese a posible cruce, luego 350.00 USD; eliminación excluye la tasa; cuentas intactas.                                    |
| `tasa_vigente_y_saldos_a_fecha_redondeo_solo_al_final`              | Se excluyen tasas y movimientos posteriores; 0.004 + 0.004 se redondea a 0.01 al final.                                                                           |
| `sqlite_reapertura_conserva_tasas_anulaciones_y_rechazos`           | Tasa exacta tras reabrir, evento nuevo al anular, replay sin tasa activa, rechazos sin eventos.                                                                   |
| `sqlite_reapertura_conserva_catalogo_base_y_patrimonio`             | Moneda de 8 decimales, base, saldo y consulta idénticos tras reabrir.                                                                                             |
| `tasas_reproyeccion_idempotente_y_eventos_incompatibles_explicitos` | Guardar otra vez el mismo evento no duplica efectos; referencia incompatible produce error de almacenamiento explícito.                                           |

Las pruebas SQLite crean archivos temporales únicos; nunca abren ni borran
el libro personal de la aplicación. El repositorio existente sigue usando
solo INSERT para operaciones financieras y triggers contra UPDATE/DELETE.

### Regresiones de patrimonio y persistencia

`app/src-tauri/src/pruebas/monedas_y_patrimonio/pruebas_patrimonio.rs` añade seis pruebas al motor integrado:

| Prueba                                                                           | Resultado esperado                                                                                                                                                                         |
| -------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `gastos_actuales_e_historicos_se_restan_una_vez_y_los_ajustes_respetan_su_fecha` | Inicial 100 − gasto 20 = 80; corregir a 5 deja 95 y a 0 deja 100. Consultas anteriores al ajuste conservan 80. Se comprueban payloads actuales e históricos y eventos originales intactos. |
| `cuentas_no_existen_antes_de_su_creacion_y_consultas_futuras_se_rechazan`        | Sin cuentas antes de su creación; consulta y listado histórico coinciden. Entradas vacías, inválidas y futuras fallan sin escrituras.                                                      |
| `inversa_divide_sin_aproximacion_previa_y_conversion_fuera_de_rango_es_error`    | 88700 ÷ 887 = 100 exactos, sin redondear para ocultar una aproximación. Una conversión fuera de rango o una tasa inválida produce error.                                                   |
| `sqlite_conserva_gastos_corregidos_catalogo_y_base_no_predeterminada_al_reabrir` | Base VES, catálogo propio, gastos corregidos y consultas actuales/históricas se conservan al reabrir SQLite. Rechazos sin nuevos eventos.                                                  |
| `esc01_sqlite_reapertura_anulacion_y_contrato_json_del_frontend`                 | 316100 VES → falta USDT/USD → 350 USD; al anular vuelve a faltar la tasa después de reabrir. Se comprueban nombres y tipos del DTO que consume el frontend.                                |
| `cuentas_movimientos_y_patrimonio_admiten_todas_las_escalas_de_cero_a_ocho`      | El dominio admite cuentas, ingresos y patrimonio en cada escala 0–8 sin cambiar cantidades ni recurrir a flotantes.                                                                        |

Las siete pruebas adicionales de selección de tasas, monedas y patrimonio
integradas desde la rama de backend también siguen activas en `domain.rs` y
`pruebas_tasas_monedas.rs`. El escenario ESC-01 de esa suite tiene `#[test]`:
se ejecuta realmente. Sus fixtures fijan las fechas de creación de las cuentas
para poder consultar octubre de forma independiente del día de ejecución.

Antes de defender, comprobar además en la UI una cuenta USD con inicial 100,
gasto 20 y base USD: tanto Mis cuentas como Patrimonio deben mostrar 80.
Corregir el gasto a 5 debe mostrar 95; una consulta de fecha anterior al ajuste
debe mantener 80 si la cuenta ya existía entonces. La prueba automatizada
controla esas fechas mediante fixtures; no hace falta cambiar el reloj del sistema.

### Procedimiento de comprobación manual

1. Con un perfil de prueba vacío, abre la aplicación desde `app` con
   `npm run tauri -- dev`. No borres una base existente para preparar el caso;
   usa un usuario/perfil del sistema separado si necesitas datos limpios.
2. Crea Efectivo VES `88700`, Banco USD `200` y Billetera USDT `50`.
3. Abre Tasas. Registra USD→VES `887`, fecha `2026-10-20`, fuente `BCV`;
   USDT→VES `1000`, fecha `2026-10-21`, fuente `casa de cambio`.
4. Abre Patrimonio, elige fecha de hoy y base VES. Comprueba saldos por
   cuenta, subtotales, tasas usadas y total `316.100,00 VES`.
5. Cambia a USD. Debe aparecer el par faltante USDT→USD y ningún total
   consolidado. El saldo VES se convierte mediante la inversa de 887.
6. Registra USDT→USD `1`, fecha `2026-10-21`, fuente `estimación propia`.
   Patrimonio debe mostrar `350,00 USD`.
7. Elimina esa tasa. Debe desaparecer del historial activo y volver el aviso,
   sin alterar cuentas, movimientos ni saldos. Regístrala de nuevo para
   continuar. El libro conserva ambos eventos y no modifica el primero.
8. Registra otra USD→VES en la misma fecha y otra en fecha anterior. Comprueba
   el orden del historial y el desempate por último registro. Anula la más
   reciente y verifica que vuelva a aplicar la anterior correspondiente.
9. Intenta registrar sin fecha/fuente, con espacios en fuente, valor cero,
   negativo, más de 8 decimales, fecha futura y monedas iguales. Comprueba el
   campo del error y que el historial no aumente.
10. Crea una moneda `ABC`, nombre `Moneda de prueba`, símbolo `A`, decimales
    `3`; vuelve a Mis cuentas y crea una cuenta `ABC` con saldo `12.345`.
    Registra ABC→USD `2` y confirma su participación en Patrimonio.
11. Consulta una fecha pasada: solo deben aparecer cuentas ya creadas en ese
    día y sus movimientos/tasas hasta esa fecha. No cambian los saldos actuales.
12. Compila el ejecutable con el último comando anterior, cierra la aplicación,
    detén el servidor, desactiva la red y abre `app/target/debug/app`
    (en Windows/macOS usa el ejecutable de tu plataforma). Comprueba mismos
    datos, moneda base, tasas y patrimonio; registra/anula otra tasa sin red y
    vuelve a abrir para confirmar la persistencia en una ventana real.
13. Por separado, levanta el servidor y verifica el ping de Entrega 1. Su caída
    debe afectar únicamente a ese indicador; los flujos financieros son locales.

Pendiente del frontend: ajustar la presentación de monedas propias con cero
posiciones (el formateador todavía muestra un mínimo de dos), revisar visualmente
formularios, cambios de base/errores y tamaños de ventana. El formato ya conserva
hasta 28 posiciones recibidas para conversiones sin pasar por Number; no debe
redondear cada fila antes de sumar.

## Entrega 7: registro de cambios y verificación de INV-17

Las pruebas automatizadas del servidor en `server/src/main.rs` verifican la
generación de eventos inmutables de gastos compartidos y el cumplimiento de la
invariante **INV-17** sin requerir una instancia activa de PostgreSQL ni Axum.

Ejecutar desde la raíz del repositorio:

```bash
cargo test --manifest-path server/Cargo.toml
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo clippy --manifest-path server/Cargo.toml --all-targets -- -D warnings
```

### Control de idempotencia HTTP en `POST /grupos/{id}/gastos`

Las pruebas automatizadas del servidor en `server/src/pruebas/servidor.rs` y `server/src/infraestructura/gastos_db.rs` validan la lectura de `Idempotency-Key`, la huella determinística del gasto, la atomicidad en base de datos y las respuestas HTTP `201`, `200`, `409`, `404` uniforme, `400` y `401`.

| Archivo / prueba | Qué comprueba | Requiere PostgreSQL |
| --- | --- | --- |
| `server/src/main.rs`: `idempotency_key_ausente_devuelve_none` | Permite omitir `Idempotency-Key` devolviendo `None`. | No |
| `server/src/main.rs`: `idempotency_key_valida_se_extrae_correctamente` | Extrae una clave ASCII gráfica sin alteraciones. | No |
| `server/src/main.rs`: `idempotency_key_invalida_responde_400` | Rechaza con `400` claves vacías, largas, con espacios, no ASCII o repetidas. | No |
| `server/src/main.rs`: `precondiciones_mantienen_401_y_404_uniformes` | Verifica respuestas `401` y `404` uniformes en precondiciones. | No |
| `server/src/main.rs`: `mapeo_resultado_gasto_responde_201_200_y_409` | Verifica el mapeo HTTP para creación (`201`), repetición (`200`) y conflicto (`409`). | No |
| `server/src/main.rs`: `mapeo_error_gasto_mantiene_404_uniforme_y_400_entrega_6` | Confirma `404` uniforme y errores `400` de validación heredados de la Entrega 6. | No |
| `server/src/main.rs`: `post_gastos_rechaza_credenciales_ausentes_invalidas_y_vencidas_con_401` | Envía peticiones HTTP al router y verifica `401` sin token, con token inválido y con token vencido. | No |
| `server/src/infraestructura/gastos_db.rs`: `huella_ignora_formato_json_orden_y_decimales_equivalentes` | Confirma que orden de llaves JSON, espacios y decimales equivalentes producen la misma huella. | No |
| `server/src/infraestructura/gastos_db.rs`: `huella_detecta_modificaciones_reales_para_conflicto_409` | Comprueba que modificar cualquier dato del gasto cambia la huella para disparar `409`. | No |
| `server/src/infraestructura/gastos_db.rs`: `idempotencia_atomica_conflicto_y_concurrencia` | Valida rollback en errores, reintentos, conflicto y dos envíos concurrentes con la misma clave. | Sí (`E5_TEST_DATABASE_URL`) |
| `server/src/main.rs`: `post_gastos_idempotencia_http_201_200_409_404_400_y_401` | Verifica extremo a extremo en `POST /grupos/{id}/gastos` los códigos `201`, `200`, `409`, `404` uniforme, `400` y `401` sin duplicar gastos ni eventos. | Sí (`E5_TEST_DATABASE_URL`) |

Ejecutar las comprobaciones unitarias, de formato y de linter desde `server/`:

```bash
cargo test
cargo fmt --check
cargo clippy -- -D warnings
```

Para ejecutar también las pruebas HTTP y de base de datos contra PostgreSQL de pruebas (con `E5_TEST_DATABASE_URL` configurada), desde `server/`:

```bash
cargo test post_gastos_idempotencia_http_201_200_409_404_400_y_401 -- --ignored
cargo test gastos_db::tests::idempotencia_atomica_conflicto_y_concurrencia -- --ignored
```

### Consulta paginada de eventos en `GET /cambios`

Las pruebas automatizadas del servidor en `server/src/pruebas/servidor.rs` y `server/src/infraestructura/sincronizacion_db.rs` validan la autenticación JWT (`401`), la validación del cursor `desde` (`400`), el aislamiento de eventos por usuario (**INV-17**), la ausencia de datos del libro personal (**INV-16**), la paginación ordenada en lotes de máximo 100 eventos, las consultas sin eventos nuevos y el reinicio del cursor a cero.

| Archivo / prueba | Qué comprueba | Requiere PostgreSQL |
| --- | --- | --- |
| `server/src/main.rs`: `validar_cursor_desde_acepta_omitido_cero_y_positivos` | Acepta cursor omitido (como `0`), cero y enteros positivos válidos. | No |
| `server/src/main.rs`: `validar_cursor_desde_rechaza_valores_invalidos_con_400` | Rechaza con `400` cursores vacíos, negativos, con signo, decimales, textuales o fuera de rango. | No |
| `server/src/main.rs`: `respuesta_cambios_serializa_campos_openapi_sin_libro_personal` | Verifica el contrato JSON de `RespuestaCambios` y confirma ausencia de campos personales (**INV-16**). | No |
| `server/src/main.rs`: `respuesta_cambios_rechaza_cursor_invalido_o_lote_excedido` | Impide construir respuestas con posiciones no positivas, cursor negativo o más de 100 eventos. | No |
| `server/src/main.rs`: `get_cambios_rechaza_credenciales_ausentes_invalidas_y_vencidas_con_401` | Envía peticiones HTTP a `GET /cambios` y verifica `401` sin token, con token inválido y con token vencido. | No |
| `server/src/main.rs`: `get_cambios_rechaza_cursor_invalido_con_400` | Envía peticiones HTTP autenticadas con cursores inválidos y verifica respuesta `400` (`cursor_invalido`). | No |
| `server/src/main.rs`: `construir_respuesta_cambios_pagina_en_lotes_y_maneja_vacio_o_reinicio` | Comprueba el armado de lotes de 100 con `hay_mas`, segunda página final, consulta vacía y reinicio desde cero. | No |
| `server/src/infraestructura/sincronizacion_db.rs`: `paginacion_vacia_conserva_cursor_recibido` | Confirma que un lote vacío mantiene `nuevo_cursor` igual al cursor recibido con `hay_mas = false`. | No |
| `server/src/infraestructura/sincronizacion_db.rs`: `paginacion_con_cien_eventos_no_marca_hay_mas` | Verifica que exactamente 100 eventos devuelvan `hay_mas = false` y cursor `100`. | No |
| `server/src/infraestructura/sincronizacion_db.rs`: `paginacion_con_mas_de_cien_recorta_y_marca_hay_mas` | Verifica el recorte a 100 eventos cuando llegan 101 filas, actualizando `nuevo_cursor` con `hay_mas = true`. | No |
| `server/src/main.rs`: `get_cambios_aislamiento_paginacion_y_reinicio_con_postgres` | Comprueba extremo a extremo en `GET /cambios` los códigos `401`/`400`, el aislamiento **INV-17** (excluido y grupo ajeno), la paginación ordenada de 105 eventos, la consulta sin novedades y el reinicio a cero. | Sí (`E5_TEST_DATABASE_URL`) |

Ejecutar las pruebas unitarias, formato y linter desde la raíz del repositorio:

```bash
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo clippy --manifest-path server/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path server/Cargo.toml
```

## Entrega 8: cifrado, respaldos y sincronización personal

La suite automatizada de la Entrega 8 vive en [`app/src-tauri/src/pruebas/respaldo_y_sincronizacion/`](../../app/src-tauri/src/pruebas/respaldo_y_sincronizacion/) (y **no** en `app/src-tauri/tests/`), organizada en los submódulos `exportacion.rs`, `respaldo.rs`, `fusion.rs` y `sincronizacion.rs` registrados desde [`app/src-tauri/src/pruebas/respaldo_y_sincronizacion/mod.rs`](../../app/src-tauri/src/pruebas/respaldo_y_sincronizacion/mod.rs), y se complementa con `respaldo::tests` dentro de [`app/src-tauri/src/respaldo.rs`](../../app/src-tauri/src/respaldo.rs).

El módulo [`app/src-tauri/src/respaldo.rs`](../../app/src-tauri/src/respaldo.rs) define el puerto `CifradorRespaldo`, el encabezado binario en claro `EncabezadoCifrado` (77 bytes en big-endian), los errores tipados `ErrorCifrado`, las advertencias de exportación (`ADVERTENCIA_EXPORTACION_CIFRADA`, `ADVERTENCIA_EXPORTACION_SIN_CIFRAR`, `ResumenExportacion`, `ExportacionBytes`) y dos adaptadores públicos:

- **`CifradorArgon2AesGcm` (adaptador real):** deriva claves con Argon2id (`ParametrosKdf`), cifra y autentica con AES-256-GCM usando los 77 bytes del encabezado binario como AAD y genera sal y nonce aleatorios únicos en cada cifrado.
- **`CifradorMemoria` (adaptador falso en memoria):** implementación ligera para pruebas sin el costo de Argon2id que usa el mismo encabezado binario, valida longitud mínima de frase, oculta el texto plano mediante flujo SHA-256 y detecta alteraciones mediante etiqueta de integridad.

### Pruebas de exportación NDJSON, advertencias y secretos (`pruebas/respaldo_y_sincronizacion/exportacion.rs`)

| Prueba | Qué comprueba |
| --- | --- |
| `exportar_libro_vacio` | Exporta un libro vacío sin cifrar y valida encabezado NDJSON con `cantidad_eventos == 0` sin mutar el libro. |
| `exportar_conserva_eventos` | Exporta eventos en formato NDJSON (**RNF-04**) y comprueba integridad de campos y no mutación del libro. |
| `reconstruir_saldo_exportado` | Ejecuta `tools/reconstruir_saldos.mjs` sobre el NDJSON exportado (**RNF-04**) y verifica coincidencia exacta del saldo (`176.67`) y de eventos (`4`). |
| `importar_archivos_invalidos` | Rechaza identificador de formato inválido, versión no soportada (`99`), archivo incompleto, datos inválidos y JSON malformado sin trazas técnicas (**RNF-18**) ni alteraciones al libro destino. |
| `exportar_importar_moneda_propia` | Exporta e importa un libro con moneda propia de 8 decimales, tasas y correcciones preservando el saldo exacto. |
| `exportar_devuelve_advertencia_en_modo_sin_cifrar_y_cifrado` | Verifica la advertencia devuelta por `exportar_a_archivo` (incluyendo su serialización JSON como `ResumenExportacion`) y `exportar_bytes_con_advertencia` en ambos modos. |
| `exportacion_sin_cifrar_no_incluye_secretos_ni_tokens` | Comprueba ausencia de frase de paso, token Git, usuario Git y token de sesión tanto en la exportación sin cifrar (`.ndjson`) como en los eventos persistidos del libro (**RF-INT-05**). |
| `comandos_tauri_validan_ruta_vacia_y_sugieren_extension` | Comprueba rutas sugeridas (`.ccbackup` y `.ndjson`) y rechazo de rutas vacías o inexistentes en los comandos envoltorio Tauri sin trazas (**RNF-18**). |
| `comandos_tauri_exportan_verifican_e_importan_sin_servidor` | Ejecuta el flujo completo sin servidor en modo claro y cifrado mediante `exportar_copia_seguridad`, `verificar_archivo_cifrado` e `importar_copia_seguridad`. |

### Pruebas de contrato compartidas y privacidad (RF-INT-06)

Las pruebas ubicadas en [`app/src-tauri/src/pruebas/respaldo_y_sincronizacion/respaldo.rs`](../../app/src-tauri/src/pruebas/respaldo_y_sincronizacion/respaldo.rs) ejecutan la función compartida `verificar_contrato_cifrador(&dyn CifradorRespaldo)` contra ambos adaptadores (`contrato_cifrador_real_argon2_aes_gcm` y `contrato_cifrador_falso_en_memoria`), comprobando:

| Aspecto verificado | Evidencia esperada |
| --- | --- |
| Ciclo de ida y vuelta | Cifrar y descifrar recupera el contenido exacto en ambos adaptadores. |
| Sal y nonce únicos | Dos cifrados del mismo contenido generan salidas, sales y nonces distintos. |
| Privacidad en claro (**RF-INT-06**) | Ni la parte en claro del encabezado binario ni el cuerpo cifrado exponen nombres, montos, notas ni frase de paso. |
| Validación de frase | Rechaza frases menores a 12 caracteres (`ErrorCifrado::FraseCorta`) y frases incorrectas (`ErrorCifrado::AutenticacionFallida`). |
| Integridad y formato | Detecta bytes alterados en el cuerpo cifrado o en el encabezado binario, archivos truncados (`ErrorCifrado::FormatoInvalido`) y versiones no soportadas indicando versión encontrada y soportada (`ErrorCifrado::VersionNoSoportada`). |

### Casos automatizados de cifrado de respaldo (`pruebas/respaldo_y_sincronizacion/respaldo.rs`)

| Prueba | Qué comprueba |
| --- | --- |
| `importar_cantidad_declarada_excesiva_rechaza_sin_reservar_memoria` | Rechaza un encabezado NDJSON con `cantidad_eventos` desmesurada antes de reservar memoria excesiva. |
| `contrato_cifrador_real_argon2_aes_gcm` | Ejecuta el contrato completo de `CifradorRespaldo` sobre el adaptador real `CifradorArgon2AesGcm` (Argon2id + AES-256-GCM + AAD). |
| `contrato_cifrador_falso_en_memoria` | Verifica el contrato de `CifradorRespaldo` sobre `CifradorMemoria` y valida exportación/importación completa mediante el puerto. |
| `cifrado_ida_y_vuelta_con_parametros_de_produccion_y_sal_unica` | Cifra dos veces con parámetros estándar de producción (`ParametrosKdf::estandar()`), confirma salidas, sales y nonces distintos, ausencia de texto plano/frase y descifrado exacto de ambos resultados. |
| `dos_exportaciones_del_mismo_libro_generan_sal_y_nonce_unicos` | Exporta el mismo libro dos veces con `exportar_bytes`, deserializa ambos encabezados en claro para verificar salidas, sales y nonces únicos, comprueba ausencia de secretos y valida la importación de ambas copias (incluyendo el adaptador real vía `CifradorRespaldo`). |
| `cifrado_frase_incorrecta_y_archivo_alterado_fallan_sin_modificar_libro` | Verifica privacidad en claro y exige que frase incorrecta, alteración del ciphertext, alteración de parámetros KDF en el encabezado (AAD) y versión no soportada (`99`) fallen con mensaje en español sin trazas técnicas (**RNF-18**) y conservando intactos los eventos previos en SQLite tras cada intento. |
| `cifrado_truncado_falla_con_mensaje_esperado_sin_modificar_libro` | Trunca el respaldo cifrado tanto en el prefijo/encabezado como en el bloque de datos cifrados, exigiendo el mensaje `"Frase de paso incorrecta o archivo dañado."` sin trazas técnicas ni cambios en SQLite. |
| `cifrado_etiqueta_gcm_alterada_falla_sin_modificar_libro` | Altera bytes dentro de los últimos 16 bytes correspondientes a la etiqueta AES-GCM y comprueba rechazo con `"Frase de paso incorrecta o archivo dañado."`, sin trazas técnicas ni cambios en SQLite. |
| `cifrado_formato_invalido_falla_sin_trazas_ni_modificar_libro` | Altera o reemplaza el identificador de formato binario (`FORMATO_CIFRADO`) en importación (con y sin frase) y en `descifrar`, comprobando rechazo claro sin trazas técnicas (**RNF-18**) y libro SQLite intacto. |
| `importar_error_sqlite_oculta_trazas_y_conserva_libro` | Simula un fallo interno de SQLite mediante trigger al insertar eventos y verifica que `importar_bytes` oculte el error crudo de `rusqlite` (**RNF-18**) manteniendo intactos los eventos previos. |
| `validar_frase_doble_rechaza_corta_y_confirmacion_distinta` | Comprueba el rechazo de `validar_frase_doble` ante frases con menos de 12 caracteres útiles (`"frase"`) y confirmaciones que no coinciden (`"confirmacion"`). |
| `exportacion_cifrada_no_incluye_secretos_ni_frase` | Comprueba explícitamente que la exportación cifrada no contiene tokens Git simulados, tokens de sesión ni la frase de paso (**RF-INT-05**). |
| `encabezado_cifrado_expone_solo_metadatos_criptograficos` | Inspecciona directamente `FORMATO_CIFRADO` y `EncabezadoCifrado` (`version`, `algoritmo_kdf`, `algoritmo_cifrado`, `parametros_kdf`, `sal`, `nonce`) y verifica que no exponen datos del libro (**RF-INT-06**). |
| `exportacion_cifrada_no_muta_el_libro` | Verifica explícitamente que `repo.obtener_eventos()` permanece idéntico antes y después de exportar cifrado con `exportar_bytes` y `exportar_a_archivo` (**RF-INT-01**). |
| `importacion_doble_respaldo_cifrado_es_idempotente` | Importa dos veces el mismo respaldo cifrado mediante `importar_bytes` y comprueba `nuevos == 0`, `ya_existian == 3`, cero duplicados y saldo exacto (**ESC-04**). |

### Pruebas de fusión, idempotencia y conflictos (`pruebas/respaldo_y_sincronizacion/fusion.rs`)

| Prueba | Qué comprueba |
| --- | --- |
| `importacion_revierte_todo_si_sqlite_falla_a_mitad_del_lote` | Verifica la atomicidad transaccional de `importar_bytes` haciendo rollback completo si SQLite falla a mitad del lote. |
| `importar_restaura_tasas_y_saldos_en_instalacion_nueva` | Restaura cuentas, movimientos y tasas de cambio en una instalación nueva y confirma idempotencia al reimportar. |
| `importaciones_concurrentes_del_mismo_archivo_no_duplican` | Lanza dos importaciones simultáneas del mismo respaldo sobre la misma base y verifica ausencia de duplicados y saldo exacto. |
| `fusion_idempotente_archivo_antiguo_no_borra_y_conflicto_se_rechaza` | Verifica que importar un archivo antiguo conserva eventos locales posteriores (**INV-14**) y que `fusionar_eventos` rechaza conflictos con `motivo`. |
| `fusion_en_distinto_orden` | Fusiona eventos en órdenes inversos y comprueba convergencia determinista de saldos y patrimonio (**INV-13**). |
| `gastos_de_grupo_descargados_en_dos_dispositivos_convergen_una_sola_vez` | Comprueba que la descarga independiente del mismo gasto de grupo en dos dispositivos converge sin duplicación al fusionar. |
| `importar_archivo_con_conflicto_rechaza_con_motivo_sin_perder_locales` | Pasa un evento conflictivo junto a uno válido por `importar_bytes`, verificando `rechazados` (`evento_id`, `motivo`), preservación local y aplicación del evento válido. |
| `fusionar_eventos_oculta_errores_internos_de_sqlite` | Simula un aborto de SQLite durante `fusionar_eventos` y verifica que no se expongan detalles internos de SQLite ni `rusqlite`. |

### Pruebas de gastos de grupo en cuentas distintas y su resolución (`pruebas/respaldo_y_sincronizacion/fusion.rs`)

Operan sobre dos libros SQLite y llaman a la fusión directamente; no pasan por Git ni por carpeta compartida (el transporte se cubre en las pruebas de sincronización). Ver ADR 016.

| Qué comprueban | Pruebas |
| --- | --- |
| Cuentas distintas y mismo gasto: A → B y B → A, sin rechazos, mismos eventos y saldos, repetir no duplica | `gasto_de_grupo_en_cuentas_distintas_converge_sincronizando_a_luego_b`, `..._b_luego_a` |
| Dos variantes con ids distintos se proyectan una sola vez | `variantes_con_ids_distintos_se_proyectan_una_sola_vez_a_luego_b`, `..._b_luego_a` |
| El id depende de la cuenta y es estable | `id_de_evento_de_gasto_de_grupo_depende_de_la_cuenta_y_es_estable` |
| Misma cuenta (caso que ya funcionaba) | `gastos_de_grupo_descargados_en_dos_dispositivos_convergen_una_sola_vez`, `parte_pendiente_y_descarga_directa_con_la_misma_cuenta_generan_el_mismo_evento` |
| Partes pendientes | `parte_pendiente_con_cuenta_distinta_converge_sincronizando_a_luego_b`, `..._b_luego_a`, `parte_pendiente_ya_aplicada_por_fusion_no_crea_una_segunda_variante` |
| Conflicto heredado (mismo id, cuentas distintas) | `conflicto_heredado_se_informa_en_ambos_sentidos_y_no_modifica_los_libros`, `conflicto_heredado_se_resuelve_con_un_evento_nuevo_sin_tocar_el_evento_en_conflicto`, `conflicto_heredado_se_marca_como_resuelto_solo_despues_de_la_resolucion` |
| Interrupción durante la fusión y durante la resolución | `fusion_interrumpida_con_conflicto_heredado_no_deja_cambios_parciales`, `interrupcion_al_guardar_la_resolucion_no_deja_cambios_y_se_puede_reintentar`, `interrupcion_al_recibir_la_resolucion_no_deja_cambios_parciales` |
| Proyección de la resolución | `resolucion_mueve_el_gasto_a_la_cuenta_elegida_y_ambos_dispositivos_convergen`, `resolucion_hacia_una_cuenta_inexistente_se_ignora_sin_romper_el_libro`, `con_varias_resoluciones_gana_la_ultima_sin_importar_el_orden_de_llegada`, `evento_de_resolucion_de_gasto_de_grupo_se_valida_por_sus_campos` |
| Operaciones del repositorio | `resolver_cuenta_registra_un_evento_nuevo_y_ambos_dispositivos_convergen`, `resolver_cuenta_rechaza_gasto_o_cuenta_inexistente_sin_tocar_el_libro`, `resolver_por_id_de_conflicto_equivale_a_resolver_por_gasto_del_servidor`, `resolver_por_id_rechaza_eventos_que_no_son_gastos_de_grupo_sin_tocar_el_libro` |

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::fusion -- --test-threads=1
```

### Pruebas de sincronización personal, contratos de transporte y privacidad (`pruebas/respaldo_y_sincronizacion/sincronizacion.rs`)

Las pruebas de contrato de [`app/src-tauri/src/pruebas/respaldo_y_sincronizacion/sincronizacion.rs`](../../app/src-tauri/src/pruebas/respaldo_y_sincronizacion/sincronizacion.rs) ejecutan `ejecutar_contrato_transporte` contra los tres adaptadores del puerto `TransporteSincronizacion` (**RNF-14**, **RNF-15**): `TransporteMemoria`, `TransporteCarpeta` y `TransporteGit`.

| Prueba | Qué comprueba |
| --- | --- |
| `publicacion_fallida_no_marca_lote_local_como_leido` | Verifica que un fallo al publicar en el destino no marca lotes ni eventos locales como enviados y permite reintentar luego sin pérdida de datos. |
| `contrato_transporte_memoria_ambos_ordenes_y_privacidad` | Ejecuta el contrato **RNF-14** sobre `TransporteMemoria` en ambos órdenes (convergencia Ejemplo 2.6, idempotencia, inmutabilidad de lotes) y confirma cifrado y privacidad en todos los bytes almacenados. |
| `contrato_transporte_carpeta_compartida_ambos_ordenes_y_escritura_atomica` | Ejecuta el contrato **RNF-14** sobre `TransporteCarpeta` en ambos órdenes e ignora archivos temporales `.tmp-*` para garantizar escritura atómica. |
| `contrato_transporte_git_real_ambos_ordenes_y_sin_credenciales_en_disco` | Ejecuta el contrato **RNF-14** sobre `TransporteGit` contra un repositorio `bare` local (sin y con `CredencialesGit`) comprobando lotes cifrados y ausencia de frase y credenciales en `.git/config`, URL remota, archivos `.ccsync` en disco, repositorio remoto y scripts temporales `GIT_ASKPASS`. |
| `reintento_ante_remoto_actualizado_y_errores_sin_perdida_de_datos` | Comprueba mensajes claros ante destino inaccesible o credenciales rechazadas y reintento automático tras `RemotoActualizado` sin perder eventos. |
| `git_conserva_carpeta_existente_que_no_es_repositorio` | Verifica que `TransporteGit::preparar()` falla sin borrar ni alterar una carpeta existente que no sea un repositorio Git. |
| `secretos_no_se_guardan_en_sqlite_ni_en_url_git` | Rechaza URLs Git con credenciales incrustadas y comprueba que ni la frase de paso ni el token Git se guardan en `.sqlite` ni en los eventos persistidos del libro. |
| `sincronizacion_incremental_solo_envia_eventos_faltantes_rnf10` | Verifica la incrementalidad (**RNF-10**): tras un lote inicial de 26 eventos, una segunda sincronización envía solo un lote con los 2 eventos nuevos. |
| `validacion_de_transporte_rechaza_lotes_y_dispositivos_con_rutas_inseguras` | Rechaza rutas de dispositivo con traversal (`../`), lotes inexistentes y encabezados NDJSON con versión no soportada. |
| `contrato_almacen_secretos_memoria` | Verifica guardar, leer, sobrescribir y eliminar frase de paso y token Git sobre `AlmacenSecretosMemoria`. |
| `contrato_almacen_secretos_so` | Ejecuta el mismo contrato de `AlmacenSecretos` sobre el llavero real del sistema operativo (`#[ignore]`). |
| `limpiar_configuracion_sync_elimina_config_local_y_secretos` | Confirma que `limpiar_configuracion_sync` borra configuración local y secretos de forma idempotente. |
| `fallo_almacen_secretos_no_se_silencia_y_devuelve_mensaje_claro` | Comprueba que errores de `AlmacenSecretos` no se silencian y devuelven un mensaje claro sin trazas técnicas ni secretos (**RNF-18**). |

### Casos automatizados de validación de frase de paso (`respaldo.rs`)

| Prueba | Qué comprueba |
| --- | --- |
| `validar_frase_minima_rechaza_vacia` | Rechaza la frase vacía indicando el campo `"frase"` con mensaje legible y sin trazas técnicas. |
| `validar_frase_minima_rechaza_solo_espacios_y_blancos` | Rechaza frases de 12 o más espacios y otros caracteres en blanco (`\t`, `\n`, `\r`) sobre el campo `"frase"`. |
| `validar_frase_minima_rechaza_relleno_con_espacios` | Rechaza frases con menos de 12 caracteres útiles rellenas con espacios en los extremos (`"   abc123   "`, `"  12345678901  "`). |
| `validar_frase_minima_rechaza_once_caracteres_ascii_y_unicode` | Rechaza frases de exactamente 11 caracteres tanto en ASCII como en Unicode multibyte (aunque superen 12 bytes UTF-8). |
| `validar_frase_minima_acepta_doce_caracteres_ascii_y_unicode` | Acepta frases válidas de exactamente 12 caracteres útiles en ASCII y en Unicode multibyte. |
| `validar_frase_doble_rechaza_frase_invalida_y_confirmacion_distinta` | Verifica que frases inválidas fallen en `"frase"`, que confirmaciones distintas o con un espacio extra fallen en `"confirmacion"`, y que la comparación exacta acepte coincidencias válidas en ASCII y Unicode. |

Ejecutar las pruebas, formato y linter de la Entrega 8 desde la raíz del repositorio:

```bash
cargo fmt --manifest-path app/src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path app/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::exportacion
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::respaldo
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::fusion
cargo test --manifest-path app/src-tauri/Cargo.toml pruebas_respaldo_y_sincronizacion::sincronizacion
cargo test --manifest-path app/src-tauri/Cargo.toml respaldo::tests
```

Para ejecutar opcionalmente la prueba del almacén de secretos contra el llavero activo del sistema operativo:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml contrato_almacen_secretos_so -- --ignored --nocapture
```

En escritorio, si el llavero deniega el acceso a la comprobación inicial, la prueba imprime `OMITIDA` y termina sin ejecutar el contrato. Desbloquea el llavero y vuelve a lanzar el comando para verificar la escritura, lectura y eliminación de secretos. Cualquier fallo del contrato después de comprobar el acceso sigue fallando la prueba.

## Entrega 9: categorías, presupuestos y valoraciones

Para los comandos de frontend, rendimiento y los resultados de integración, consulta [verificación de la entrega 9](../entrega-9-verificacion.md).

### Pruebas de la bd local

Para esta entrega tenemos 13 pruebas en el archivo [`pruebas_bd9.rs`](../../app/src-tauri/src/pruebas/cuentas_y_movimientos/pruebas_bd9.rs).

Los resultados que obtuvimos al correr las pruebas y las cosas que aun falta revisar están en el [documento de verificación de la bd de la Entrega 9](../entrega-9-verificacion-bd.md).

La idea de estas pruebas es revisar que podamos usar las categorías y los presupuestos nuevos sin perder los movimientos que ya teníamos guardados de antes.

También queremos comprobar que, si cambiamos el nombre de una categoría, la archivamos o registramos otra tasa de cambio, los movimientos anteriores y los saldos de las cuentas sigan siendo iguales.

Las pruebas usan SQLite real y no una bd en memoria. Creamos archivos temporales para cada caso y, en varios de ellos, cerramos y volvemos a abrir el libro para ver si se quedaron los datos (no hace falta iniciar el servidor ni entrar con una cuenta de usuario para correrlas).

### Cómo correr las pruebas

Desde la raíz del repositorio podemos correr las pruebas del dominio, aplicación y de Tauri por separado:

```bash
cargo test --manifest-path app/crates/dominio/Cargo.toml
cargo test --manifest-path app/crates/aplicacion/Cargo.toml
cargo test --manifest-path app/src-tauri/Cargo.toml
```

Si queremos correr nada mas las pruebas de la bd de la Entrega 9, usamos:

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml --lib pruebas_bd9
```

También tenemos el crate `app/crates/pruebas-bd`, que hace que podamos correr estas mismas pruebas sin cargar Tauri.

Lo que hacemos es usar directamente los archivos del repositorio SQLite, respaldo y sincronización que ya tiene la aplicación, en vez de crear otras implementaciones para las pruebas.

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml pruebas_bd9
```

Si ya de antes compilamos las dependencias, podemos intentar aprovechar los archivos de esa compilación:

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml --target-dir app/src-tauri/target --offline pruebas_bd9
```

La opción `--offline` sirve si ya tenemos todas las dependencias necesarias descargadas, pero si faltan, debemos obtenerlas antes de poder correr las pruebas sin conexión.

### Qué revisamos en cada prueba

| Prueba | Qué revisamos |
| --- | --- |
| `reabrir_libro_anterior` | Creamos una bd con eventos de las entregas anteriores y chequeamos que podamos abrirla, cambiar el nombre de una categoría y archivarla sin cambiar los movimientos ni el saldo. |
| `consultar_categorias_y_movimientos` | Revisamos las categorías activas y archivadas y los filtros de movimientos por categoría, subcategoría, cuenta y fecha. También revisamos que no se puedan crear categorías inválidas. |
| `presupuestos_por_mes_al_reabrir` | Guardamos varios cambios de un presupuesto, volvemos a abrir el libro y vimos el límite que tenía en cada mes. |
| `presupuestos_invalidos_no_se_guardan` | Revisamos que no se guarden presupuestos con montos inválidos, porcentajes fuera del rango permitido, meses inválidos o categorías que no son. |
| `consultar_gastos_con_ajustes_y_grupos` | Consultamos los gastos de un mes tomando en cuenta los ajustes y gastos de grupo, sin incluir ingresos ni gastos de otros meses. |
| `conservar_valoracion_al_cambiar_tasas` | Registramos tasas nuevas y eliminamos una tasa del catálogo para ver si un gasto anterior sigue usando la tasa que tenía guardada. |
| `gasto_sin_tasa_y_conversion_inversa` | Vemos qué pasa cuando falta una tasa y tenemos que hacer una conversión en sentido inverso. |
| `fallo_al_guardar_valoracion_revierte_el_gasto` | Provocamos un error al guardar la valoración para revisar que tampoco quede guardado el gasto. |
| `exportar_e_importar_todos_los_eventos_e9` | Exportamos los 8 tipos de eventos nuevos (con y sin cifrado) y revisamos que podamos importarlos más de una vez sin repetirlos. |
| `error_en_importacion_no_deja_eventos_a_medias` | Provocamos un error en SQLite en una importación para ver si se revierten los cambios que se hicieron antes del error. |
| `eventos_repetidos_no_modifican_el_libro` | Revisamos qué pasa al recibir eventos que ya tenemos y otros que tienen el mismo id pero datos distintos. |
| `sincronizar_libros_y_reabrir_sin_duplicados` | Usamos 2 libros y una carpeta compartida, hacemos cambios en ambos y revisamos que tengan los mismos eventos luego de sincronizarlos. También volvemos a abrirlos y repetimos la sincronización. |
| `cambios_de_categorias_no_alteran_el_libro` | Comparamos las filas de SQLite antes y después de renombrar y archivar categorías, y revisamos que los saldos, gastos, ajustes, presupuestos y valoraciones se conserven. |

### Cómo repetir los casos por separado

#### 1. Categorías y movimientos anteriores

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml reabrir_libro_anterior
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml cambios_de_categorias_no_alteran_el_libro
```

En el primer caso creamos una cuenta con 100 USD y 2 gastos de 10 y 7.50 USD que usan una categoría guardada con el formato anterior.

Luego cambiamos el nombre de esa categoría y la archivamos. El saldo tiene que seguir siendo de 82.50 USD, los movimientos deben mostrar el nombre nuevo y sus eventos originales deben estar igual.

En el segundo caso usamos 2 cuentas, una en USD y otra en EUR. Renombramos y archivamos una categoría y una subcategoría por separado.

Luego de cada cambio volvemos a abrir la bd y los saldos deben seguir siendo 85.50 USD y 85 EUR.

También CHEQUEAMOS que las categorías archivadas no se puedan usar para gastos nuevos, pero que sus gastos anteriores aun salgan en las consultas.

#### 2. Consultas de categorías y movimientos

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml consultar_categorias_y_movimientos
```

Tenemos una categoría con varias subcategorías y registramos gastos en 2 cuentas y distintos meses.

Al revisar los gastos de noviembre deberia salir lo siguiente:

| Filtro | Movimientos | Subtotal |
| --- | --- | --- |
| Categoría principal | 3 | -35 USD |
| Categoría principal y primera cuenta | 2 | -30 USD |
| Subcategoría Café y primera cuenta | 1 | -10 USD |

También vemos si podemos seguir revisando estos movimientos después de archivar su categoría.

#### 3. Presupuestos de meses anteriores

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml presupuestos_por_mes_al_reabrir
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml presupuestos_invalidos_no_se_guardan
```

Definimos un presupuesto de 100 USD para Octubre, luego lo cambiamos 2 veces en Noviembre y lo quitamos en Diciembre.

Cerramos el libro y lo abrimos de nuevo para revisar qué presupuesto tenemos en cada mes.

| Mes | Límite esperado | Umbral de aviso |
| --- | --- | --- |
| Septiembre | Sin presupuesto | - |
| Octubre | 100 USD | 80% |
| Noviembre | 160 USD | 90% |
| Diciembre | Sin presupuesto | - |
| Enero del año siguiente | Sin presupuesto | - |

La idea es que los cambios de Noviembre y Diciembre no hagan que perdamos el límite que ya teníamos en Octubre.

También tratamos de guardar presupuestos inválidos y revisamos que esos intentos no agreguen eventos al libro.

#### 4. Gastos y ajustes

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml consultar_gastos_con_ajustes_y_grupos
```

Registramos un gasto de 20.50 USD y luego lo corregimos a 12.50 USD.

También tenemos un gasto de grupo de 7.25 USD, un ingreso y otro gasto de Diciembre.

Al revisar Noviembre debe salir el gasto corregido y el gasto de grupo, pero el ingreso y gasto de Diciembre no deben salir en esa consulta.

Si filtramos por la categoría principal del gasto corregido, solo debe salir ese gasto con su ajuste.

#### 5. Tasas de cambio y valoraciones

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml conservar_valoracion_al_cambiar_tasas
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml gasto_sin_tasa_y_conversion_inversa
```

Registramos un gasto de 30 USD cdel 10 de Noviembre y una tasa de 887 VES por dólar.

El valor del gasto en bs debe ser 26610 VES.

Luego registramos una tasa de 900 VES por dólar del 20 de Noviembre y otra con una fecha anterior al gasto, también quitamos del catálogo la tasa que usamos originalmente.

Al volver a abrir el libro, el gasto anterior debe seguir usando la tasa de 887 VES por dólar. Un gasto nuevo del 22 de noviembre debe usar la tasa de 900.

En la otra prueba empezamos con un gasto en EUR sin tener una tasa para pasarlo a USD. Revisamos que nos muestre que falta la tasa y que podamos hacer la conversión inversa cuando tengamos una que sirva.

#### 6. Errores al guardar eventos

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml fallo_al_guardar_valoracion_revierte_el_gasto
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml error_en_importacion_no_deja_eventos_a_medias
```

Para estas pruebas provocamos errores en SQLite usando triggers.

En el primer caso hacemos que falle el guardado de la valoración de un gasto. El gasto tampoco debe quedar guardado y el saldo debe seguir siendo 100 USD. Luego quitamos el trigger y volvemos a registrar el gasto. Esta vez esperamos un saldo de 85 USD.

En el segundo caso provocamos un error mientras se importan los eventos de otro libro.

La idea es que el libro destino se quede como estaba antes de importar y ya luego quitamos el trigger y repetimos la importación para ver si se pueden guardar todos los eventos.

#### 7. Respaldos e importaciones repetidas

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml exportar_e_importar_todos_los_eventos_e9
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml eventos_repetidos_no_modifican_el_libro
```

Creamos un libro con categorías, presupuestos, gastos y valoraciones, lo exportamos y luego lo importamos en otro libro, esto lo con un respaldo sin cifrar y uno cifrado, después volvemos a abrir el libro destino e importamos el mismo archivo (la segunda importacion no puede agregar eventos nuevos).

Tambien probamos con una clave incorrecta y eventos con el mismo id pero datos distintos, para ver que no se modifique lo que ya teníamos guardado.

#### 8. Sincronización entre 2 libros

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml sincronizar_libros_y_reabrir_sin_duplicados
```

Para esta prueba usamos 2 archivos SQLite distintos y una carpeta temporal compartida.

Primero sincronizamos los eventos de un libro con el otro, luego hacemos algunos cambios desde el segundo libro, como un cambio de nombre de una categoría, un presupuesto y un gasto nuevo.

Volvemos a sincronizar y revisamos si ambos libros tienen los mismos eventos.

Cerramos y abrimos los 2 libros y hacemos otra sincronización. En esta última no se deberian enviar ni recibir eventos, porque los 2 libros ya tienen la misma informacion.

También revisamos que los 2 tengan el mismo presupuesto y que el saldo de la cuenta sea de 60 USD.

#### 9. Conflictos pendientes de sincronización personal

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml conflicto_sync
```

Para estas pruebas cerramos y volvemos a abrir el libro para ver si se siguen guardando los conflictos que recibimos, también hacemos varias sincronizaciones para ver que no se guarde el mismo conflicto más de una vez, luego elegimos otra cuenta para resolver el conflicto del gasto y volvemos a abrir el libro para ver si se guardó el cambio y si el evento original sigue igual.

También vemos qué pasa si recibimos un ingreso junto a un conflicto, pues el ingreso se debería guardar igual. Hacemos otra prueba con un conflicto al crear una cuenta.

Usamos la tabla `sync_personal_conflictos` para guardar los conflictos sin tocar los eventos originales del libro ni los respaldos. En `rechazados` tenemos los eventos que no se pudieron añadir en la última sincronización y en `conflictosPendientes` los conflictos que aun debemos resolver.

Para ver los conflictos desde la interfaz usamos `invoke("consultar_conflictos_sync", { soloPendientes: true })`. Si queremos ver los que ya resolvimos, cambiamos el `true` por `false`, pero no hace falta volver a sincronizar para verlos.

#### 10. Resoluciones de conflictos de sincronización

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml resolucion_sync
```

Para estas pruebas lo primero que hacemos es mandar 2 resoluciones, una para una cuenta que no existe y otra para una cuenta que tiene una moneda distinta a la del gasto, la idea es ver que se guarden las resoluciones que recibimos, pero que los saldos sigan igual y que el conflicto siga pendiente. También intentamos hacer lo mismo desde nuestro libro, pero en ese caso no se deberían guardar.

Luego mandamos un conflicto junto con una resolución válida para ver si el gasto queda en la cuenta que elegimos. También mandamos varias resoluciones en distinto orden para ver que se tome la última según la fecha de registro, el dispositivo y el id.

Y por último vemos qué pasa si los gastos tienen otros datos distintos aparte de la cuenta, pues en ese caso el conflicto no se debería resolver con solo cambiar la cuenta.


#### 11. Recuperación de sincronizaciones interrumpidas

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml reintento_sync
```

Para estas pruebas lo primero que hacemos es provocar fallos al guardar los eventos, los conflictos y los marcadores en SQLite, luego cerramos y volvemos a abrir el libro para ver que no se haya guardado solo una parte del lote. Quitamos el fallo y volvemos a sincronizar para revisar los eventos, los conflictos y los saldos.

También vemos qué pasa si falla la publicación después de recibir los eventos del otro libro, pues al volver a sincronizar no se deberían perder los conflictos ni crear otro lote con los mismos eventos. Hacemos algo parecido con una carpeta compartida, pero esta vez el lote ya está escrito y el fallo ocurre al guardar los marcadores o la fecha de la última sincronización.

Y por último usamos un repositorio Git local para ver qué pasa si dejamos un lote sin publicar mientras otro dispositivo manda nuevos eventos. La idea es que los 2 libros acaben con los mismos eventos y saldos, que no se dupliquen los lotes y que no se mande el archivo que quedó a medio escribir. 

#### 12. Monedas, montos y fechas en SQLite

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml montos_con_varios_decimales_en_sqlite
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml fechas_de_cuentas_y_transferencias_anteriores
```

Creamos una moneda de 8 decimales y una cuenta en USDT. Hacemos varios movimientos y recibimos un gasto de grupo para ver si se guardan bien los montos. Tambien mandamos el mismo gasto de nuevo y probamos con montos invalidos. Al volver a abrir la bd vemos que los saldos y el cursor sigan como estaban.

Para las fechas probamos con una cuenta vieja que no tenia guardado el dia en que se creo y otra que si, la idea es que podamos seguir abriendo los libros anteriores sin aceptar transferencias con fechas erroneas en los libros nuevos.

#### 13. Migraciones de monedas y montos en PostgreSQL

```bash
cargo test --manifest-path server/Cargo.toml migraciones_monedas_y_precision -- --ignored
```

Primero armamos las tablas que teniamos de antes y guardamos un gasto en USD, luego aplicamos las migraciones nuevas y vemos que los datos anteriores sigan iguales y tambien probamos con USDT, una moneda de 5 letras y montos de hasta 8 decimales.

Ya luego intentamos guardar montos negativos, montos con muchos decimales y codigos de monedas invalidos en la bd de pruebas y ya al acabar deshacemos los cambios.

Para ejecutar esta prueba hay que tener E5_TEST_DATABASE_URL configurada con la bd cuentas_claras_pruebas. No se puede usar la bd de produccion.

#### 14. Cierre de sesion y cambio de libro

```bash
cargo test --manifest-path app/src-tauri/Cargo.toml --lib cierre_anterior_no_cambia_el_libro
```

Para esta prueba hicimos una cuenta y simulamos que llega una peticion para cerrar una sesion anterior. Corroboramos que no se cierre la sesion actual ni se cambie el libro y luego cerramos la sesion que estamos usando y vemos que podamos recuperar la cuenta al volver a abrir su libro.

#### 15. Consultas al aplicar gastos de grupo

```bash
cargo test --manifest-path app/crates/pruebas-bd/Cargo.toml lote_grande_conserva_saldos_y_eventos
```

Antes, cada vez que aplicabamos una parte de un gasto de grupo volviamos a leer el libro para buscar cuando se habia creado la cuenta. Si nos llegaban muchos gastos solo acababamos leyendo los mismos eventos muchas veces.

Ahora leemos los eventos antes de aplicar las partes y guardamos en la memoria los datos que necesitamos de las cuentas, monedas y categorias. Tambien guardamos los ids de los gastos que ya se aplicaron para no tener que andarlos buscando uno por uno.

Para probar esto armamos 2 libros con las mismas cuentas y mandamos un lote de 100 gastos. En uno aplicamos todos los gastos de una y en el otro los dejamos pendientes hasta elegir las cuentas, luego comparamos los eventos y saldos de los 2 libros. Tambien mandamos otra vez el mismo lote para ver que no se repitan los gastos.

Para el rendimiento de los informes seguimos usando la prueba de los 50000 movimientos que ya teniamos de antes.

```bash
cargo test --release --manifest-path app/crates/pruebas-bd/Cargo.toml rendimiento_informes_50000_movimientos -- --ignored --nocapture
```
