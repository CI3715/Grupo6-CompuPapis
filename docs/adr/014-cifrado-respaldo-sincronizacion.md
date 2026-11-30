# ADR 014: Cifrado Autenticado para Respaldos y Sincronización Personal

- **Estado**: Aceptada
- **Fecha**: 2026-11-26
- **Requerimientos relacionados**: RF-INT-01 a RF-INT-07, RNF-01, RNF-04, RNF-05, RNF-10, RNF-14, RNF-15, RNF-18, RNF-21 (Especificación de Entrega 8, sección 2.3)

## Contexto

La Entrega 8 permite exportar copias de seguridad del libro de eventos local a un archivo controlado por el usuario y sincronizar el libro entre varios dispositivos propios mediante un repositorio Git o una carpeta compartida (Syncthing, Dropbox, Google Drive), sin que el servidor de Cuentas Claras participe ni reciba datos financieros.

Dado que los archivos de copia de seguridad y los lotes publicados en un repositorio Git o carpeta en la nube pueden almacenarse fuera del dispositivo, es necesario garantizar:
1. **Confidencialidad**: quien acceda al archivo o al repositorio no puede leer ningún dato del libro (ni siquiera cuántos eventos contiene).
2. **Integridad y autenticidad**: cualquier frase de paso incorrecta o alteración de un solo bit (en los datos cifrados o en el encabezado) debe detectarse de inmediato antes de modificar el libro local.
3. **Resistencia a fuerza bruta**: la derivación de clave a partir de una frase de paso elegida por el usuario (`LONGITUD_MINIMA_FRASE = 12` caracteres útiles) debe ser costosa en memoria y CPU.
4. **Cero secretos en texto plano**: ni la frase de paso ni las credenciales de Git deben guardarse en SQLite, en las exportaciones ni en el destino.

## Decisión

### 1. Derivación de clave: Argon2id (v0x13)
Se elige **Argon2id** (`argon2 = "0.5"`, `Algorithm::Argon2id`, `Version::V0x13`, identificado por `ALGORITMO_KDF = "argon2id"`) implementado en `derivar_clave_argon2` (`app/src-tauri/src/respaldo.rs`), con los parámetros estándar de producción definidos en `ParametrosKdf::estandar()`:
- **Memoria (`memoria_kib` / `m_cost`)**: `65_536` KiB (64 MiB)
- **Iteraciones (`iteraciones` / `t_cost`)**: `3`
- **Paralelismo (`paralelismo` / `p_cost`)**: `1`
- **Longitud de clave (`TAMANO_CLAVE`)**: `32` bytes (256 bits), devuelta en `zeroize::Zeroizing<[u8; TAMANO_CLAVE]>` para borrarla de memoria al salir de ámbito.
- **Sal aleatoria (`TAMANO_SAL`)**: `16` bytes generados con `ring::rand::SystemRandom`, nueva en cada exportación y en cada lote de sincronización.

Los parámetros de KDF se guardan en el encabezado en claro del envoltorio para garantizar compatibilidad futura si se endurecen en nuevas versiones. Al descifrar, `ParametrosKdf::validar_rango` exige que los valores del encabezado estén dentro de rangos seguros para evitar ataques de denegación de servicio (DoS) por agotamiento de memoria o CPU con archivos manipulados:
- **`memoria_kib`**: `1_024..=524_288` KiB (1 MiB a 512 MiB)
- **`iteraciones`**: `1..=20`
- **`paralelismo`**: `1..=16`

### 2. Cifrado autenticado: AES-256-GCM con AAD
Se elige **AES-256-GCM** (`ring::aead::AES_256_GCM`, identificado por `ALGORITMO_CIFRADO = "aes-256-gcm"`) con:
- **Nonce aleatorio (`TAMANO_NONCE`)**: `12` bytes (96 bits) generados con `ring::rand::SystemRandom`, único por cada archivo o lote (al derivar una clave distinta con cada sal aleatoria de 16 bytes, no existe riesgo de reutilización de par clave-nonce).
- **Datos Asociados Autenticados (AAD)**: se autentican exactamente los **77 bytes crudos** del encabezado binario (`EncabezadoCifrado::a_bytes()` al cifrar y `&contenido[..TAMANO_ENCABEZADO]` al descifrar). Así, cualquier modificación de un solo bit en el encabezado invalida la etiqueta GCM antes de aceptar el texto plano.
- **Limpieza en memoria**: las claves derivadas de 32 bytes se envuelven en `zeroize::Zeroizing` para borrarlas al salir de ámbito.

