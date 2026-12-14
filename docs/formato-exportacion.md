# Formato de Exportación y Reconstrucción del Libro (RNF-04)

Este documento describe el formato de archivo utilizado por **Cuentas Claras** al exportar copias de seguridad del libro personal (tanto sin cifrar como cifradas) y en los lotes de sincronización entre dispositivos propios.

El objetivo es que cualquier persona pueda leer sus datos y **reconstruir exactamente sus cuentas, movimientos, tasas y saldos sin necesidad de la aplicación** (RNF-04).

---

## 1. Principios de Privacidad y Determinismo

- El archivo exportado contiene **únicamente eventos inmutables del libro personal**.
- **Nunca** incluye contraseñas, tokens de sesión, credenciales de Git ni la frase de paso (RF-INT-05).
- Cada evento posee:
  - `id`: identificador único (UUID).
  - `tipo`: nombre del tipo de evento.
  - `momento_registro`: fecha y hora UTC en formato RFC 3339 (ISO 8601).
  - `dispositivo_origen`: identificador único de la instalación que lo originó (o `"servidor"` para partes de gastos de grupo derivadas del servidor).
  - `datos`: objeto JSON con la carga útil específica del tipo de evento.
- **Orden determinista de proyección**: para derivar los saldos, los eventos se deduplican por `id` y se ordenan ascendentemente por la tupla:
  1. `momento_registro` (instante UTC)
  2. `dispositivo_origen` (orden lexicográfico)
  3. `id` (orden lexicográfico)

  Reglas adicionales de proyección para gastos de grupo (ADR 016):

  - De varios `GastoDeGrupoAplicado` con el mismo `evento_servidor_id`, solo suma el primero en este orden. Los demás se omiten si son idénticos salvo `cuenta_id`; si difieren en otro campo, el libro es inconsistente.
  - Los eventos `GastoDeGrupoCuentaResuelta` se aplican al final, una vez recorridos todos los eventos (ver 3.10).

---

## 2. Formato en Claro (NDJSON — JSON Lines)

Cuando se exporta sin cifrar (o una vez descifrado un respaldo cifrado), el contenido es texto UTF-8 estructurado en **NDJSON** (un objeto JSON válido por línea).

### Línea 1: Encabezado

```json
{"formato":"cuentas-claras-libro","version":1,"fecha_exportacion":"2026-11-26T22:00:00Z","cantidad_eventos":42}
```

| Campo | Tipo | Descripción |
|---|---|---|
| `formato` | `string` | Siempre `"cuentas-claras-libro"`. |
| `version` | `number` | Versión entera del esquema. Versión actual soportada: `1`. |
| `fecha_exportacion` | `string` | Marca temporal RFC 3339 UTC en la que se generó el archivo. |
| `cantidad_eventos` | `number` | Número exacto de líneas de eventos que siguen al encabezado. |

### Líneas 2..N+1: Eventos

Cada línea posterior representa un evento inmutable:

```json
{"id":"...","tipo":"CuentaCreada","momento_registro":"2026-11-20T10:00:00Z","dispositivo_origen":"8f9c...","datos":{...}}
```
### Lectura e importación del archivo

Primero revisamos que el archivo tenga el formato y la versión que estamos usando, que las fechas estén en UTC y que la cantidad de eventos coincida con la del encabezado. También chequeamos el id, el dispositivo de origen y los datos de cada evento.

Luego vemos cuáles de esos eventos tenemos guardados. Si no tenemos un evento lo agregamos, si ya lo tenemos con los mismos datos lo dejamos como está y si tiene el mismo id pero otros datos, lo rechazamos.

Antes de guardar los eventos nuevos revisamos que se pueda reconstruir el libro. Los guardamos en una sola transacción para que, si algo falla, no se guarde solo una parte de los eventos.

Al final mostramos cuántos eventos añadimos, cuántos ya teníamos y cuáles rechazamos junto con el motivo. Si el conflicto es por la cuenta de un gasto de grupo, lo marcamos como resuelto cuando la última decisión es válida y el gasto queda en la cuenta elegida y si no se puede aplicar la decisión, mostramos el motivo y el conflicto queda pendiente. El evento recibido sigue saliendo como rechazado porque no sustituimos el original.

