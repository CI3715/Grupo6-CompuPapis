//! respaldo.rs: Módulo de exportación, cifrado autenticado (Argon2id + AES-256-GCM)
//! e importación idempotente del libro de eventos (RF-INT-01, RF-INT-02, RF-INT-05, RF-INT-06).

use crate::domain::{
    ErrorDominio, EventoLibro, RepositorioEventos, ResultadoFusion, ordenar_eventos_determinista,
};
use crate::sqlite_repo::RepositorioSqlite;
use argon2::{Algorithm, Argon2, Params, Version};
use chrono::{DateTime, Utc};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
use thiserror::Error;
use zeroize::Zeroizing;

pub const FORMATO_LIBRO: &str = "cuentas-claras-libro";
pub const FORMATO_CIFRADO: &str = "cuentas-claras-respaldo-cifrado";
pub const VERSION_FORMATO_ACTUAL: u32 = 1;
pub const LONGITUD_MINIMA_FRASE: usize = 12;
pub const ALGORITMO_KDF: &str = "argon2id";
pub const ALGORITMO_CIFRADO: &str = "aes-256-gcm";
pub const ID_KDF_ARGON2ID: u8 = 1;
pub const ID_KDF_MEMORIA: u8 = 2;
pub const ID_CIFRADO_AES_256_GCM: u8 = 1;
pub const ID_CIFRADO_MEMORIA: u8 = 2;

pub const MENSAJE_FRASE_O_DANADO: &str = "Frase de paso incorrecta o archivo dañado.";

pub const TAMANO_SAL: usize = 16;
pub const TAMANO_NONCE: usize = 12;
pub const TAMANO_ENCABEZADO: usize =
    FORMATO_CIFRADO.len() + 4 + 1 + 1 + 4 + 4 + 4 + TAMANO_SAL + TAMANO_NONCE;
const TAMANO_CLAVE: usize = 32;
const TAMANO_ETIQUETA_MEMORIA: usize = 32;

/// Errores tipados del módulo de cifrado y descifrado de respaldos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCifrado {
    #[error("La frase de paso debe tener al menos 12 caracteres.")]
    FraseCorta,

    #[error("El archivo cifrado tiene un formato inválido o está incompleto.")]
    FormatoInvalido,

    #[error(
        "Versión de formato no soportada: el archivo tiene la versión {encontrada} y esta aplicación soporta la versión {soportada}."
    )]
    VersionNoSoportada { encontrada: u32, soportada: u32 },

    #[error("Frase de paso incorrecta o archivo dañado.")]
    AutenticacionFallida,

    #[error("No se pudo completar la operación interna de cifrado.")]
    ErrorInterno,
}

