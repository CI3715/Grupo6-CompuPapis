pub mod aplicacion;
pub mod criptografia;
mod postgres;
pub mod repositorio;
use aplicacion::ErrorAplicacion;
use axum::{
    Json, Router,
    extract::{State as AxumState, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use chrono::{DateTime, Duration, Utc};
use criptografia::{PasswordArgon2, ServicioToken, TokenJwt};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct State {
    pub(crate) pool: PgPool,
    secret: String,
    duracion_sesion: Duration,
}
impl State {
    pub fn new(pool: PgPool, secret: String) -> Self {
        Self {
            pool,
            secret,
            duracion_sesion: Duration::minutes(60),
        }
    }

    pub fn con_modo_demostracion(mut self, habilitado: bool) -> Self {
        if habilitado {
            self.duracion_sesion = Duration::minutes(10);
        }
        self
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Registro {
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    password: String,
}
#[derive(Deserialize)]
struct Credenciales {
    correo: String,
    password: String,
}
#[derive(Clone, Serialize)]
pub struct Usuario {
    pub id: Uuid,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: DateTime<Utc>,
}
#[derive(Serialize)]
struct Sesion {
    token: String,
    vencimiento: DateTime<Utc>,
    usuario: Usuario,
}
#[derive(Serialize)]
struct Error {
    campo: &'static str,
    mensaje: &'static str,
}
type ApiError = (StatusCode, Json<Error>);
fn error(status: StatusCode, campo: &'static str, mensaje: &'static str) -> ApiError {
    (status, Json(Error { campo, mensaje }))
}
fn token_invalido() -> ApiError {
    error(
        StatusCode::UNAUTHORIZED,
        "general",
        "Sesión inválida o vencida.",
    )
}
fn mapear_error(err: ErrorAplicacion) -> ApiError {
    match err {
        ErrorAplicacion::Invalido { campo, mensaje } => {
            error(StatusCode::BAD_REQUEST, campo, mensaje)
        }
        ErrorAplicacion::CorreoDuplicado => error(
            StatusCode::CONFLICT,
            "correo",
            "Este campo ya está registrado.",
        ),
        ErrorAplicacion::NombreDuplicado => error(
            StatusCode::CONFLICT,
            "nombre_usuario",
            "Este campo ya está registrado.",
        ),
        ErrorAplicacion::CredencialesInvalidas => error(
            StatusCode::UNAUTHORIZED,
            "general",
            "Correo o contraseña incorrectos.",
        ),
        ErrorAplicacion::TokenInvalido => token_invalido(),
        ErrorAplicacion::Interno => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "general",
            "No se pudo completar la operación.",
        ),
    }
}

async fn registrar(
    AxumState(s): AxumState<State>,
    body: Result<Json<Registro>, JsonRejection>,
) -> Result<(StatusCode, Json<Usuario>), ApiError> {
    let Json(r) = body.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "general",
            "Datos de registro inválidos.",
        )
    })?;
    let usuario = aplicacion::registrar_usuario(
        &s.pool,
        &PasswordArgon2,
        Uuid::new_v4(),
        &r.nombre_usuario,
        &r.nombre_visible,
        &r.correo,
        &r.password,
    )
    .await
    .map_err(mapear_error)?;
    Ok((StatusCode::CREATED, Json(usuario)))
}

async fn iniciar(
    AxumState(s): AxumState<State>,
    body: Result<Json<Credenciales>, JsonRejection>,
) -> Result<Json<Sesion>, ApiError> {
    let Json(c) = body.map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "general",
            "Datos de inicio de sesión inválidos.",
        )
    })?;
    let tokens = TokenJwt::new(&s.secret, s.duracion_sesion);
    let (token, vencimiento, usuario) =
        aplicacion::iniciar_sesion(&s.pool, &PasswordArgon2, &tokens, &c.correo, &c.password)
            .await
            .map_err(mapear_error)?;
    Ok(Json(Sesion {
        token,
        vencimiento,
        usuario,
    }))
}

pub(crate) fn autenticar(headers: &HeaderMap, state: &State) -> Result<Uuid, StatusCode> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    TokenJwt::new(&state.secret, state.duracion_sesion)
        .verificar(token)
        .map_err(|_| StatusCode::UNAUTHORIZED)
}

async fn perfil(
    AxumState(s): AxumState<State>,
    headers: HeaderMap,
) -> Result<Json<Usuario>, ApiError> {
    let token = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or_else(token_invalido)?;
    let tokens = TokenJwt::new(&s.secret, s.duracion_sesion);
    let user = aplicacion::obtener_perfil(&s.pool, &tokens, token)
        .await
        .map_err(mapear_error)?;
    Ok(Json(user))
}

pub fn routes(state: State) -> Router {
    Router::new()
        .route("/usuarios", post(registrar))
        .route("/sesiones", post(iniciar))
        .route("/usuarios/yo", get(perfil))
        .with_state(state)
}

#[cfg(test)]
mod tests;