Con los eventos nuevos también revisamos los datos de las categorías, los presupuestos y las valoraciones y si los datos son inválidos o no podemos reconstruir el libro con ellos, entonces no guardamos el lote.

Antes y después de agregar los eventos recibidos vemos si hay valoraciones que aun no hemos guardado. Si hallamos alguna que podamos completar, la guardamos en la misma transacción.

Si nos llega una valoración con el mismo id que otra que ya tenemos, pero con una tasa distinta, entonces conservamos la que tenemos guardada y mostramos el conflicto en el informe de la fusión. Aun faltaria completar el manejo de estos conflictos en la sincronización.

Los eventos de categorías, presupuestos y valoraciones también estan en los archivos cifrados y en los lotes de sincronización. Aun usamos el mismo formato de la Entrega 8 y no mandamos estos datos personales al servidor de Cuentas Claras.

---

## 3. Catálogo de Tipos de Evento

Todos los montos y tasas se serializan como **cadenas decimales exactas** (por ejemplo `"151.67"`), nunca como números de punto flotante (`float`).

### 3.1. `CuentaCreada`
Registra una cuenta personal nueva. Su moneda es inmutable.

```json
{
  "cuenta_id": "uuid-cuenta",
  "nombre": "Efectivo USD",
  "tipo": "efectivo",
  "saldo_inicial": { "cantidad": "151.67", "moneda": "USD" }
}
```
- `tipo`: `"efectivo"`, `"banco"` o `"billetera digital"`.
- Efecto: crea la cuenta con `saldo = saldo_inicial.cantidad`.

### 3.2. `CategoriaCreada`
Registra una categoría personalizada adicional a las de fábrica.

```json
{
  "nombre": "Mascotas",
  "tipo": "gasto"
}
```
- `tipo`: `"gasto"` o `"ingreso"`.

### 3.3. `MovimientoRegistrado`
Registra un ingreso o un gasto sobre una cuenta existente.

```json
{
  "movimiento_id": "uuid-movimiento",
  "cuenta_id": "uuid-cuenta",
  "tipo": "gasto",
  "monto": { "cantidad": "20.00", "moneda": "USD" },
  "fecha": "2026-11-24",
  "categoria": "Alimentación",
  "categoria_id": "uuid-alimentacion",
  "nota": "Almuerzo"
}
```
- Efecto sobre la cuenta `cuenta_id`:
  - Si `tipo == "ingreso"`: `saldo += monto.cantidad`.
  - Si `tipo == "gasto"`: `saldo -= monto.cantidad`.
- `categoria_id`: id de la categoría o subcategoría del movimiento, este campo es opcional porque los movimientos antiguos no lo tenian y queremos que se puedan seguir leyendo.
- `categoria`: es el nombre que tenía la categoría cuando se registró el movimiento. Si tenemos el id, lo usamos para buscar y mostrar su nombre actual.
- Si corregimos un movimiento, el ajuste sigue perteneciendo a la misma categoría que el movimiento original.

### 3.4. `MovimientoCorregido`
Corrige el monto de un movimiento previo mediante un ajuste inmutable (nunca borra ni edita el original).

```json
{
  "ajuste_id": "uuid-ajuste",
  "movimiento_original_id": "uuid-movimiento",
  "cuenta_id": "uuid-cuenta",
  "monto_correcto": { "cantidad": "25.00", "moneda": "USD" },
  "diferencia": "-5.00",
  "fecha": "2026-11-24",
  "nota": "Corrección de movimiento"
}
```
- `diferencia`: cadena decimal con signo que indica el efecto neto sobre el saldo (`+` incrementa, `-` disminuye).
- Efecto sobre `cuenta_id`: `saldo += diferencia`.

### 3.5. `GastoDeGrupoAplicado`

Registra la parte personal de un gasto compartido descargado de un grupo. Su `movimiento_id` se deriva de forma determinista de `evento_servidor_id`. El `id` del evento se deriva de `cuenta_id` y `evento_servidor_id`, de modo que dos dispositivos que eligieron cuentas distintas generan eventos con ids distintos. Los libros creados por versiones anteriores derivan el `id` solo de `evento_servidor_id`.

