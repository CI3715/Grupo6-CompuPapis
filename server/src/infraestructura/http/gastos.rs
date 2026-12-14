//! Traducción entre HTTP y el caso de uso de gastos.
use crate::aplicacion::gastos::*;
use crate::{auth, division::Regla};
use axum::{
    Json,
    extract::{Path, State as AxumState, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

// Nombre estándar del encabezado HTTP para claves de idempotencia
pub const ENCABEZADO_IDEMPOTENCY_KEY: &str = "idempotency-key";

// Mensaje uniforme para ocultar si un grupo existe o falta membresía
const MENSAJE_GRUPO_NO_ENCONTRADO: &str = "Grupo no encontrado.";

// Mensaje uniforme cuando se reutiliza una clave con datos distintos
pub const MENSAJE_CONFLICTO_IDEMPOTENCIA: &str =
    "Clave Idempotency-Key ya usada con datos distintos.";

impl ErrorPrecondicionGasto {
    pub fn a_respuesta_http(&self) -> (StatusCode, Json<Value>) {
        match self {
            Self::NoAutorizado => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "mensaje": "Sesión inválida o vencida." })),
            ),
            Self::GrupoNoAccesible => (
                StatusCode::NOT_FOUND,
                Json(json!({ "mensaje": MENSAJE_GRUPO_NO_ENCONTRADO })),
            ),
            Self::ClaveInvalida(mensaje) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "mensaje": mensaje })))
            }
            Self::ErrorInterno => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "mensaje": "No se pudo completar la operación." })),
            ),
        }
    }
}

pub fn extraer_clave_idempotencia(
    headers: &HeaderMap,
) -> Result<Option<ClaveIdempotencia>, ErrorPrecondicionGasto> {
    let mut valores = headers.get_all(ENCABEZADO_IDEMPOTENCY_KEY).iter();
    let Some(primero) = valores.next() else {
        return Ok(None);
    };

    if valores.next().is_some() {
        return Err(ErrorPrecondicionGasto::ClaveInvalida(
            "Envía un solo encabezado Idempotency-Key.",
        ));
    }

    let texto = primero.to_str().map_err(|_| {
        ErrorPrecondicionGasto::ClaveInvalida("Idempotency-Key debe contener texto ASCII válido.")
    })?;

    ClaveIdempotencia::nueva(texto).map(Some)
}

pub async fn validar_precondiciones_gasto(
    estado: &auth::State,
    headers: &HeaderMap,
    grupo_id: Uuid,
) -> Result<PrecondicionesGasto, ErrorPrecondicionGasto> {
    let usuario_id =
        auth::autenticar(headers, estado).map_err(|_| ErrorPrecondicionGasto::NoAutorizado)?;

    let es_miembro = estado
        .pool
        .es_miembro_aceptado(grupo_id, usuario_id)
        .await
        .map_err(|_| ErrorPrecondicionGasto::ErrorInterno)?;

    validar_acceso_grupo(es_miembro)?;

    let clave_idempotencia = extraer_clave_idempotencia(headers)?;
    Ok(PrecondicionesGasto {
        usuario_id,
        clave_idempotencia,
    })
}

#[derive(Deserialize)]
pub struct SolicitudParticipanteGasto {
    pub usuario_id: Uuid,
    pub valor: Option<String>,
}

#[derive(Deserialize)]
pub struct SolicitudRegistrarGasto {
    pub concepto: String,
    pub monto: String,
    pub fecha: NaiveDate,
    pub pagado_por: Uuid,
    pub regla: Regla,
    pub participantes: Vec<SolicitudParticipanteGasto>,
}

impl SolicitudRegistrarGasto {
    fn a_gasto_nuevo(self, grupo_id: Uuid) -> GastoNuevo {
        GastoNuevo {
            grupo_id,
            pagado_por: self.pagado_por,
            concepto: self.concepto,
            monto: self.monto,
            fecha: self.fecha,
            regla: self.regla,
            participantes: self
                .participantes
                .into_iter()
                .map(|p| ParticipanteNuevo {
                    usuario_id: p.usuario_id,
                    valor: p.valor,
                })
                .collect(),
        }
    }
}

pub fn mapear_resultado_gasto_http(resultado: ResultadoRegistroGasto) -> (StatusCode, Json<Value>) {
    match resultado {
        ResultadoRegistroGasto::Creado(gasto) => (StatusCode::CREATED, Json(json!(gasto))),
        ResultadoRegistroGasto::Existente(gasto) => (StatusCode::OK, Json(json!(gasto))),
        ResultadoRegistroGasto::ConflictoIdempotencia => (
            StatusCode::CONFLICT,
            Json(json!({ "mensaje": MENSAJE_CONFLICTO_IDEMPOTENCIA })),
        ),
    }
}

pub fn mapear_error_gasto_http(error: ErrorGasto) -> (StatusCode, Json<Value>) {
    match error {
        ErrorGasto::SinAcceso => (
            StatusCode::NOT_FOUND,
            Json(json!({ "mensaje": MENSAJE_GRUPO_NO_ENCONTRADO })),
        ),
        ErrorGasto::Invalido(mensaje) => {
            (StatusCode::BAD_REQUEST, Json(json!({ "mensaje": mensaje })))
        }
        ErrorGasto::Base(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "mensaje": "No se pudo completar la operación." })),
        ),
    }
}

pub async fn registrar_gasto_http(
    AxumState(estado): AxumState<auth::State>,
    headers: HeaderMap,
    Path(grupo_id): Path<Uuid>,
    cuerpo: Result<Json<SolicitudRegistrarGasto>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let precondiciones = validar_precondiciones_gasto(&estado, &headers, grupo_id)
        .await
        .map_err(|error| error.a_respuesta_http())?;

    let Json(solicitud) = cuerpo.map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "mensaje": "Datos de gasto inválidos." })),
        )
    })?;

    let resultado = registrar_gasto_idempotente(
        &estado.pool,
        &precondiciones,
        solicitud.a_gasto_nuevo(grupo_id),
    )
    .await
    .map_err(mapear_error_gasto_http)?;

    Ok(mapear_resultado_gasto_http(resultado))
}
