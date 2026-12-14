//! Adaptadores de cifrado de respaldos (Argon2id + AES-256-GCM y cifrador en memoria para pruebas).

use crate::domain::ErrorDominio;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use cuentas_claras_aplicacion::respaldo::*;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const TAMANO_CLAVE: usize = 32;
const TAMANO_ETIQUETA_MEMORIA: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct InfoKdf {
    pub(crate) algoritmo: String,
    pub(crate) memoria_kib: u32,
    pub(crate) iteraciones: u32,
    pub(crate) paralelismo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ArchivoCifrado {
    pub(crate) formato: String,
    pub(crate) version: u32,
    pub(crate) kdf: InfoKdf,
    pub(crate) cifrado: String,
    pub(crate) sal: String,
    pub(crate) nonce: String,
    pub(crate) datos: String,
}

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
        if es_json_cifrado(contenido) {
            return descifrar_json_anterior(contenido, frase);
        }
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
pub(crate) fn derivar_clave_argon2(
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

fn descifrar_json_anterior(contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
    let archivo: ArchivoCifrado =
        serde_json::from_slice(contenido).map_err(|_| ErrorCifrado::FormatoInvalido)?;
    if archivo.version != VERSION_FORMATO_ACTUAL {
        return Err(ErrorCifrado::VersionNoSoportada {
            encontrada: archivo.version,
            soportada: VERSION_FORMATO_ACTUAL,
        });
    }
    let fallo = || ErrorCifrado::AutenticacionFallida;
    if archivo.formato != FORMATO_CIFRADO
        || archivo.kdf.algoritmo != ALGORITMO_KDF
        || archivo.cifrado != ALGORITMO_CIFRADO
    {
        return Err(fallo());
    }
    let sal: [u8; TAMANO_SAL] = B64
        .decode(&archivo.sal)
        .map_err(|_| fallo())?
        .try_into()
        .map_err(|_| fallo())?;
    let nonce: [u8; TAMANO_NONCE] = B64
        .decode(&archivo.nonce)
        .map_err(|_| fallo())?
        .try_into()
        .map_err(|_| fallo())?;
    let mut datos = B64.decode(&archivo.datos).map_err(|_| fallo())?;
    let params = ParametrosKdf {
        memoria_kib: archivo.kdf.memoria_kib,
        iteraciones: archivo.kdf.iteraciones,
        paralelismo: archivo.kdf.paralelismo,
    };
    if !params.validar_rango() {
        return Err(fallo());
    }
    let clave = derivar_clave_argon2(frase, &sal, params).map_err(|_| fallo())?;
    let aad = format!(
        "{}|v{}|{}|{}|{}|{}|{}|{}|{}",
        archivo.formato,
        archivo.version,
        archivo.kdf.algoritmo,
        archivo.kdf.memoria_kib,
        archivo.kdf.iteraciones,
        archivo.kdf.paralelismo,
        archivo.cifrado,
        archivo.sal,
        archivo.nonce
    );
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, clave.as_ref()).map_err(|_| fallo())?);
    Ok(key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad.as_bytes()),
            &mut datos,
        )
        .map_err(|_| fallo())?
        .to_vec())
}