```json
{
  "movimiento_id": "uuid-derivado-mov",
  "cuenta_id": "uuid-cuenta",
  "evento_servidor_id": "uuid-evento-servidor",
  "grupo_id": "uuid-grupo",
  "gasto_id": "uuid-gasto",
  "concepto": "Viaje · Hotel",
  "fecha": "2026-11-20",
  "monto": { "cantidad": "33.33", "moneda": "USD" },
  "incluye_centimos_redondeo": false
}
```

- Efecto sobre `cuenta_id`: `saldo -= monto.cantidad`.
- Solo se aplica una vez por `evento_servidor_id`: si el libro contiene varias variantes que solo difieren en `cuenta_id`, suma la primera en el orden determinista y las demás se conservan sin sumar.
- Al reconstruir un gasto de grupo también podemos leer el campo opcional `categoria_id`, que dice a cuál categoría personal pertenece.
- Si no tenemos ese campo, usamos la categoría "Otros gastos" para las consultas de gastos y presupuestos, dejando el concepto original del gasto.
- La idea es que si el usuario cambia la categoría de un grupo, ese cambio nada mas afecta a los gastos que se descarguen después.

Por ahora, la selección de categorías de grupo guarda el nombre de la categoría en vez de su id en la rama donde se está desarrollando. Faltaria integrar esa parte con los ids de las categorías del libro.

### 3.6. `MonedaCreada`
Agrega una moneda propia al catálogo base (`USD`, `VES`, `EUR`, `USDT`).

```json
{
  "codigo": "BTC",
  "nombre": "Bitcoin",
  "simbolo": "₿",
  "decimales": 8
}
```

### 3.7. `TasaRegistrada`
Registra una tasa de cambio con fecha y fuente.

```json
{
  "id": "uuid-tasa",
  "origen": "USD",
  "destino": "VES",
  "valor": "45.50",
  "fecha": "2026-11-24",
  "vigenteHasta": "2026-11-30",

  "fuente": "BCV"
}
```

La fecha sigue siendo el inicio de vigencia de la tasa. El campo vigenteHasta es opcional y nos dice hasta qué día podemos usarla (incluyendo ese último día).

Si abrimos un libro anterior que no tenga ese campo seguimos usando la tasa como antes, desde su fecha de registro civil en adelante.

No cambiamos los eventos anteriores ni volvemos a calcular las valoraciones que ya estaban guardadas y al exportar e importar dejamos los mismos identificadores, valores y fechas de las tasas.

Para intercambiar tasas con fecha final entre dispositivos ambos deben tener una versión que tome en cuenta este campo.

### 3.8. `TasaEliminada`
Anula una tasa previamente registrada.

```json
{
  "tasa_id": "uuid-tasa"
}
```

### 3.9. `MonedaBaseCambiada`
Cambia la moneda base usada para consolidar el patrimonio.

```json
{
  "codigo": "EUR"
}
```

### 3.10. `GastoDeGrupoCuentaResuelta`

Registra la decisión del usuario sobre a qué cuenta se aplica un gasto de grupo. No modifica ni reemplaza el gasto original.

```json
{
  "evento_servidor_id": "uuid-evento-servidor",
  "cuenta_id": "uuid-cuenta"
}
```

- El `id` del evento es un UUID aleatorio, `dispositivo_origen` es el dispositivo que decide y `momento_registro` es posterior a todo lo que ese libro ya contenía.
- Efecto: Despues de recorrer los eventos, sumamos el monto del gasto a la cuenta donde estaba y se lo restamos a la cuenta indicada en `cuenta_id`. Si hay mas de una resolucion para el mismo gasto, nos quedamos con la última según el orden de los eventos.
- Si el gasto o la cuenta no existen o las monedas no cuadran, no aplicamos la decisión y el libro se conserva. Si el gasto ya está en la cuenta elegida, la decisión es válida y no hace falta moverlo.

### 3.11. `CategoriaJerarquicaCreada`

Este evento lo guardamos cuando creamos una categoría o una subcategoría.

```json
{
  "categoria_id": "uuid-mercado",
  "nombre": "Mercado",
  "tipo": "gasto",
  "padre_id": "uuid-alimentacion"
}
```

- `categoria_id`: id de la categoría que estamos creando.
- `nombre`: nombre que le damos a la categoría.
- `tipo`: puede ser `"gasto"` o `"ingreso"`.
- `padre_id`: id de la categoría a la que pertenece. Si estamos creando una categoría principal, guardamos `null`.