Los nuevos respaldos y lotes se escriben en formato binario. Para conservar los archivos y lotes ya publicados, el adaptador real también lee el envoltorio JSON anterior y verifica su AAD original, sus algoritmos y sus parámetros antes de aceptar los datos. Las versiones anteriores de la aplicación pueden no leer los nuevos lotes binarios: se deben actualizar todos los dispositivos antes de continuar la sincronización.

#### 2.1. Estructura del envoltorio binario (`EncabezadoCifrado`)
Cada archivo cifrado (`.ccbackup` y `.ccsync`) usa un formato binario directo en **orden big-endian** sin codificación textual intermedia. Consta de un encabezado fijo en claro de **`TAMANO_ENCABEZADO = 77` bytes** (`EncabezadoCifrado`) seguido inmediatamente por la carga cifrada y su etiqueta de autenticación GCM (`texto_cifrado || etiqueta_gcm` de 16 bytes):

| Desplazamiento | Tamaño | Campo / Constante en `respaldo.rs` | Tipo y valor exacto |
| --- | --- | --- | --- |
| `0..31` | 31 bytes | `FORMATO_CIFRADO` | Cadena ASCII fija `"cuentas-claras-respaldo-cifrado"` |
| `31..35` | 4 bytes | `version` (`VERSION_FORMATO_ACTUAL`) | `u32` big-endian (`1`) |
| `35..36` | 1 byte | `algoritmo_kdf` | `u8`: `ID_KDF_ARGON2ID = 1` (`"argon2id"`); `ID_KDF_MEMORIA = 2` (solo pruebas) |
| `36..37` | 1 byte | `algoritmo_cifrado` | `u8`: `ID_CIFRADO_AES_256_GCM = 1` (`"aes-256-gcm"`); `ID_CIFRADO_MEMORIA = 2` (solo pruebas) |
| `37..41` | 4 bytes | `parametros_kdf.memoria_kib` | `u32` big-endian (ej. `65536`) |
| `41..45` | 4 bytes | `parametros_kdf.iteraciones` | `u32` big-endian (ej. `3`) |
| `45..49` | 4 bytes | `parametros_kdf.paralelismo` | `u32` big-endian (ej. `1`) |
| `49..65` | 16 bytes | `sal` (`TAMANO_SAL`) | Bytes aleatorios crudos (16 bytes) |
| `65..77` | 12 bytes | `nonce` (`TAMANO_NONCE`) | Bytes aleatorios crudos (12 bytes) |
| `77..` | variable | Carga útil autenticada | `texto_cifrado` (NDJSON del libro) `\|\|` `etiqueta_gcm` (16 bytes) |

Distribución de visibilidad (sección 2.3 y `RF-INT-06`):

```text
+-----------------------------------------------------------------------+
| EN CLARO (77 bytes fijos = TAMANO_ENCABEZADO, también usado como AAD) |
|   FORMATO_CIFRADO (31 B) | version (4 B) | id_kdf (1 B) | id_cif (1 B)|
|   memoria_kib (4 B) | iteraciones (4 B) | paralelismo (4 B)           |
|   sal (16 B) | nonce (12 B)                                           |
+-----------------------------------------------------------------------+
| CIFRADO Y AUTENTICADO CON AES-256-GCM                                 |
|   NDJSON completo del libro de eventos || etiqueta_gcm (16 B)         |
+-----------------------------------------------------------------------+
```

Ningún dato del libro financiero (nombres de cuentas, saldos, notas, fechas ni cantidad de eventos) queda expuesto en los 77 bytes en claro. Además, este diseño permite validar formato y versión leyendo un prefijo de tamaño fijo antes de derivar claves y evita conversiones intermedias al calcular el AAD.