impl From<ErrorCifrado> for ErrorDominio {
    /// Convierte un error tipado de cifrado en un error de dominio con campo específico.
    fn from(error: ErrorCifrado) -> Self {
        let campo = match error {
            ErrorCifrado::FraseCorta | ErrorCifrado::AutenticacionFallida => "frase",
            ErrorCifrado::FormatoInvalido => "archivo",
            ErrorCifrado::VersionNoSoportada { .. } => "version",
            ErrorCifrado::ErrorInterno => "cifrado",
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Parámetros de costo para derivación de clave con Argon2id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParametrosKdf {
    pub memoria_kib: u32,
    pub iteraciones: u32,
    pub paralelismo: u32,
}

impl ParametrosKdf {
    /// Devuelve los parámetros estándar de producción para Argon2id según ADR 014.
    pub const fn estandar() -> Self {
        Self {
            memoria_kib: 65_536,
            iteraciones: 3,
            paralelismo: 1,
        }
    }

    /// Devuelve parámetros ligeros de Argon2id para pruebas unitarias repetitivas.
    #[cfg(test)]
    pub const fn para_pruebas() -> Self {
        Self {
            memoria_kib: 4_096,
            iteraciones: 1,
            paralelismo: 1,
        }
    }

    /// Verifica que los parámetros KDF estén dentro de los límites seguros permitidos.
    fn validar_rango(&self) -> bool {
        (1_024..=524_288).contains(&self.memoria_kib)
            && (1..=20).contains(&self.iteraciones)
            && (1..=16).contains(&self.paralelismo)
    }
}

/// Metadatos iniciales de una exportación NDJSON en texto claro del libro.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncabezadoLibro {
    pub formato: String,
    pub version: u32,
    pub fecha_exportacion: String,
    pub cantidad_eventos: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EventoSerializado {
    id: String,
    tipo: String,
    momento_registro: String,
    dispositivo_origen: String,
    datos: Value,
}

/// Encabezado binario en claro sin metadatos del libro financiero (RF-INT-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncabezadoCifrado {
    pub version: u32,
    pub algoritmo_kdf: u8,
    pub algoritmo_cifrado: u8,
    pub parametros_kdf: ParametrosKdf,
    pub sal: [u8; TAMANO_SAL],
    pub nonce: [u8; TAMANO_NONCE],
}

impl EncabezadoCifrado {
    /// Serializa el encabezado binario de 77 bytes en orden big-endian.
    pub fn a_bytes(&self) -> Vec<u8> {
        let mut salida = Vec::with_capacity(TAMANO_ENCABEZADO);
        salida.extend_from_slice(FORMATO_CIFRADO.as_bytes());
        salida.extend_from_slice(&self.version.to_be_bytes());
        salida.push(self.algoritmo_kdf);
        salida.push(self.algoritmo_cifrado);
        salida.extend_from_slice(&self.parametros_kdf.memoria_kib.to_be_bytes());
        salida.extend_from_slice(&self.parametros_kdf.iteraciones.to_be_bytes());
        salida.extend_from_slice(&self.parametros_kdf.paralelismo.to_be_bytes());
        salida.extend_from_slice(&self.sal);
        salida.extend_from_slice(&self.nonce);
        salida
    }

    /// Lee y valida el encabezado binario desde el inicio del archivo cifrado.
    pub fn desde_bytes(datos: &[u8]) -> Result<(Self, &[u8]), ErrorCifrado> {
        let inicio_version = FORMATO_CIFRADO.len();
        if datos.len() < inicio_version + 4 || !datos.starts_with(FORMATO_CIFRADO.as_bytes()) {
            return Err(ErrorCifrado::FormatoInvalido);
        }

        let version = leer_u32_be(datos, inicio_version)?;
        if version != VERSION_FORMATO_ACTUAL {
            return Err(ErrorCifrado::VersionNoSoportada {
                encontrada: version,
                soportada: VERSION_FORMATO_ACTUAL,
            });
        }

        if datos.len() <= TAMANO_ENCABEZADO {
            return Err(ErrorCifrado::FormatoInvalido);
        }

        let mut pos = inicio_version + 4;
        let algoritmo_kdf = datos[pos];
        pos += 1;
        let algoritmo_cifrado = datos[pos];
        pos += 1;
        let memoria_kib = leer_u32_be(datos, pos)?;
        pos += 4;
        let iteraciones = leer_u32_be(datos, pos)?;
        pos += 4;
        let paralelismo = leer_u32_be(datos, pos)?;
        pos += 4;

        let mut sal = [0u8; TAMANO_SAL];
        sal.copy_from_slice(&datos[pos..pos + TAMANO_SAL]);
        pos += TAMANO_SAL;

        let mut nonce = [0u8; TAMANO_NONCE];
        nonce.copy_from_slice(&datos[pos..pos + TAMANO_NONCE]);

        let encabezado = Self {
            version,
            algoritmo_kdf,
            algoritmo_cifrado,
            parametros_kdf: ParametrosKdf {
                memoria_kib,
                iteraciones,
                paralelismo,
            },
            sal,
            nonce,
        };
        Ok((encabezado, &datos[TAMANO_ENCABEZADO..]))
    }
}

/// Lee cuatro bytes en big-endian desde un desplazamiento específico del slice.
fn leer_u32_be(datos: &[u8], inicio: usize) -> Result<u32, ErrorCifrado> {
    let fin = inicio + 4;
    let bytes: [u8; 4] = datos
        .get(inicio..fin)
        .and_then(|s| s.try_into().ok())
        .ok_or(ErrorCifrado::FormatoInvalido)?;
    Ok(u32::from_be_bytes(bytes))
}

/// Resumen del resultado devuelto tras exportar el libro a un archivo en disco.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenExportacion {
    pub ruta: String,
    pub cantidad_eventos: usize,
    pub cifrado: bool,
    pub fecha_exportacion: String,
}

/// Valida que la frase tenga al menos 12 caracteres útiles y coincida exactamente con su
/// confirmación, devolviendo un error de dominio sobre el campo correspondiente si falla.
pub fn validar_frase_doble(frase: &str, confirmacion: &str) -> Result<(), ErrorDominio> {
    validar_frase_minima(frase)?;
    // Compara sin recortar espacios para respetar la frase exacta elegida por el usuario.
    if frase != confirmacion {
        return Err(ErrorDominio::nuevo(
            "confirmacion",
            "Las frases de paso no coinciden.",
        ));
    }
    Ok(())
}

/// Valida que la frase de paso contenga al menos 12 caracteres útiles tras descartar espacios
/// en los extremos y devuelve un error de dominio sobre el campo `"frase"` si no cumple.
pub fn validar_frase_minima(frase: &str) -> Result<(), ErrorDominio> {
    let frase_util = frase.trim();
    if frase_util.is_empty() || frase_util.chars().count() < LONGITUD_MINIMA_FRASE {
        return Err(ErrorDominio::nuevo(
            "frase",
            "La frase de paso debe tener al menos 12 caracteres útiles.",
        ));
    }
    Ok(())
}

/// Serializa un conjunto de eventos en formato NDJSON legible por una persona (Sección 2.2, RNF-04).
/// No modifica el libro ni incluye credenciales, tokens ni la frase de paso (RF-INT-01, RF-INT-05).
pub fn serializar_eventos_ndjson(
    eventos: &[EventoLibro],
    fecha_exportacion: DateTime<Utc>,
) -> Result<String, ErrorDominio> {
    let ordenados = ordenar_eventos_determinista(eventos);
    let encabezado = EncabezadoLibro {
        formato: FORMATO_LIBRO.to_string(),
        version: VERSION_FORMATO_ACTUAL,
        fecha_exportacion: fecha_exportacion.to_rfc3339(),
        cantidad_eventos: ordenados.len(),
    };

    let mut salida = serde_json::to_string(&encabezado)
        .map_err(|_| ErrorDominio::nuevo("exportacion", "No se pudo serializar el encabezado."))?;
    salida.push('\n');

    for ev in ordenados {
        let datos: Value = serde_json::from_str(&ev.datos_json).map_err(|_| {
            ErrorDominio::nuevo(
                "exportacion",
                "El libro contiene un evento con datos JSON inválidos.",
            )
        })?;
        let linea_ev = EventoSerializado {
            id: ev.id.clone(),
            tipo: ev.tipo.clone(),
            momento_registro: ev.momento_registro.to_rfc3339(),
            dispositivo_origen: ev.dispositivo_origen.clone(),
            datos,
        };
        let texto_linea = serde_json::to_string(&linea_ev)
            .map_err(|_| ErrorDominio::nuevo("exportacion", "No se pudo serializar un evento."))?;
        salida.push_str(&texto_linea);
        salida.push('\n');
    }

    Ok(salida)
}

/// Parsea y valida por completo un archivo NDJSON en claro antes de aplicar nada (Sección 2.4).
pub fn parsear_eventos_ndjson(
    contenido: &str,
) -> Result<(EncabezadoLibro, Vec<EventoLibro>), ErrorDominio> {
    let mut lineas = contenido.lines().map(str::trim).filter(|l| !l.is_empty());

    let primera = lineas.next().ok_or_else(|| {
        ErrorDominio::nuevo(
            "archivo",
            "El archivo está vacío o no tiene el formato de copia de seguridad.",
        )
    })?;

    let encabezado: EncabezadoLibro = serde_json::from_str(primera).map_err(|_| {
        ErrorDominio::nuevo(
            "archivo",
            "El archivo no tiene un encabezado válido de copia de seguridad.",
        )
    })?;

    if encabezado.formato != FORMATO_LIBRO {
        return Err(ErrorDominio::nuevo(
            "archivo",
            "El archivo no corresponde a un respaldo de Cuentas Claras.",
        ));
    }

    if encabezado.version != VERSION_FORMATO_ACTUAL {
        return Err(ErrorDominio::nuevo(
            "version",
            &format!(
                "Versión de formato no soportada: el archivo tiene la versión {} y esta aplicación soporta la versión {}.",
                encabezado.version, VERSION_FORMATO_ACTUAL
            ),
        ));
    }

    if DateTime::parse_from_rfc3339(&encabezado.fecha_exportacion).is_err() {
        return Err(ErrorDominio::nuevo(
            "archivo",
            "La fecha de exportación del archivo no es válida.",
        ));
    }

    let mut eventos = Vec::new();
    for (idx, linea) in lineas.enumerate() {
        let num_linea = idx + 2;
        let ev: EventoSerializado = serde_json::from_str(linea).map_err(|_| {
            ErrorDominio::nuevo(
                "archivo",
                &format!("El evento en la línea {num_linea} está mal formado."),
            )
        })?;

        if ev.id.trim().is_empty()
            || ev.tipo.trim().is_empty()
            || ev.dispositivo_origen.trim().is_empty()
        {
            return Err(ErrorDominio::nuevo(
                "archivo",
                &format!("El evento en la línea {num_linea} tiene campos obligatorios vacíos."),
            ));
        }

        let momento_registro = DateTime::parse_from_rfc3339(&ev.momento_registro)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "archivo",
                    &format!(
                        "El evento en la línea {num_linea} tiene una fecha de registro inválida."
                    ),
                )
            })?;

        let datos_json = serde_json::to_string(&ev.datos).map_err(|_| {
            ErrorDominio::nuevo(
                "archivo",
                &format!("No se pudieron leer los datos del evento en la línea {num_linea}."),
            )
        })?;

        // Si los datos estan mal no importamos nada
        if !crate::domain::datos_evento_validos(&ev.tipo, &datos_json) {
            return Err(ErrorDominio::nuevo(
                "archivo",
                &format!(
                    "Los datos del evento en la linea {} no son validos.",
                    num_linea
                ),
            ));
        }

        eventos.push(EventoLibro {
            id: ev.id,
            tipo: ev.tipo,
            momento_registro,
            dispositivo_origen: ev.dispositivo_origen,
            datos_json,
        });
    }

    if eventos.len() != encabezado.cantidad_eventos {
        return Err(ErrorDominio::nuevo(
            "archivo",
            &format!(
                "El archivo indica {} eventos, pero contiene {}. El archivo podría estar incompleto.",
                encabezado.cantidad_eventos,
                eventos.len()
            ),
        ));
    }

    Ok((encabezado, eventos))
}

