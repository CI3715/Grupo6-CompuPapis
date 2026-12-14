//! Adaptador HTTP para el cursor de cambios grupales.
use crate::aplicacion::sincronizacion::*;
use crate::auth;
use axum::{
    Json,
    extract::{Query, State as AxumState, rejection::QueryRejection},
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub struct ParametrosCambios {
    pub desde: Option<String>,
}

#[allow(dead_code)]
impl ErrorCursorCambios {
    pub fn a_respuesta_http(&self) -> (StatusCode, Json<Value>) {
        match self {
            Self::CursorInvalido(mensaje) => (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "codigo": "cursor_invalido",
                    "mensaje": mensaje
                })),
            ),
        }
    }
}

#[cfg(test)]
impl ErrorDestinatarios {
    pub fn codigo_http(&self) -> StatusCode {
        match self {
            Self::GrupoNoAccesible => StatusCode::NOT_FOUND,
            Self::SinParticipantes
            | Self::ParticipanteDuplicado(_)
            | Self::ParticipanteNoMiembro(_) => StatusCode::BAD_REQUEST,
        }
    }
}

fn error_interno_cambios() -> (StatusCode, Json<Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({
            "codigo": "error_interno",
            "mensaje": "No se pudo completar la operación."
        })),
    )
}

pub async fn obtener_cambios_http(
    AxumState(estado): AxumState<auth::State>,
    headers: HeaderMap,
    parametros: Result<Query<ParametrosCambios>, QueryRejection>,
) -> Result<(StatusCode, Json<RespuestaCambios>), (StatusCode, Json<Value>)> {
    let usuario_id = auth::autenticar(&headers, &estado).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "codigo": "no_autorizado",
                "mensaje": "Sesión inválida o vencida."
            })),
        )
    })?;

    let Query(consulta) = parametros.map_err(|_| {
        ErrorCursorCambios::CursorInvalido("El parámetro de consulta desde es inválido.")
            .a_respuesta_http()
    })?;

    let respuesta = obtener_cambios_con_puerto(&estado.pool, usuario_id, consulta.desde.as_deref())
        .await
        .map_err(|err| match err {
            ErrorCambios::CursorInvalido(msg) => {
                ErrorCursorCambios::CursorInvalido(msg).a_respuesta_http()
            }
            ErrorCambios::Interno => error_interno_cambios(),
        })?;

    Ok((StatusCode::OK, Json(respuesta)))
}