Solo tenemos 2 niveles de categorías y las subcategorías deben ser del mismo tipo que su padre.

Al crear una categoría revisamos que no tenga el mismo nombre que otra del mismo padre, sin tomar en cuenta los acentos ni las mayúsculas. Si esto llega a pasar al sincronizar 2 dispositivos, entonces conservamos ambas categorías y las marcamos como duplicadas.

### 3.12. `CategoriaRenombrada`

Lo guardamos cuando queremos cambiar el nombre de una categoría o subcategoría.

```json
{
  "categoria_id": "uuid-mercado",
  "nombre": "Mercado semanal"
}
```

- `categoria_id`: id de la categoría que queremos cambiar.
- `nombre`: nuevo nombre de la categoría.

Como el id sigue siendo el mismo, podemos mostrar el nuevo nombre en los movimientos anteriores sin tener que modificarlos.

### 3.13. `CategoriaArchivada`

Lo guardamos cuando queremos dejar de usar una categoría.

```json
{
  "categoria_id": "uuid-alimentacion"
}
```

El campo `categoria_id` nos dice cuál es la categoría que estamos archivando.

Si archivamos una categoría principal, también quedan archivadas sus subcategorías, incluso las que lleguen después de otro dispositivo.

La idea es que estas categorías no salgan al registrar movimientos nuevos, pero que aun podamos consultar los movimientos y presupuestos que ya tenían.

### `CategoriaDesarchivada`

Registra la reactivación de una categoría mediante el mismo payload `{"categoria_id":"uuid-categoria"}`. Conserva su identificador, sus movimientos y los eventos de archivo anteriores. Para reactivar una subcategoría, su padre debe estar activo. Archivar una categoría padre oculta sus hijas mientras el padre siga archivado. Al reactivar el padre, vuelven a aparecer las hijas que estaban activas. Las que se archivaron individualmente conservan su estado. El caso de uso comprueba el nombre de la categoría seleccionada frente a sus hermanas activas. Para intercambiar este evento, utiliza una versión del cliente que lo reconozca.

### 3.14. `CategoriaEliminada`

Este evento nos permite eliminar una categoría que nunca hemos usado.

```json
{
  "categoria_id": "uuid-categoria-sin-uso"
}
```

El campo `categoria_id` indica cuál es la categoría que queremos eliminar.

Antes de eliminarla revisamos que ni ella ni sus subcategorías tengan movimientos o presupuestos anteriores. Si los tienen, no dejamos eliminarla y se puede archivar en su lugar.

No borramos los eventos anteriores de la bd, sino que agregamos este evento para saber que la categoría fue eliminada.

### 3.15. `PresupuestoDefinido`

Lo guardamos cuando establecemos un límite de gasto para una categoría o subcategoría.

```json
{
  "categoria_id": "uuid-alimentacion",
  "monto": {
    "cantidad": "200.00",
    "moneda": "USD"
  },
  "umbral_aviso": 80,
  "mes_vigencia": "2026-11"
}
```

- `categoria_id`: id de la categoría de gasto a la que le ponemos el presupuesto.
- `monto.cantidad`: cantidad de dinero que ponemos de límite. Se guarda como una cadena decimal y debe ser mayor que 0.
- `monto.moneda`: moneda base del libro en el momento en que se registra el presupuesto.
- `umbral_aviso`: porcentaje a partir del cual queremos recibir un aviso. Debe estar entre 1 y 99 y su valor por defecto es 80.
- `mes_vigencia`: mes a partir del cual se aplica el límite, con formato `YYYY-MM`.

Guardamos el porcentaje aunque se use el valor por defecto. También revisamos que el monto tenga la cantidad de decimales permitida por la moneda.

No hace falta crear un evento cada mes, pues el mismo límite se sigue usando hasta que lo cambiemos o lo quitemos.

### 3.16. `PresupuestoCambiado`

Lo guardamos cuando queremos cambiar el monto del presupuesto o el porcentaje del aviso en si.

```json
{
  "categoria_id": "uuid-alimentacion",
  "monto": {
    "cantidad": "250.00",
    "moneda": "USD"
  },
  "umbral_aviso": 90,
  "mes_vigencia": "2026-12"
}
```

