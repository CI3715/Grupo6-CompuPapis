//! respaldo.rs: Adaptadores concretos de cifrado (Argon2id + AES-256-GCM),
//! disco atómico y wrappers con RelojSistema. Los contratos y casos de uso viven en cuentas_claras_aplicacion::respaldo.

pub use cuentas_claras_aplicacion::respaldo::*;

use crate::domain::{ErrorDominio, RepositorioEventos, ResultadoFusion};
use crate::sqlite_repo::RepositorioSqlite;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::Zeroizing;

const TAMANO_CLAVE: usize = 32;
const TAMANO_ETIQUETA_MEMORIA: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InfoKdf {
    algoritmo: String,
    memoria_kib: u32,
    iteraciones: u32,
    paralelismo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchivoCifrado {
    formato: String,
    version: u32,
    kdf: InfoKdf,
    cifrado: String,
    sal: String,
    nonce: String,
    datos: String,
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

/// Exporta eventos a bytes usando el puerto de cifrado y el reloj del sistema.
pub fn exportar_bytes_con_cifrador(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    cifrador: &dyn CifradorRespaldo,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    exportar_bytes_con_cifrador_y_reloj(
        repo,
        cifrado,
        frase,
        confirmacion,
        cifrador,
        &crate::RelojSistema,
    )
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

/// Exporta eventos a bytes y adjunta la advertencia del modo elegido.
pub fn exportar_bytes_con_advertencia(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    params_kdf: ParametrosKdf,
) -> Result<ExportacionBytes, ErrorDominio> {
    let (bytes, cantidad_eventos, fecha_exportacion) =
        exportar_bytes(repo, cifrado, frase, confirmacion, params_kdf)?;
    Ok(ExportacionBytes {
        bytes,
        cantidad_eventos,
        fecha_exportacion,
        advertencia: advertencia_exportacion(cifrado).to_string(),
    })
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

/// Exporta el libro completo a un archivo en disco devolviendo su advertencia.
pub fn exportar_a_archivo(
    repo: &impl RepositorioEventos,
    ruta: &Path,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
) -> Result<ResumenExportacion, ErrorDominio> {
    let resultado = exportar_bytes_con_advertencia(
        repo,
        cifrado,
        frase,
        confirmacion,
        ParametrosKdf::estandar(),
    )?;
    escribir_archivo_atomico(ruta, &resultado.bytes)?;
    Ok(ResumenExportacion {
        ruta: ruta.to_string_lossy().to_string(),
        cantidad_eventos: resultado.cantidad_eventos,
        cifrado,
        fecha_exportacion: resultado.fecha_exportacion,
        advertencia: resultado.advertencia,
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
mod compatibilidad_json_anterior {
    use super::*;

    #[test]
    fn descifra_respaldo_json_publicado_por_version_anterior() {
        let frase = "una frase de prueba segura";
        let params = ParametrosKdf::para_pruebas();
        let sal = [7u8; TAMANO_SAL];
        let nonce = [9u8; TAMANO_NONCE];
        let sal_b64 = B64.encode(sal);
        let nonce_b64 = B64.encode(nonce);
        let aad = format!(
            "{}|v{}|{}|{}|{}|{}|{}|{}|{}",
            FORMATO_CIFRADO,
            VERSION_FORMATO_ACTUAL,
            ALGORITMO_KDF,
            params.memoria_kib,
            params.iteraciones,
            params.paralelismo,
            ALGORITMO_CIFRADO,
            sal_b64,
            nonce_b64
        );
        let clave = derivar_clave_argon2(frase, &sal, params).unwrap();
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, clave.as_ref()).unwrap());
        let mut datos = b"libro anterior".to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad.as_bytes()),
            &mut datos,
        )
        .unwrap();
        let archivo = ArchivoCifrado {
            formato: FORMATO_CIFRADO.into(),
            version: VERSION_FORMATO_ACTUAL,
            kdf: InfoKdf {
                algoritmo: ALGORITMO_KDF.into(),
                memoria_kib: params.memoria_kib,
                iteraciones: params.iteraciones,
                paralelismo: params.paralelismo,
            },
            cifrado: ALGORITMO_CIFRADO.into(),
            sal: sal_b64,
            nonce: nonce_b64,
            datos: B64.encode(datos),
        };
        let bytes = serde_json::to_vec(&archivo).unwrap();
        assert!(es_archivo_cifrado(&bytes));
        assert_eq!(descifrar(&bytes, frase).unwrap(), b"libro anterior");
        assert!(descifrar(&bytes, "frase incorrecta").is_err());
    }
}