/// Puerto hexagonal para cifrar y descifrar copias de seguridad y lotes.
pub trait CifradorRespaldo {
    /// Cifra bytes con una frase de paso y devuelve el envoltorio binario.
    fn cifrar(&self, texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado>;

    /// Descifra y autentica un archivo binario usando la frase de paso.
    fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado>;
}

/// Adaptador real de cifrado usando Argon2id, AES-256-GCM y encabezado binario.
#[derive(Debug, Clone, Copy)]
pub struct CifradorArgon2AesGcm {
    parametros_kdf: ParametrosKdf,
}

impl CifradorArgon2AesGcm {
    /// Crea el adaptador real con los parámetros estándar de producción.
    pub fn estandar() -> Self {
        Self {
            parametros_kdf: ParametrosKdf::estandar(),
        }
    }

    /// Crea el adaptador real con parámetros KDF explícitos para pruebas.
    pub fn con_parametros(parametros_kdf: ParametrosKdf) -> Self {
        Self { parametros_kdf }
    }
}

impl CifradorRespaldo for CifradorArgon2AesGcm {
    /// Cifra el contenido con Argon2id, AES-256-GCM y encabezado binario autenticado.
    fn cifrar(&self, texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
        validar_longitud_frase(frase)?;
        if !self.parametros_kdf.validar_rango() {
            return Err(ErrorCifrado::ErrorInterno);
        }

        let (sal, nonce_bytes) = generar_sal_y_nonce()?;
        let clave = derivar_clave_argon2(frase, &sal, self.parametros_kdf)?;
        let encabezado = EncabezadoCifrado {
            version: VERSION_FORMATO_ACTUAL,
            algoritmo_kdf: ID_KDF_ARGON2ID,
            algoritmo_cifrado: ID_CIFRADO_AES_256_GCM,
            parametros_kdf: self.parametros_kdf,
            sal,
            nonce: nonce_bytes,
        };
        let mut salida = encabezado.a_bytes();
        let mut datos = texto_plano.to_vec();

        let unbound = UnboundKey::new(&AES_256_GCM, clave.as_ref())
            .map_err(|_| ErrorCifrado::ErrorInterno)?;
        let key = LessSafeKey::new(unbound);
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        key.seal_in_place_append_tag(nonce, Aad::from(&salida), &mut datos)
            .map_err(|_| ErrorCifrado::ErrorInterno)?;

        salida.extend_from_slice(&datos);
        Ok(salida)
    }