Guardamos los mismos campos que en `PresupuestoDefinido`, incluso si solo estamos cambiando uno de ellos.

El cambio se aplica desde el mes que indicamos y los meses anteriores se quedan con el límite que tenían.

Si hay varios cambios para un mismo mes, usamos el último según el orden de los eventos que ya explicamos en la sección 1.

### 3.17. `PresupuestoQuitado`

Lo guardamos cuando ya no queremos tener un límite de gasto para una categoría.

```json
{
  "categoria_id": "uuid-alimentacion",
  "mes_vigencia": "2027-01"
}
```

- `categoria_id`: id de la categoría cuyo presupuesto queremos quitar.
- `mes_vigencia`: mes desde el cual dejamos de tener ese presupuesto.

Aquí no guardamos un monto ni un porcentaje porque estamos quitando el límite.

Por ejemplo, con los eventos de presupuesto anteriores tendríamos esto:

| Mes | Límite | Umbral de aviso |
|---|---|---|
| Octubre de 2026 | Sin presupuesto | - |
| Noviembre de 2026 | 200.00 USD | 80% |
| Diciembre de 2026 | 250.00 USD | 90% |
| Enero de 2027 | Sin presupuesto | - |

Si después queremos volver a poner un presupuesto, podemos hacerlo sin perder el historial de los meses anteriores.

### 3.18. `ValoracionGastoFijada`

Este evento nos sirve para guardar cuál fue la tasa que usamos al valorar un gasto en otra moneda.

```json
{
  "movimiento_id": "uuid-pizza",
  "moneda_base": "VES",
  "tasa_id": "uuid-tasa-noviembre"
}
```

- `movimiento_id`: id del gasto original.
- `moneda_base`: moneda en la que estamos valorando el gasto.
- `tasa_id`: id de la tasa que usamos.

No hace falta guardar otra vez el valor, la fecha ni la fuente de la tasa, porque esos datos ya están en el evento `TasaRegistrada`.

La idea es que, si luego registramos otra tasa o eliminamos la que estábamos usando, podamos seguir valorando ese gasto con la tasa original.

Por ejemplo, si gastamos 30 USD en una pizza y usamos una tasa de 887 VES por dólar, el gasto se valoraria en unos 26610 VES y si luego registramos una tasa de 900 VES, su valoración seguiria siendo la misma.

Si el gasto está en la misma moneda en la que queremos valorarlo, no hace falta crear este evento. Si falta una tasa, no hacemos la conversión hasta tener una que podamos usar.

#### Id de la valoración

Para que no se creen varias valoraciones del mismo gasto en una misma moneda, generamos el id a partir de una clave que tiene este formato:

```text
<longitud en bytes del movimiento_id>:<movimiento_id>:<moneda_base>
```

Usamos esta clave junto con el prefijo `cuentas-claras:valoracion-gasto` para generar el UUID de la valoración, siguiendo el proceso que sale en la sección 3.19.

También tomamos el `momento_registro` y el `dispositivo_origen` del evento de la tasa usada. Asi, 2 dispositivos que usen la misma tasa para el mismo gasto y moneda pueden generar el mismo evento.

Al reconstruir el libro vemos que el gasto y la tasa existan, que las monedas coincidan en sentido directo o inverso y que la fecha del gasto esté dentro del período de vigencia de la tasa. Si la tasa no tiene fecha final entonces chequeamos que su fecha de inicio no sea posterior a la del gasto, como hacíamos antes.

Hacemos la revisión después de recorrer los eventos, porque la valoración puede tener una fecha de registro anterior a la del gasto.

#### ValoracionIngresoFijada (Entrega 10)

Usamos los mismos campos de `ValoracionGastoFijada`, pero `movimiento_id` debe ser el id de un ingreso original. El id del evento se genera con la misma clave y el prefijo `cuentas-claras:valoracion-ingreso` y se dejan el momento y dispositivo de la tasa usada.

Al abrir un libro anterior o registrar una tasa, completamos las valoraciones de ingresos que faltan, pero si no hay una tasa valida para la fecha del ingreso, no se crea el evento hasta tener una que sirva, aparte de eso, los eventos de gastos existentes conservan su id y contenido y las valoraciones no cambian los saldos de las cuentas.

