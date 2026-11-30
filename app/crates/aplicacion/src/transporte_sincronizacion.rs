//! Contrato de transporte de lotes para sincronización personal.
use cuentas_claras_dominio::ErrorDominio;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ReferenciaLote {
    pub dispositivo_id: String,
    pub nombre_archivo: String,
}

impl ReferenciaLote {
    pub fn clave(&self) -> String {
        format!("{}/{}", self.dispositivo_id, self.nombre_archivo)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoPublicacion {
    Publicado,
    /// El remoto avanzó concurrentemente (Git): el motor debe volver al paso 1 y reintentar.
    RemotoActualizado,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorTransporte {
    DestinoInaccesible(String),
    CredencialesInvalidas,
    ErrorOperacion(String),
}

impl ErrorTransporte {
    pub fn a_error_dominio(&self) -> ErrorDominio {
        match self {
            Self::DestinoInaccesible(detalle) => ErrorDominio::nuevo("destino", detalle),
            Self::CredencialesInvalidas => ErrorDominio::nuevo(
                "credenciales",
                "Las credenciales de Git fueron rechazadas. Actualízalas en la configuración de sincronización y vuelve a intentarlo.",
            ),
            Self::ErrorOperacion(msg) => ErrorDominio::nuevo("sincronizacion", msg),
        }
    }
}

/// Puerto hexagonal para destinos de sincronización personal (Git, Carpeta, Memoria).
/// Agregar un destino nuevo solo requiere implementar este trait, sin tocar el dominio.
pub trait TransporteSincronizacion {
    fn preparar(&mut self) -> Result<(), ErrorTransporte>;
    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte>;
    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte>;
    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte>;
    fn publicar(&mut self, mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte>;
}