    /// Descifra y autentica el archivo verificando encabezado, AAD y frase.
    fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
        let (encabezado, carga_cifrada) = EncabezadoCifrado::desde_bytes(contenido)?;
        if encabezado.algoritmo_kdf != ID_KDF_ARGON2ID
            || encabezado.algoritmo_cifrado != ID_CIFRADO_AES_256_GCM
            || !encabezado.parametros_kdf.validar_rango()
        {
            return Err(ErrorCifrado::AutenticacionFallida);
        }

        let clave = derivar_clave_argon2(frase, &encabezado.sal, encabezado.parametros_kdf)
            .map_err(|_| ErrorCifrado::AutenticacionFallida)?;
        let unbound = UnboundKey::new(&AES_256_GCM, clave.as_ref())
            .map_err(|_| ErrorCifrado::AutenticacionFallida)?;
        let key = LessSafeKey::new(unbound);
        let nonce = Nonce::assume_unique_for_key(encabezado.nonce);

        let aad = &contenido[..TAMANO_ENCABEZADO];
        let mut buffer = carga_cifrada.to_vec();
        let plano = key
            .open_in_place(nonce, Aad::from(aad), &mut buffer)
            .map_err(|_| ErrorCifrado::AutenticacionFallida)?;
        Ok(plano.to_vec())
    }
}

/// Adaptador falso ligero en memoria para pruebas sin costo de Argon2id.
#[derive(Debug, Clone, Default)]
pub struct CifradorMemoria;

impl CifradorMemoria {
    /// Crea una instancia del adaptador de cifrado en memoria.
    pub fn nuevo() -> Self {
        Self
    }
}