#### TransferenciaRegistrada (Entrega 10)

Guardamos `cuenta_origen`, `cuenta_destino`, `monto_origen`, `monto_destino`, `fecha`, `nota` y `tasa`. Los montos tienen los mismos campos que el resto del libro. La tasa tiene `numerador` y `denominador` como decimales en texto, para asi guardar tambien las tasas que vienen de dividir los 2 montos sin redondearlas. Si hay una tasa directa la ponemos en el numerador y 1 en el denominador.

La idea es que el monto que sale multiplicado por el numerador sea igual al monto que entra multiplicado por el denominador. Si es la misma moneda los montos tienen que ser iguales y la tasa tiene que ser 1, ya al leer el evento restamos de una cuenta y sumamos en la otra, pero no contamos esto como ingreso ni gasto.

### 3.19. Compatibilidad con los libros anteriores

Seguimos usando la versión 1 del formato de exportación. Lo que cambia son los tipos de eventos que podemos guardar y leer.

#### Categorías anteriores

En las otras entregas teníamos categorías de fábrica, categorías personalizadas y movimientos que guardaban el nombre de la categoría en vez de su id.

Para poder seguir usando esos movimientos, generamos un id para cada categoría antigua al reconstruir el libro. Tomamos su nombre original, quitamos los espacios de los extremos y lo pasamos a minúsculas.

Dependiendo del tipo de categoría usamos uno de estos prefijos:

- `cuentas-claras:categoria-historica:gasto`
- `cuentas-claras:categoria-historica:ingreso`

Para generar el UUID hacemos esto:

1. Unimos el prefijo y el nombre anterior, separados por `:`.
2. Calculamos el SHA-256 de esa cadena en UTF-8.
3. Tomamos los primeros 16 bytes del resultado.
4. Ajustamos el byte 6 con `(byte & 0x0f) | 0x50` y el byte 8 con `(byte & 0x3f) | 0x80`, contando desde 0.
5. Convertimos esos bytes en un UUID.

Eso lo hacemos con la función `id_derivado_evento_servidor`, que está en `app/crates/dominio/src/eventos.rs`.

También usamos esa función para los ids de las valoraciones, pero con el prefijo y la clave de la sección 3.18.

Asi podemos obtener los mismos ids de las categorías antiguas en varios dispositivos sin tener que cambiar los eventos originales.

#### Movimientos anteriores

Aun podemos leer los movimientos que no tienen el campo `categoria_id`, los que usaban `tipo_movimiento` en vez de `tipo` y los que guardaban el monto como una cadena decimal.

Si un movimiento viejo no tiene su propia fecha usamos el dia UTC en el que se registro y asi podemos abrir el mismo libro en otros dispositivos sin que cambie la fecha del movimiento.

También podemos leer los ajustes antiguos que guardaban `monto_ajuste` en vez de `diferencia`.

No hace falta modificar estos eventos dentro de SQLite, pues los interpretamos al reconstruir el libro.

#### Valoraciones anteriores

Si abrimos un libro antiguo que tiene gastos y tasas pero no tiene eventos `ValoracionGastoFijada`, revisamos cuáles eran las tasas disponibles cuando se registró cada gasto.

Si no teniamos una tasa para ese gasto, buscamos la primera que se registro despues y que nos sirva para esa fecha.

Cuando hallamos una tasa válida podemos guardar la valoración que faltaba como un evento nuevo, sin tener que modificar el gasto ni la tasa original.

#### Versiones de la aplicación

Podemos importar los respaldos de las otras entregas si sus eventos y el formato son válidos.

Aunque el encabezado siga teniendo la versión 1, una versión mas vieja de la aplicación tal vez no reconozca los eventos nuevos de las Entregas 9 y 10.

### 3.11. `PresupuestoDefinido`
Define el límite mensual inicial de gasto para una categoría a partir de `mes_vigencia`.