### 3. Almacén de secretos del sistema operativo
El manejo de credenciales sensibles se encapsula detrás del puerto hexagonal `AlmacenSecretos` (`trait`) en `app/src-tauri/src/sincronizacion_personal.rs`, cuyo contrato define tres operaciones:
- **`guardar(clave, valor)`**: almacena o sobrescribe el secreto asociado a la clave indicada.
- **`leer(clave)`**: devuelve `Ok(Some(valor))` si existe, u `Ok(None)` cuando la clave no está registrada.
- **`eliminar(clave)`**: borra el secreto de forma idempotente (si la clave está ausente, devuelve `Ok(())`).

Implementaciones del puerto:
- **`AlmacenSecretosSo`**: adaptador real respaldado por el crate `keyring` con un nombre de servicio aislado por instancia/dispositivo mediante SHA-256 (`cuentas-claras-sync-personal-<hash>`), usando el almacén nativo de cada plataforma:
  - **Linux**: Secret Service (D-Bus / GNOME Keyring / KWallet)
  - **macOS**: Keychain
  - **Windows**: Windows Credential Manager
- **`AlmacenSecretosMemoria`**: adaptador falso en memoria (`Arc<Mutex<HashMap<String, String>>>`) para pruebas unitarias y de integración sin depender del llavero del sistema operativo.

Claves almacenadas y garantías de seguridad (RF-INT-05, RNF-06, RNF-18):
- **Claves exclusivas**: únicamente se almacenan `frase_paso_sync` (frase de paso de cifrado) y `git_credencial_token` (token o contraseña de Git). Ninguno de estos valores se persiste en texto plano en SQLite, en archivos exportados ni en el destino o configuración de Git.
- **Ausencia y errores del llavero**: `AlmacenSecretosSo` traduce `keyring::Error::NoEntry` a `Ok(None)` en `leer` y a `Ok(())` en `eliminar`. Tanto `obtener_estado_config_sync` como `limpiar_configuracion_sync` propagan cualquier fallo real del almacén de secretos sin silenciarlo, devolviendo mensajes claros en español sin trazas técnicas de `keyring`/D-Bus ni valores secretos (RNF-18).
- **Transporte Git efímero**: las credenciales recuperadas se inyectan únicamente en memoria/entorno durante cada comando mediante un script temporal efímero `GIT_ASKPASS` (permisos `0700` en Unix) que se elimina inmediatamente al finalizar, evitando escribir secretos en `.git/config` o en la URL remota.
- **Pruebas de contrato compartidas**: en `app/src-tauri/src/pruebas/respaldo_y_sincronizacion/sincronizacion.rs`, la función reutilizable `ejecutar_contrato_almacen_secretos` verifica ausencia inicial, lectura/escritura, sobrescritura y borrado idempotente sobre `AlmacenSecretosMemoria` (activa por defecto) y sobre `AlmacenSecretosSo` (marcada con `#[ignore]` para ejecución local con llavero activo).

### 4. Encapsulación hexagonal (puerto y adaptadores)
El cifrado autenticado de respaldos y lotes se encapsula en `app/src-tauri/src/respaldo.rs` detrás del puerto `CifradorRespaldo` (`trait`):
- **`CifradorArgon2AesGcm`**: adaptador real de producción que implementa Argon2id + AES-256-GCM con sal de 16 bytes, nonce de 12 bytes y AAD del encabezado binario completo.
- **`CifradorMemoria`**: adaptador ligero en memoria utilizado en pruebas automatizadas sin el costo computacional de Argon2id.

Las funciones de respaldo `exportar_bytes_con_cifrador` e `importar_bytes_con_cifrador` reciben `&dyn CifradorRespaldo`, mientras `exportar_bytes`, `importar_bytes`, `cifrar`, `descifrar` y `cifrar_con_parametros` delegan en `CifradorArgon2AesGcm`.

### 5. Advertencias de exportación devueltas por el backend
El módulo `app/src-tauri/src/respaldo.rs` define explícitamente las advertencias de seguridad mediante `ADVERTENCIA_EXPORTACION_CIFRADA`, `ADVERTENCIA_EXPORTACION_SIN_CIFRAR` y la función `advertencia_exportacion(cifrado)`. Tanto `ResumenExportacion` (devuelto por `exportar_a_archivo` y por el comando Tauri `exportar_copia_seguridad` en `app/src-tauri/src/lib.rs`) como `ExportacionBytes` (devuelto por `exportar_bytes_con_advertencia`) incluyen el campo `advertencia`:
- **Modo cifrado**: advierte explícitamente que, si se olvida la frase de paso, el respaldo cifrado no se puede recuperar.
- **Modo sin cifrar**: advierte explícitamente que el archivo queda sin cifrar y sin protección.