impl CifradorRespaldo for CifradorMemoria {
    /// Cifra en memoria con flujo SHA-256, etiqueta y encabezado binario.
    fn cifrar(&self, texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
        validar_longitud_frase(frase)?;
        let (sal, nonce) = generar_sal_y_nonce()?;
        let encabezado = EncabezadoCifrado {
            version: VERSION_FORMATO_ACTUAL,
            algoritmo_kdf: ID_KDF_MEMORIA,
            algoritmo_cifrado: ID_CIFRADO_MEMORIA,
            parametros_kdf: ParametrosKdf {
                memoria_kib: 0,
                iteraciones: 1,
                paralelismo: 1,
            },
            sal,
            nonce,
        };
        let mut salida = encabezado.a_bytes();
        let clave = derivar_clave_memoria(frase, &sal);
        let cifrado = transformar_flujo_memoria(texto_plano, &clave, &nonce);
        let etiqueta = calcular_etiqueta_memoria(&clave, &salida, &cifrado);

        salida.extend_from_slice(&cifrado);
        salida.extend_from_slice(&etiqueta);
        Ok(salida)
    }

    /// Descifra en memoria validando la integridad del encabezado y etiqueta.
    fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
        let (encabezado, carga) = EncabezadoCifrado::desde_bytes(contenido)?;
        if encabezado.algoritmo_kdf != ID_KDF_MEMORIA
            || encabezado.algoritmo_cifrado != ID_CIFRADO_MEMORIA
            || carga.len() < TAMANO_ETIQUETA_MEMORIA
        {
            return Err(ErrorCifrado::AutenticacionFallida);
        }

        let punto_corte = carga.len() - TAMANO_ETIQUETA_MEMORIA;
        let cifrado = &carga[..punto_corte];
        let etiqueta = &carga[punto_corte..];

        let clave = derivar_clave_memoria(frase, &encabezado.sal);
        let esperada = calcular_etiqueta_memoria(&clave, &contenido[..TAMANO_ENCABEZADO], cifrado);
        if esperada.as_slice() != etiqueta {
            return Err(ErrorCifrado::AutenticacionFallida);
        }

        Ok(transformar_flujo_memoria(
            cifrado,
            &clave,
            &encabezado.nonce,
        ))
    }
}

/// Verifica que la frase cumpla la longitud mínima útil antes de cifrar y devuelve
/// `ErrorCifrado::FraseCorta` si no la alcanza.
fn validar_longitud_frase(frase: &str) -> Result<(), ErrorCifrado> {
    if validar_frase_minima(frase).is_err() {
        return Err(ErrorCifrado::FraseCorta);
    }
    Ok(())
}

/// Genera una sal de 16 bytes y un nonce de 12 bytes.
fn generar_sal_y_nonce() -> Result<([u8; TAMANO_SAL], [u8; TAMANO_NONCE]), ErrorCifrado> {
    let rng = SystemRandom::new();
    let mut sal = [0u8; TAMANO_SAL];
    let mut nonce = [0u8; TAMANO_NONCE];
    rng.fill(&mut sal).map_err(|_| ErrorCifrado::ErrorInterno)?;
    rng.fill(&mut nonce)
        .map_err(|_| ErrorCifrado::ErrorInterno)?;
    Ok((sal, nonce))
}

/// Deriva una clave de 32 bytes usando Argon2id v0x13.
fn derivar_clave_argon2(
    frase: &str,
    sal: &[u8],
    params: ParametrosKdf,
) -> Result<Zeroizing<[u8; TAMANO_CLAVE]>, ErrorCifrado> {
    let argon_params = Params::new(
        params.memoria_kib,
        params.iteraciones,
        params.paralelismo,
        Some(TAMANO_CLAVE),
    )
    .map_err(|_| ErrorCifrado::ErrorInterno)?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut clave = Zeroizing::new([0u8; TAMANO_CLAVE]);
    argon2
        .hash_password_into(frase.as_bytes(), sal, clave.as_mut())
        .map_err(|_| ErrorCifrado::ErrorInterno)?;
    Ok(clave)
}

/// Deriva una clave ligera en memoria con SHA-256 para pruebas rápidas.
fn derivar_clave_memoria(frase: &str, sal: &[u8; TAMANO_SAL]) -> Zeroizing<[u8; TAMANO_CLAVE]> {
    let mut hasher = Sha256::new();
    hasher.update(frase.as_bytes());
    hasher.update(sal);
    let mut clave = Zeroizing::new([0u8; TAMANO_CLAVE]);
    clave.copy_from_slice(&hasher.finalize());
    clave
}

/// Cifra o descifra bytes mediante XOR con bloques SHA-256 en contador.
fn transformar_flujo_memoria(
    datos: &[u8],
    clave: &[u8; TAMANO_CLAVE],
    nonce: &[u8; TAMANO_NONCE],
) -> Vec<u8> {
    let mut salida = Vec::with_capacity(datos.len());
    for (bloque_idx, trozo) in datos.chunks(TAMANO_CLAVE).enumerate() {
        let mut hasher = Sha256::new();
        hasher.update(clave);
        hasher.update(nonce);
        hasher.update((bloque_idx as u32).to_be_bytes());
        let mascara = hasher.finalize();
        for (i, byte) in trozo.iter().enumerate() {
            salida.push(byte ^ mascara[i]);
        }
    }
    salida
}