```json
{
  "categoria_id": "uuid-categoria",
  "monto": { "cantidad": "250.00", "moneda": "USD" },
  "umbral_aviso": 80,
  "mes_vigencia": "2026-10"
}
```
- `categoria_id`: identificador de una categoría de gasto (o subcategoría cuyo padre sea de gasto).
- `monto`: objeto con `cantidad` (cadena decimal exacta `> 0` y decimales permitidos para la moneda) y `moneda` (código igual a la moneda base vigente en ese punto del libro).
- `umbral_aviso`: entero en el rango `1..=99` (valor por defecto: `80`).
- `mes_vigencia`: mes calendario en formato `"YYYY-MM"`.
- Proyección mensual: aplica desde `mes_vigencia` y se repite automáticamente en los meses posteriores mientras no exista un cambio o retiro posterior; si hay varios eventos para la misma categoría y mes, gana el último en orden determinista.
- Efecto sobre saldos: no modifica el saldo de ninguna cuenta.

### 3.12. `PresupuestoCambiado`
Actualiza el monto o el umbral de aviso de un presupuesto a partir de `mes_vigencia`, conservando intacto el límite de meses anteriores.

```json
{
  "categoria_id": "uuid-categoria",
  "monto": { "cantidad": "320.00", "moneda": "USD" },
  "umbral_aviso": 85,
  "mes_vigencia": "2026-11"
}
```
- Sus campos siguen las mismas reglas de validación que `PresupuestoDefinido`.
- Proyección mensual: conserva el presupuesto vigente en meses anteriores a `mes_vigencia` y aplica el nuevo monto y umbral desde `mes_vigencia` en adelante.
- Efecto sobre saldos: no modifica el saldo de ninguna cuenta.

### 3.13. `PresupuestoQuitado`
Retira la vigencia de un presupuesto a partir de `mes_vigencia` sin borrar su historial anterior.

```json
{
  "categoria_id": "uuid-categoria",
  "mes_vigencia": "2026-12"
}
```
- `categoria_id`: identificador de la categoría cuyo presupuesto se retira.
- `mes_vigencia`: mes calendario en formato `"YYYY-MM"` desde el cual deja de estar activo.
- Proyección mensual: en cualquier mes `M >= mes_vigencia` la categoría queda sin presupuesto vigente (salvo un evento posterior que vuelva a definirlo), mientras los meses anteriores a `mes_vigencia` conservan su historial.
- Efecto sobre saldos: no modifica el saldo de ninguna cuenta.

---

## 4. Formato Cifrado (`.ccbackup` y lotes `.ccsync`)

Cuando el archivo está cifrado, la aplicación **escribe hoy un formato binario**. Los archivos y lotes publicados por versiones anteriores usan un envoltorio JSON, que la aplicación **sigue leyendo** (sección 4.2). Referencia: `app/src-tauri/src/respaldo.rs` y ADR 014.

### 4.1. Formato binario actual (el que se escribe)

Un encabezado fijo de **77 bytes** en claro (enteros en big-endian), seguido de `texto_cifrado || etiqueta_gcm` (la etiqueta mide 16 bytes):

| Desplazamiento | Tamaño | Campo | Valor |
| --- | --- | --- | --- |
| `0..31` | 31 bytes | formato | ASCII `cuentas-claras-respaldo-cifrado` |
| `31..35` | 4 bytes | versión | `u32` = `1` |
| `35..36` | 1 byte | algoritmo KDF | `u8`: `1` = Argon2id; `2` = `ID_KDF_MEMORIA` (adaptador en memoria; ver ADR 014) |
| `36..37` | 1 byte | algoritmo de cifrado | `u8`: `1` = AES-256-GCM; `2` = `ID_CIFRADO_MEMORIA` (adaptador en memoria; ver ADR 014) |
| `37..41` | 4 bytes | memoria KDF (KiB) | `u32` (producción: `65536`) |
| `41..45` | 4 bytes | iteraciones KDF | `u32` (producción: `3`) |
| `45..49` | 4 bytes | paralelismo KDF | `u32` (producción: `1`) |
| `49..65` | 16 bytes | sal | aleatoria |
| `65..77` | 12 bytes | nonce | aleatorio |
| `77..` | variable | carga | `texto_cifrado \|\| etiqueta_gcm` |

