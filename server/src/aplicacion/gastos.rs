//! Puerto y casos de uso para gastos de grupo.
#[cfg(test)]
use crate::division::Regla;
mod modelos;
#[cfg(test)]
use chrono::NaiveDate;
pub use modelos::*;
use uuid::Uuid;

// Límite máximo de bytes permitidos para una clave de idempotencia
pub const LONGITUD_MAXIMA_CLAVE_IDEMPOTENCIA: usize = 128;

#[allow(async_fn_in_trait)]
pub trait RepositorioGastos {
    async fn es_miembro_aceptado(&self, grupo_id: Uuid, usuario_id: Uuid) -> Result<bool, ()>;
    async fn registrar_con_idempotencia(
        &self,
        solicitante_id: Uuid,
        datos: GastoNuevo,
        clave_idempotencia: Option<&str>,
    ) -> Result<ResultadoRegistroGasto, ErrorGasto>;
}

// Clave de idempotencia HTTP para evitar gastos duplicados
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaveIdempotencia(String);

#[allow(dead_code)]
impl ClaveIdempotencia {
    pub fn nueva(valor: &str) -> Result<Self, ErrorPrecondicionGasto> {
        if valor.is_empty() {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key no puede estar vacío.",
            ));
        }

        if valor.len() > LONGITUD_MAXIMA_CLAVE_IDEMPOTENCIA {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key excede el límite permitido.",
            ));
        }

        if !valor.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key contiene caracteres inválidos.",
            ));
        }

        Ok(Self(valor.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecondicionesGasto {
    pub usuario_id: Uuid,
    pub clave_idempotencia: Option<ClaveIdempotencia>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorPrecondicionGasto {
    NoAutorizado,
    GrupoNoAccesible,
    ClaveInvalida(&'static str),
    ErrorInterno,
}

pub fn validar_acceso_grupo(es_miembro_aceptado: bool) -> Result<(), ErrorPrecondicionGasto> {
    if es_miembro_aceptado {
        Ok(())
    } else {
        Err(ErrorPrecondicionGasto::GrupoNoAccesible)
    }
}

pub async fn registrar_gasto_con_puerto<R: RepositorioGastos>(
    repo: &R,
    precondiciones: &PrecondicionesGasto,
    datos: GastoNuevo,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let es_miembro = repo
        .es_miembro_aceptado(datos.grupo_id, precondiciones.usuario_id)
        .await
        .map_err(|_| ErrorGasto::SinAcceso)?;
    if !es_miembro {
        return Err(ErrorGasto::SinAcceso);
    }
    let clave = precondiciones
        .clave_idempotencia
        .as_ref()
        .map(ClaveIdempotencia::as_str);
    repo.registrar_con_idempotencia(precondiciones.usuario_id, datos, clave)
        .await
}

pub async fn registrar_gasto_idempotente<R: RepositorioGastos>(
    repo: &R,
    precondiciones: &PrecondicionesGasto,
    datos: GastoNuevo,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let clave = precondiciones
        .clave_idempotencia
        .as_ref()
        .map(ClaveIdempotencia::as_str);
    repo.registrar_con_idempotencia(precondiciones.usuario_id, datos, clave)
        .await
}

#[cfg(test)]
mod tests;