/// Calcula una etiqueta SHA-256 sobre clave, encabezado en claro y cifrado.
fn calcular_etiqueta_memoria(
    clave: &[u8; TAMANO_CLAVE],
    encabezado_bytes: &[u8],
    cifrado: &[u8],
) -> [u8; TAMANO_ETIQUETA_MEMORIA] {
    let mut hasher = Sha256::new();
    hasher.update(clave);
    hasher.update(encabezado_bytes);
    hasher.update(cifrado);
    let mut etiqueta = [0u8; TAMANO_ETIQUETA_MEMORIA];
    etiqueta.copy_from_slice(&hasher.finalize());
    etiqueta
}

/// Cifra bytes con parámetros KDF explícitos usando el adaptador real.
pub fn cifrar_con_parametros(
    texto_plano: &[u8],
    frase: &str,
    params: ParametrosKdf,
) -> Result<Vec<u8>, ErrorDominio> {
    Ok(CifradorArgon2AesGcm::con_parametros(params).cifrar(texto_plano, frase)?)
}

/// Cifra bytes con los parámetros estándar de producción del adaptador real.
pub fn cifrar(texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorDominio> {
    Ok(CifradorArgon2AesGcm::estandar().cifrar(texto_plano, frase)?)
}

/// Descifra y autentica bytes usando el adaptador real de producción.
pub fn descifrar(contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorDominio> {
    Ok(CifradorArgon2AesGcm::estandar().descifrar(contenido, frase)?)
}

/// Detecta si un respaldo comienza con el identificador binario cifrado.
pub fn es_archivo_cifrado(contenido: &[u8]) -> bool {
    contenido.starts_with(FORMATO_CIFRADO.as_bytes())
}

/// Exporta eventos a bytes usando el puerto de cifrado inyectado.
pub fn exportar_bytes_con_cifrador(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    cifrador: &dyn CifradorRespaldo,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo leer el libro local."))?;
    let ahora = Utc::now();
    let ndjson = serializar_eventos_ndjson(&eventos, ahora)?;
    let fecha_iso = ahora.to_rfc3339();

    if cifrado {
        let f = frase.unwrap_or("");
        let c = confirmacion.unwrap_or("");
        validar_frase_doble(f, c)?;
        let bytes = cifrador.cifrar(ndjson.as_bytes(), f)?;
        Ok((bytes, eventos.len(), fecha_iso))
    } else {
        Ok((ndjson.into_bytes(), eventos.len(), fecha_iso))
    }
}

/// Exporta eventos a bytes delegando el cifrado al adaptador real.
pub fn exportar_bytes(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    params_kdf: ParametrosKdf,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    let adaptador = CifradorArgon2AesGcm::con_parametros(params_kdf);
    exportar_bytes_con_cifrador(repo, cifrado, frase, confirmacion, &adaptador)
}

/// Valida, descifra e importa eventos usando el puerto de cifrado.
pub fn importar_bytes_con_cifrador(
    repo: &mut RepositorioSqlite,
    contenido: &[u8],
    frase: Option<&str>,
    cifrador: &dyn CifradorRespaldo,
) -> Result<ResultadoFusion, ErrorDominio> {
    let texto_claro = if es_archivo_cifrado(contenido) {
        let f = frase.unwrap_or("");
        if f.is_empty() {
            return Err(ErrorDominio::nuevo(
                "frase",
                "Este archivo está cifrado. Ingresa la frase de paso para descifrarlo.",
            ));
        }
        let descifrado = cifrador.descifrar(contenido, f)?;
        String::from_utf8(descifrado)
            .map_err(|_| ErrorDominio::nuevo("archivo", MENSAJE_FRASE_O_DANADO))?
    } else {
        String::from_utf8(contenido.to_vec()).map_err(|_| {
            ErrorDominio::nuevo(
                "archivo",
                "El archivo no es un texto válido ni un respaldo cifrado reconocido.",
            )
        })?
    };

    let (_encabezado, eventos) = parsear_eventos_ndjson(&texto_claro)?;
    repo.fusionar_eventos(&eventos)
        .map_err(|e| ErrorDominio::nuevo("importacion", &e))
}

/// Valida, descifra e importa eventos delegando al adaptador real.
pub fn importar_bytes(
    repo: &mut RepositorioSqlite,
    contenido: &[u8],
    frase: Option<&str>,
) -> Result<ResultadoFusion, ErrorDominio> {
    let adaptador = CifradorArgon2AesGcm::estandar();
    importar_bytes_con_cifrador(repo, contenido, frase, &adaptador)
}

/// Escribe un archivo de forma atómica (temporal + rename) para evitar archivos a medio escribir.
pub fn escribir_archivo_atomico(ruta: &Path, contenido: &[u8]) -> Result<(), ErrorDominio> {
    if let Some(padre) = ruta.parent()
        && !padre.as_os_str().is_empty()
    {
        std::fs::create_dir_all(padre).map_err(|_| {
            ErrorDominio::nuevo(
                "ruta",
                "No se pudo crear la carpeta de destino para el archivo.",
            )
        })?;
    }
    let nombre = ruta
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("respaldo");
    let temporal = ruta.with_file_name(format!(".{nombre}.tmp-{}", uuid::Uuid::new_v4()));
    if std::fs::write(&temporal, contenido).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(ErrorDominio::nuevo(
            "ruta",
            "No se pudo escribir el archivo en la ruta indicada.",
        ));
    }
    if std::fs::rename(&temporal, ruta).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(ErrorDominio::nuevo(
            "ruta",
            "No se pudo guardar el archivo en la ruta indicada.",
        ));
    }
    Ok(())
}