- La parte en claro **no revela ningún dato del libro** (ni cantidad de eventos, nombres ni fechas).
- La clave de 32 bytes se deriva con **Argon2id v0x13** usando la sal y los parámetros del encabezado. La aplicación rechaza parámetros fuera de rango (memoria de 1 024 a 524 288 KiB, iteraciones de 1 a 20, paralelismo de 1 a 16) antes de derivar la clave.
- El cifrado es **AES-256-GCM** con el nonce del encabezado. El AAD son los **77 bytes crudos del encabezado**, de modo que alterar un solo bit del encabezado invalida la etiqueta.
- El texto plano autenticado es exactamente el NDJSON de la sección 2.

### 4.2. Envoltorio JSON anterior (solo lectura)

Los archivos creados antes del formato binario son un documento JSON. La aplicación lo reconoce al leerlo como JSON con el campo `formato` igual a `cuentas-claras-respaldo-cifrado`:

```json
{
  "formato": "cuentas-claras-respaldo-cifrado",
  "version": 1,
  "kdf": {
    "algoritmo": "argon2id",
    "memoria_kib": 65536,
    "iteraciones": 3,
    "paralelismo": 1
  },
  "cifrado": "aes-256-gcm",
  "sal": "<base64 de 16 bytes>",
  "nonce": "<base64 de 12 bytes>",
  "datos": "<base64 de texto_cifrado || tag_gcm_16_bytes>"
}
```

- Derivación y cifrado son los mismos que en 4.1; el AAD es la siguiente cadena UTF-8:

  ```text
  cuentas-claras-respaldo-cifrado|v1|argon2id|65536|3|1|aes-256-gcm|<sal_b64>|<nonce_b64>
  ```

- La aplicación verifica ese AAD, los algoritmos y los parámetros antes de aceptar los datos. **Ya no se escribe este formato.** Las versiones anteriores de la aplicación pueden no leer los archivos binarios nuevos.

---

## 5. Cómo Reconstruir Saldos sin la Aplicación

1. Si el archivo está cifrado, descífralo según la sección 4: formato binario (4.1) o envoltorio JSON anterior (4.2), usando Argon2id + AES-256-GCM y el AAD que corresponda.
2. Verifica la línea 1 (`formato == "cuentas-claras-libro"` y `version == 1`).
3. Lee las líneas 2..N+1, deduplica por `id` y ordena por `(momento_registro, dispositivo_origen, id)`.
4. Usa aritmética decimal exacta (p. ej. `BigInt` escalado a `10^8` o `Decimal` de Python) aplicando:
   - `CuentaCreada` → `saldo = saldo_inicial`
   - `MovimientoRegistrado` → `+monto` si ingreso, `-monto` si gasto
   - `MovimientoCorregido` → `+diferencia`
   - `TransferenciaRegistrada` → resta `monto_origen` de la cuenta origen y suma `monto_destino` a la cuenta destino.
   - `GastoDeGrupoAplicado` → `-monto`, pero **solo el primero** de cada `evento_servidor_id` en el orden anterior; los siguientes con el mismo `evento_servidor_id` y otra `cuenta_id` no restan
   - `GastoDeGrupoCuentaResuelta` → al acabar de recorrer todos los eventos, para cada `evento_servidor_id` toma la última resolución (en el orden anterior) y mueve ese gasto a su `cuenta_id` (suma el monto a la cuenta donde estaba y réstalo en la nueva); ignórala si el gasto o la cuenta no existen, si la moneda no coincide o si ya está en esa cuenta
   - `CategoriaJerarquicaCreada`, `CategoriaRenombrada`, `CategoriaArchivada`, `CategoriaDesarchivada` y `CategoriaEliminada` → cambian las categorías del libro, pero no los saldos de las cuentas.
   - `PresupuestoDefinido`, `PresupuestoCambiado` y `PresupuestoQuitado` → nos permiten saber qué límite de gasto teníamos en cada mes, pero tampoco afectan los saldos.
   - `ValoracionGastoFijada` y `ValoracionIngresoFijada` → guardan la referencia a la tasa que usamos para valorar un movimiento en otra moneda, pero sin cambiar su monto original.

Si cambiamos el nombre de una categoría o la archivamos, sus movimientos siguen contando para el saldo de la cuenta.

El repositorio incluye una herramienta de referencia independiente en `tools/reconstruir_saldos.mjs`:

```bash
node tools/reconstruir_saldos.mjs ruta/al/respaldo.ndjson
```
