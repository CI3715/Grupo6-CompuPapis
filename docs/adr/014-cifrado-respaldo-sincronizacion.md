# ADR 014: Cifrado Autenticado para Respaldos y Sincronización Personal

- **Estado**: Aceptada
- **Fecha**: 2026-11-26
- **Requerimientos relacionados**: RF-INT-01 a RF-INT-07, RNF-01, RNF-04, RNF-05, RNF-10, RNF-14, RNF-15, RNF-18

## Contexto

La Entrega 8 permite exportar copias de seguridad del libro de eventos local a un archivo controlado por el usuario y sincronizar el libro entre varios dispositivos propios mediante un repositorio Git o una carpeta compartida (Syncthing, Dropbox, Google Drive), sin que el servidor de Cuentas Claras participe ni reciba datos financieros.

Dado que los archivos de copia de seguridad y los lotes publicados en un repositorio Git o carpeta en la nube pueden almacenarse fuera del dispositivo, es necesario garantizar:
1. **Confidencialidad**: quien acceda al archivo o al repositorio no puede leer ningún dato del libro (ni siquiera cuántos eventos contiene).
2. **Integridad y autenticidad**: cualquier frase de paso incorrecta o alteración de un solo bit (en los datos cifrados o en el encabezado) debe detectarse de inmediato antes de modificar el libro local.
3. **Resistencia a fuerza bruta**: la derivación de clave a partir de una frase de paso elegida por el usuario (mínimo 12 caracteres) debe ser costosa en memoria y CPU.
4. **Cero secretos en texto plano**: ni la frase de paso ni las credenciales de Git deben guardarse en SQLite, en las exportaciones ni en el destino.

## Decisión

### 1. Derivación de clave: Argon2id (v0x13)
Se elige **Argon2id** (`argon2 = "0.5"`) con los siguientes parámetros por defecto en producción:
- **Memoria (`m_cost`)**: `65536` KiB (64 MiB)
- **Iteraciones (`t_cost`)**: `3`
- **Paralelismo (`p_cost`)**: `1`
- **Longitud de clave**: `32` bytes (256 bits)
- **Sal aleatoria**: `16` bytes generados con `ring::rand::SystemRandom`, nueva en cada exportación y en cada lote de sincronización.

Los parámetros de KDF se guardan en el encabezado en claro del envoltorio para garantizar compatibilidad futura si se endurecen en nuevas versiones, y al descifrar se acotan dentro de rangos seguros (`1 MiB..512 MiB`, `1..20` iteraciones) para evitar agotamiento de memoria ante archivos manipulados.

### 2. Cifrado autenticado: AES-256-GCM con AAD
Se elige **AES-256-GCM** (`ring::aead::AES_256_GCM`) con:
- **Nonce aleatorio**: `12` bytes (96 bits) generados con `ring::rand::SystemRandom`, único por cada archivo/lote (al derivar una clave distinta por cada sal aleatoria, no existe riesgo de reutilización de par clave-nonce).
- **Datos Asociados Autenticados (AAD)**: se autentica la representación canónica de todos los campos en claro del envoltorio (`formato`, `version`, algoritmo y parámetros KDF, algoritmo de cifrado, `sal` y `nonce`). Así, cualquier modificación del encabezado invalida la etiqueta GCM.
- **Limpieza en memoria**: las claves derivadas de 32 bytes se envuelven en `zeroize::Zeroizing` para borrarlas al salir de ámbito.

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
- **Pruebas de contrato compartidas**: en `app/src-tauri/src/pruebas_entrega8/sincronizacion.rs`, la función reutilizable `ejecutar_contrato_almacen_secretos` verifica ausencia inicial, lectura/escritura, sobrescritura y borrado idempotente sobre `AlmacenSecretosMemoria` (activa por defecto) y sobre `AlmacenSecretosSo` (marcada con `#[ignore]` para ejecución local con llavero activo).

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