/// Exporta el libro completo a un archivo en disco (cifrado o sin cifrar).
pub fn exportar_a_archivo(
    repo: &impl RepositorioEventos,
    ruta: &Path,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
) -> Result<ResumenExportacion, ErrorDominio> {
    let (bytes, cantidad_eventos, fecha_exportacion) = exportar_bytes(
        repo,
        cifrado,
        frase,
        confirmacion,
        ParametrosKdf::estandar(),
    )?;
    escribir_archivo_atomico(ruta, &bytes)?;
    Ok(ResumenExportacion {
        ruta: ruta.to_string_lossy().to_string(),
        cantidad_eventos,
        cifrado,
        fecha_exportacion,
    })
}

/// Importa un respaldo desde un archivo en disco, aplicando todos los eventos válidos en una sola transacción.
pub fn importar_desde_archivo(
    repo: &mut RepositorioSqlite,
    ruta: &Path,
    frase: Option<&str>,
) -> Result<ResultadoFusion, ErrorDominio> {
    let bytes = std::fs::read(ruta).map_err(|_| {
        ErrorDominio::nuevo(
            "ruta",
            "No se pudo abrir el archivo de copia de seguridad indicado.",
        )
    })?;
    importar_bytes(repo, &bytes, frase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comprueba que el error de dominio señale el campo esperado con un mensaje claro y sin trazas técnicas.
    fn verificar_error_legible(error: &ErrorDominio, campo_esperado: &str) {
        assert_eq!(error.campo, campo_esperado);
        assert!(!error.mensaje.trim().is_empty());

        let mensaje_bajo = error.mensaje.to_lowercase();
        let marcas_tecnicas = [
            "panic",
            "backtrace",
            "stack",
            "unwrap",
            "::",
            "errorcifrado",
            "errordominio",
        ];
        for marca in marcas_tecnicas {
            assert!(
                !mensaje_bajo.contains(marca),
                "El mensaje no debe exponer detalles técnicos ({marca}): {}",
                error.mensaje
            );
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_vacia() {
        let error = validar_frase_minima("").unwrap_err();
        verificar_error_legible(&error, "frase");
    }

    #[test]
    fn validar_frase_minima_rechaza_solo_espacios_y_blancos() {
        let casos = ["            ", "                ", "\t\n   \r\n     "];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_relleno_con_espacios() {
        let casos = ["   abc123   ", "  12345678901  "];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_once_caracteres_ascii_y_unicode() {
        let frase_ascii = "12345678901";
        assert_eq!(frase_ascii.chars().count(), 11);
        let error_ascii = validar_frase_minima(frase_ascii).unwrap_err();
        verificar_error_legible(&error_ascii, "frase");

        let frase_unicode = "áéíóúñ😀😀😀😀😀";
        assert_eq!(frase_unicode.chars().count(), 11);
        assert!(frase_unicode.len() > LONGITUD_MINIMA_FRASE);
        let error_unicode = validar_frase_minima(frase_unicode).unwrap_err();
        verificar_error_legible(&error_unicode, "frase");
    }

    #[test]
    fn validar_frase_minima_acepta_doce_caracteres_ascii_y_unicode() {
        let frase_ascii = "abcdefghijkl";
        assert_eq!(frase_ascii.chars().count(), 12);
        assert!(validar_frase_minima(frase_ascii).is_ok());

        let frase_unicode = "áéíóúñ😀12345";
        assert_eq!(frase_unicode.chars().count(), 12);
        assert!(validar_frase_minima(frase_unicode).is_ok());
    }

    #[test]
    fn validar_frase_doble_rechaza_frase_invalida_y_confirmacion_distinta() {
        // Frases inválidas incluso cuando la confirmación es idéntica deben fallar en "frase".
        for frase_invalida in ["", "            ", "   abc123   "] {
            let error = validar_frase_doble(frase_invalida, frase_invalida).unwrap_err();
            verificar_error_legible(&error, "frase");
        }

        // Confirmación distinta falla en "confirmacion".
        let err_distinta = validar_frase_doble("mi-frase-123", "mi-frase-124").unwrap_err();
        verificar_error_legible(&err_distinta, "confirmacion");

        // Diferencia sutil de espacio extra al inicio o al final falla en "confirmacion".
        let err_espacio_final = validar_frase_doble("mi-frase-123", "mi-frase-123 ").unwrap_err();
        verificar_error_legible(&err_espacio_final, "confirmacion");

        let err_espacio_inicio = validar_frase_doble("mi-frase-123", " mi-frase-123").unwrap_err();
        verificar_error_legible(&err_espacio_inicio, "confirmacion");

        // La comparación exacta respeta los espacios externos si ambos campos son idénticos.
        assert!(validar_frase_doble("  abcdefghijkl  ", "  abcdefghijkl  ").is_ok());
        let err_sin_espacios = validar_frase_doble("  abcdefghijkl  ", "abcdefghijkl").unwrap_err();
        verificar_error_legible(&err_sin_espacios, "confirmacion");

        // Coincidencia exacta válida en ASCII y Unicode.
        assert!(validar_frase_doble("abcdefghijkl", "abcdefghijkl").is_ok());
        assert!(validar_frase_doble("áéíóúñ😀12345", "áéíóúñ😀12345").is_ok());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comprueba que el error de dominio señale el campo esperado con un mensaje claro y sin trazas técnicas.
    fn verificar_error_legible(error: &ErrorDominio, campo_esperado: &str) {
        assert_eq!(error.campo, campo_esperado);
        assert!(!error.mensaje.trim().is_empty());

        let mensaje_bajo = error.mensaje.to_lowercase();
        let marcas_tecnicas = [
            "panic",
            "backtrace",
            "stack",
            "unwrap",
            "::",
            "errorcifrado",
            "errordominio",
        ];
        for marca in marcas_tecnicas {
            assert!(
                !mensaje_bajo.contains(marca),
                "El mensaje no debe exponer detalles técnicos ({marca}): {}",
                error.mensaje
            );
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_vacia() {
        let error = validar_frase_minima("").unwrap_err();
        verificar_error_legible(&error, "frase");
    }

    #[test]
    fn validar_frase_minima_rechaza_solo_espacios_y_blancos() {
        let casos = [
            "            ",
            "                ",
            "\t\n   \r\n     ",
        ];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_relleno_con_espacios() {
        let casos = ["   abc123   ", "  12345678901  "];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_once_caracteres_ascii_y_unicode() {
        let frase_ascii = "12345678901";
        assert_eq!(frase_ascii.chars().count(), 11);
        let error_ascii = validar_frase_minima(frase_ascii).unwrap_err();
        verificar_error_legible(&error_ascii, "frase");

        let frase_unicode = "áéíóúñ😀😀😀😀😀";
        assert_eq!(frase_unicode.chars().count(), 11);
        assert!(frase_unicode.len() > LONGITUD_MINIMA_FRASE);
        let error_unicode = validar_frase_minima(frase_unicode).unwrap_err();
        verificar_error_legible(&error_unicode, "frase");
    }

    #[test]
    fn validar_frase_minima_acepta_doce_caracteres_ascii_y_unicode() {
        let frase_ascii = "abcdefghijkl";
        assert_eq!(frase_ascii.chars().count(), 12);
        assert!(validar_frase_minima(frase_ascii).is_ok());

        let frase_unicode = "áéíóúñ😀12345";
        assert_eq!(frase_unicode.chars().count(), 12);
        assert!(validar_frase_minima(frase_unicode).is_ok());
    }

    #[test]
    fn validar_frase_doble_rechaza_frase_invalida_y_confirmacion_distinta() {
        // Frases inválidas incluso cuando la confirmación es idéntica deben fallar en "frase".
        for frase_invalida in ["", "            ", "   abc123   "] {
            let error = validar_frase_doble(frase_invalida, frase_invalida).unwrap_err();
            verificar_error_legible(&error, "frase");
        }

        // Confirmación distinta falla en "confirmacion".
        let err_distinta = validar_frase_doble("mi-frase-123", "mi-frase-124").unwrap_err();
        verificar_error_legible(&err_distinta, "confirmacion");

        // Diferencia sutil de espacio extra al inicio o al final falla en "confirmacion".
        let err_espacio_final = validar_frase_doble("mi-frase-123", "mi-frase-123 ").unwrap_err();
        verificar_error_legible(&err_espacio_final, "confirmacion");

        let err_espacio_inicio = validar_frase_doble("mi-frase-123", " mi-frase-123").unwrap_err();
        verificar_error_legible(&err_espacio_inicio, "confirmacion");

        // La comparación exacta respeta los espacios externos si ambos campos son idénticos.
        assert!(validar_frase_doble("  abcdefghijkl  ", "  abcdefghijkl  ").is_ok());
        let err_sin_espacios =
            validar_frase_doble("  abcdefghijkl  ", "abcdefghijkl").unwrap_err();
        verificar_error_legible(&err_sin_espacios, "confirmacion");

        // Coincidencia exacta válida en ASCII y Unicode.
        assert!(validar_frase_doble("abcdefghijkl", "abcdefghijkl").is_ok());
        assert!(validar_frase_doble("áéíóúñ😀12345", "áéíóúñ😀12345").is_ok());
    }
}
