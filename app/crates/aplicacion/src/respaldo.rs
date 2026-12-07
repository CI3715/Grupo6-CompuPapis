//! Contratos y casos de uso puros de exportación e importación de respaldos
//! (RF-INT-01, RF-INT-02, RF-INT-06), independientes de SQLite, disco y criptografía concreta.

use chrono::{DateTime, Utc};
use cuentas_claras_dominio::{
    ErrorDominio, EventoLibro, Reloj, RepositorioEventos, ResultadoFusion,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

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
/// Advertencia para respaldos cifrados sobre la pérdida irremediable de la frase de paso.
pub const ADVERTENCIA_EXPORTACION_CIFRADA: &str =
    "Si olvidas la frase de paso, este respaldo cifrado no se puede recuperar.";
/// Advertencia para respaldos sin cifrar sobre la ausencia de protección del archivo.
pub const ADVERTENCIA_EXPORTACION_SIN_CIFRAR: &str =
    "Este archivo queda sin cifrar y sin protección; cualquiera con acceso podrá leer tus datos.";

pub const TAMANO_SAL: usize = 16;
pub const TAMANO_NONCE: usize = 12;
pub const TAMANO_ENCABEZADO: usize =
    FORMATO_CIFRADO.len() + 4 + 1 + 1 + 4 + 4 + 4 + TAMANO_SAL + TAMANO_NONCE;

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
    pub const fn para_pruebas() -> Self {
        Self {
            memoria_kib: 4_096,
            iteraciones: 1,
            paralelismo: 1,
        }
    }

    /// Verifica que los parámetros KDF estén dentro de los límites seguros permitidos.
    pub fn validar_rango(&self) -> bool {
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

/// Resumen del resultado de exportar el libro a disco, incluyendo la advertencia del modo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenExportacion {
    pub ruta: String,
    pub cantidad_eventos: usize,
    pub cifrado: bool,
    pub fecha_exportacion: String,
    pub advertencia: String,
}

/// Resultado en memoria de una exportación, con los bytes generados y su advertencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportacionBytes {
    pub bytes: Vec<u8>,
    pub cantidad_eventos: usize,
    pub fecha_exportacion: String,
    pub advertencia: String,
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

pub fn serializar_eventos_ndjson(
    eventos: &[EventoLibro],
    fecha_exportacion: DateTime<Utc>,
) -> Result<String, ErrorDominio> {
    // Armamos el encabezado
    let encabezado = EncabezadoLibro {
        formato: FORMATO_LIBRO.to_string(),
        version: VERSION_FORMATO_ACTUAL,
        fecha_exportacion: fecha_exportacion.to_rfc3339(),
        cantidad_eventos: eventos.len(),
    };

    let mut texto = serde_json::to_string(&encabezado)
        .map_err(|_| ErrorDominio::nuevo("exportacion", "No se pudo crear el encabezado."))?;

    texto.push('\n');

    let ordenados = cuentas_claras_dominio::ordenar_eventos_determinista(eventos);

    // Guardamos los datos de cada evento
    for ev in ordenados {
        let datos: Value = serde_json::from_str(&ev.datos_json)
            .map_err(|_| ErrorDominio::nuevo("exportacion", "Datos del evento inválidos."))?;

        if !datos.is_object() {
            return Err(ErrorDominio::nuevo(
                "exportacion",
                "Datos del evento inválidos.",
            ));
        }

        let dato = serde_json::json!({
            "id": ev.id,
            "tipo": ev.tipo,
            "momento_registro": ev.momento_registro.to_rfc3339(),
            "dispositivo_origen": ev.dispositivo_origen,
            "datos": datos
        });

        texto.push_str(&dato.to_string());
        texto.push('\n');
    }

    Ok(texto)
}

pub fn parsear_eventos_ndjson(
    contenido: &str,
) -> Result<(EncabezadoLibro, Vec<EventoLibro>), ErrorDominio> {
    #[derive(Deserialize)]
    struct EventoArchivo {
        id: String,
        tipo: String,
        momento_registro: DateTime<chrono::FixedOffset>,
        dispositivo_origen: String,
        datos: Value,
    }

    let mut lineas = contenido.lines();

    // Leemos el encabezado
    let primera = match lineas.next() {
        Some(l) => l,
        None => return Err(ErrorDominio::nuevo("archivo", "Archivo vacío.")),
    };

    let encabezado: EncabezadoLibro = serde_json::from_str(primera)
        .map_err(|_| ErrorDominio::nuevo("archivo", "Encabezado inválido."))?;

    if encabezado.formato != FORMATO_LIBRO {
        return Err(ErrorDominio::nuevo(
            "archivo",
            "El archivo no corresponde a un respaldo de Cuentas Claras.",
        ));
    }

    if encabezado.version != VERSION_FORMATO_ACTUAL {
        let msg = format!(
            "Versión de formato no soportada: el archivo tiene la versión {} y esta aplicación soporta la versión {}.",
            encabezado.version, VERSION_FORMATO_ACTUAL
        );
        return Err(ErrorDominio::nuevo("version", &msg));
    }

    let fecha = DateTime::parse_from_rfc3339(&encabezado.fecha_exportacion)
        .map_err(|_| ErrorDominio::nuevo("archivo", "Fecha de exportación inválida."))?;

    if fecha.offset().local_minus_utc() != 0 {
        return Err(ErrorDominio::nuevo(
            "archivo",
            "La fecha debe estar en UTC.",
        ));
    }

    // No usamos la cantidad del encabezado para reservar memoria
    let mut eventos = Vec::new();

    // Revisamos cada evento
    for (i, linea) in lineas.enumerate() {
        let error =
            |msg: &str| ErrorDominio::nuevo("archivo", &format!("Línea {}: {}", i + 2, msg));

        if eventos.len() == encabezado.cantidad_eventos {
            return Err(error("Sobran eventos."));
        }

        let dato: EventoArchivo =
            serde_json::from_str(linea).map_err(|_| error("No se pudo leer el evento."))?;

        if uuid::Uuid::parse_str(&dato.id).is_err() {
            return Err(error("Id inválido."));
        }

        if dato.dispositivo_origen.trim().is_empty() {
            return Err(error("Falta el dispositivo de origen."));
        }

        if dato.momento_registro.offset().local_minus_utc() != 0 {
            return Err(error("Fecha fuera de UTC."));
        }

        if !dato.datos.is_object() {
            return Err(error("Se esperaba un objeto JSON."));
        }

        let datos = dato.datos.to_string();

        if !cuentas_claras_dominio::datos_evento_validos(&dato.tipo, &datos) {
            return Err(ErrorDominio::nuevo(
                "archivo",
                &format!("Los datos del evento en la línea {} no son válidos.", i + 2),
            ));
        }

        let evento = EventoLibro {
            id: dato.id,
            tipo: dato.tipo,
            momento_registro: dato.momento_registro.with_timezone(&Utc),
            dispositivo_origen: dato.dispositivo_origen,
            datos_json: datos,
        };

        cuentas_claras_dominio::validar_datos_evento_e9(&evento)
            .map_err(|e| error(&e.mensaje))?;

        eventos.push(evento);
    }

    if eventos.len() != encabezado.cantidad_eventos {
        let msg = format!(
            "Se esperaban {} eventos y hay {}.",
            encabezado.cantidad_eventos,
            eventos.len()
        );
        return Err(ErrorDominio::nuevo("archivo", &msg));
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

/// Puerto pequeño para fusionar eventos importados de forma atómica e idempotente.
pub trait RepositorioFusion {
    fn fusionar_eventos(&mut self, entrantes: &[EventoLibro]) -> Result<ResultadoFusion, String>;
}

pub fn es_json_cifrado(contenido: &[u8]) -> bool {
    serde_json::from_slice::<Value>(contenido)
        .ok()
        .and_then(|valor| {
            valor
                .get("formato")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .as_deref()
        == Some(FORMATO_CIFRADO)
}

/// Detecta respaldos cifrados válidos, truncados en el prefijo o con encabezado cifrado parcial.
pub fn es_archivo_cifrado(contenido: &[u8]) -> bool {
    es_json_cifrado(contenido)
        || contenido.starts_with(FORMATO_CIFRADO.as_bytes())
        || contenido.starts_with(b"cuentas-claras-respaldo")
        || (contenido.len() >= 4 && FORMATO_CIFRADO.as_bytes().starts_with(contenido))
}

/// Devuelve la advertencia de seguridad correspondiente al modo de exportación elegido.
pub fn advertencia_exportacion(cifrado: bool) -> &'static str {
    if cifrado {
        ADVERTENCIA_EXPORTACION_CIFRADA
    } else {
        ADVERTENCIA_EXPORTACION_SIN_CIFRAR
    }
}

/// Exporta eventos a bytes usando los puertos de cifrado y reloj inyectados.
pub fn exportar_bytes_con_cifrador_y_reloj(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    cifrador: &dyn CifradorRespaldo,
    reloj: &impl Reloj,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo leer el libro local."))?;
    let ahora = reloj.ahora();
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

/// Valida, descifra e importa eventos usando los puertos de fusión y cifrado.
pub fn importar_bytes_con_cifrador(
    repo: &mut impl RepositorioFusion,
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
        let descifrado = cifrador.descifrar(contenido, f).map_err(|err| match err {
            ErrorCifrado::FormatoInvalido => ErrorDominio::nuevo("archivo", MENSAJE_FRASE_O_DANADO),
            otro => ErrorDominio::from(otro),
        })?;
        String::from_utf8(descifrado)
            .map_err(|_| ErrorDominio::nuevo("archivo", MENSAJE_FRASE_O_DANADO))?
    } else {
        String::from_utf8(contenido.to_vec()).map_err(|_| {
            let mensaje = if frase.is_some_and(|f| !f.is_empty()) {
                MENSAJE_FRASE_O_DANADO
            } else {
                "El archivo no es un texto válido ni un respaldo cifrado reconocido."
            };
            ErrorDominio::nuevo("archivo", mensaje)
        })?
    };

    let (_encabezado, eventos) = parsear_eventos_ndjson(&texto_claro)?;
    repo.fusionar_eventos(&eventos)
        .map_err(|e| ErrorDominio::nuevo("importacion", &e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion_eventos::preparar_fusion;

    #[derive(Default)]
    struct RepoMemoriaFusion {
        eventos: Vec<EventoLibro>,
    }

    impl RepositorioEventos for RepoMemoriaFusion {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }
        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.eventos.clone())
        }
    }

    impl RepositorioFusion for RepoMemoriaFusion {
        fn fusionar_eventos(
            &mut self,
            entrantes: &[EventoLibro],
        ) -> Result<ResultadoFusion, String> {
            let (nuevos, informe) =
                preparar_fusion(&self.eventos, entrantes).map_err(|e| e.mensaje)?;
            self.eventos.extend(nuevos);
            Ok(informe)
        }
    }

    struct RelojFijo;
    impl Reloj for RelojFijo {
        fn ahora(&self) -> DateTime<Utc> {
            DateTime::parse_from_rfc3339("2026-10-20T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
        }
    }

    struct CifradorFalso;
    impl CifradorRespaldo for CifradorFalso {
        fn cifrar(&self, texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
            if frase.chars().count() < LONGITUD_MINIMA_FRASE {
                return Err(ErrorCifrado::FraseCorta);
            }
            let mut salida = FORMATO_CIFRADO.as_bytes().to_vec();
            salida.push(b'|');
            salida.extend_from_slice(frase.as_bytes());
            salida.push(b'|');
            salida.extend_from_slice(texto_plano);
            Ok(salida)
        }

        fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
            let resto = contenido
                .strip_prefix(FORMATO_CIFRADO.as_bytes())
                .and_then(|b| b.strip_prefix(b"|"))
                .ok_or(ErrorCifrado::FormatoInvalido)?;
            let prefijo_frase = format!("{frase}|");
            let plano = resto
                .strip_prefix(prefijo_frase.as_bytes())
                .ok_or(ErrorCifrado::AutenticacionFallida)?;
            Ok(plano.to_vec())
        }
    }

    fn evento_cuenta(id: &str, nombre: &str) -> EventoLibro {
        EventoLibro {
            id: id.into(),
            tipo: "CuentaCreada".into(),
            momento_registro: RelojFijo.ahora(),
            dispositivo_origen: "disp-test".into(),
            datos_json: format!(
                r#"{{"cuenta_id":"cta-{id}","nombre":"{nombre}","tipo":"efectivo","saldo_inicial":{{"cantidad":"100.00","moneda":"USD"}}}}"#
            ),
        }
    }

    #[test]
    fn exportar_e_importar_sin_cifrar_es_idempotente_en_memoria() {
        let mut origen = RepoMemoriaFusion::default();
        origen
            .guardar_evento(&evento_cuenta(
                "00000000-0000-0000-0000-000000000001",
                "Cartera",
            ))
            .unwrap();

        let (bytes, cantidad, fecha) = exportar_bytes_con_cifrador_y_reloj(
            &origen,
            false,
            None,
            None,
            &CifradorFalso,
            &RelojFijo,
        )
        .unwrap();
        assert_eq!(cantidad, 1);
        assert!(fecha.starts_with("2026-10-20"));
        assert!(!es_archivo_cifrado(&bytes));

        let mut destino = RepoMemoriaFusion::default();
        let primero =
            importar_bytes_con_cifrador(&mut destino, &bytes, None, &CifradorFalso).unwrap();
        assert_eq!(primero.nuevos, 1);
        assert_eq!(primero.ya_existian, 0);

        let segundo =
            importar_bytes_con_cifrador(&mut destino, &bytes, None, &CifradorFalso).unwrap();
        assert_eq!(segundo.nuevos, 0);
        assert_eq!(segundo.ya_existian, 1);
    }

    #[test]
    fn exportar_e_importar_cifrado_valida_frase_con_puertos_falsos() {
        let mut origen = RepoMemoriaFusion::default();
        origen
            .guardar_evento(&evento_cuenta(
                "00000000-0000-0000-0000-000000000002",
                "Banco",
            ))
            .unwrap();
        let frase = "frase-secreta-segura";

        let (bytes, _, _) = exportar_bytes_con_cifrador_y_reloj(
            &origen,
            true,
            Some(frase),
            Some(frase),
            &CifradorFalso,
            &RelojFijo,
        )
        .unwrap();
        assert!(es_archivo_cifrado(&bytes));

        let mut destino = RepoMemoriaFusion::default();
        let sin_frase =
            importar_bytes_con_cifrador(&mut destino, &bytes, None, &CifradorFalso).unwrap_err();
        assert_eq!(sin_frase.campo, "frase");

        let frase_mala = importar_bytes_con_cifrador(
            &mut destino,
            &bytes,
            Some("otra-frase-distinta"),
            &CifradorFalso,
        )
        .unwrap_err();
        assert_eq!(frase_mala.campo, "frase");

        let ok =
            importar_bytes_con_cifrador(&mut destino, &bytes, Some(frase), &CifradorFalso).unwrap();
        assert_eq!(ok.nuevos, 1);
        assert_eq!(destino.eventos.len(), 1);
    }
}
