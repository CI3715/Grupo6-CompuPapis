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

Al final mostramos cuántos eventos agregamos, cuántos ya teníamos y cuáles rechazamos junto con el motivo. Si el rechazado es un gasto de grupo para el que ya existe una resolución del usuario, el informe lo marca como resuelto: sigue apareciendo como rechazado porque no reemplazamos eventos.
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
  "nota": "Almuerzo"
}
```
- Efecto sobre la cuenta `cuenta_id`:
  - Si `tipo == "ingreso"`: `saldo += monto.cantidad`.
  - Si `tipo == "gasto"`: `saldo -= monto.cantidad`.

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
  "fuente": "BCV"
}
```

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
- Efecto: después de recorrer todos los eventos, el gasto con ese `evento_servidor_id` se mueve a `cuenta_id` (se resta de la cuenta donde estaba y se suma en la nueva). Si hay varias resoluciones del mismo gasto, vale la última en el orden determinista.
- Se ignora, sin invalidar el libro, si el gasto no existe, si la cuenta no existe, si la moneda de la cuenta es distinta o si el gasto ya está en esa cuenta.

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
   - `GastoDeGrupoAplicado` → `-monto`, pero **solo el primero** de cada `evento_servidor_id` en el orden anterior; los siguientes con el mismo `evento_servidor_id` y otra `cuenta_id` no restan
   - `GastoDeGrupoCuentaResuelta` → al terminar de recorrer todos los eventos, para cada `evento_servidor_id` toma la **última** resolución (en el orden anterior) y mueve ese gasto a su `cuenta_id` (suma el monto a la cuenta donde estaba y réstalo en la nueva); ignórala si el gasto o la cuenta no existen, si la moneda no coincide o si ya está en esa cuenta
   - `PresupuestoDefinido`, `PresupuestoCambiado` y `PresupuestoQuitado` → definen, actualizan o retiran límites mensuales de gasto; **no alteran los saldos de las cuentas** al reconstruirlos con `tools/reconstruir_saldos.mjs`

El repositorio incluye una herramienta de referencia independiente en `tools/reconstruir_saldos.mjs`:

```bash
node tools/reconstruir_saldos.mjs ruta/al/respaldo.ndjson
```