### 6. Validación previa y mensajes sin trazas técnicas (RNF-18)
Antes de invocar `repo.fusionar_eventos`, `importar_bytes_con_cifrador` ejecuta en memoria toda la cadena de validación:
- **Detección e identificador de formato**: reconoce respaldos cifrados completos, truncados o con prefijo parcial (`FORMATO_CIFRADO`) y valida `FORMATO_LIBRO` en texto plano.
- **Versión de formato**: exige `VERSION_FORMATO_ACTUAL` (`1`) tanto en `EncabezadoCifrado::desde_bytes` como en `parsear_eventos_ndjson`, informando explícitamente la versión encontrada y la soportada cuando difieren.
- **Autenticación y estructura**: verifica el encabezado binario como AAD, la etiqueta de autenticación AES-256-GCM y cada línea NDJSON antes de abrir la transacción en SQLite, de modo que cualquier fallo deja intacto el libro local.
- **Mensajes seguros (RNF-18)**: todos los errores se devuelven en español claro (`MENSAJE_FRASE_O_DANADO` ante frase incorrecta, truncamiento o alteración criptográfica/estructural; mensaje genérico ante fallos de persistencia) sin exponer trazas ni detalles internos de `serde_json`, `argon2`, `ring` o `rusqlite`.

## Alternativas Consideradas

- **Envoltorio JSON con Base64**: se evaluó serializar el encabezado en claro y los datos cifrados como un objeto JSON codificando `sal`, `nonce` y `datos` en Base64 estándar. Se descartó frente al encabezado binario fijo (`EncabezadoCifrado` de 77 bytes en big-endian) porque Base64 aumenta ~33 % el tamaño del archivo cifrado, un formato textual exige definir una serialización canónica separada para el AAD (evitando ambigüedades de espacios o orden de campos) y el prefijo binario fijo permite validar formato y versión de forma directa antes de derivar la clave.
- **PBKDF2-HMAC-SHA256 / scrypt**: PBKDF2 carece de dureza frente a memoria (vulnerable a GPU/ASIC); Argon2id es el ganador de PHC y la recomendación actual de OWASP (combina resistencia contra ataques de canal lateral de Argon2i y resistencia GPU de Argon2d).
- **XChaCha20-Poly1305**: excelente alternativa, igualmente segura. Se eligió **AES-256-GCM** mediante `ring` porque `ring` ya forma parte de las dependencias verificadas del binario Tauri (`rustls-tls`), minimiza la superficie de dependencias criptográficas, cuenta con aceleración AES-NI en hardware moderno y no presenta problemas de nonce corto porque cada exportación/lote deriva una clave nueva con una sal fresca de 16 bytes.
- **Guardar secretos cifrados en SQLite**: descartado por RF-INT-05; delegar al llavero del sistema operativo evita almacenar material sensible junto al libro.

## Consecuencias

- **Positivas**:
  - Confidencialidad e integridad fuertes con estándares auditados (Argon2id + AES-256-GCM + AAD).
  - La parte en claro del archivo cifrado no filtra metadatos del libro (RF-INT-06).
  - El mismo envoltorio sirve tanto para respaldos manuales (`.ccbackup`) como para lotes de sincronización (`.ccsync`), simplificando el mantenimiento.
- **Trade-offs**:
  - Cada exportación/lote tarda una fracción de segundo debido a Argon2id (64 MiB), por lo que las operaciones se ejecutan en hilos bloqueantes (`tokio::task::spawn_blocking`) para no congelar la interfaz.
  - Si el usuario olvida la frase de paso, el respaldo es irrecuperable por diseño. Las advertencias de ambos modos (irrecuperabilidad sin frase en modo cifrado y falta de protección en modo sin cifrar) son devueltas directamente por el backend en `ResumenExportacion` y `ExportacionBytes`, sin delegarlas únicamente a la interfaz; además, la exportación cifrada exige confirmar la frase dos veces.
