pub mod aplicacion;
mod postgres;
pub mod repositorio;

use crate::auth::{self, State};
use aplicacion::ErrorGrupo;
use axum::{
    Json, Router,
    extract::{Path, State as AxumState},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

type Api<T> = Result<T, (StatusCode, Json<Value>)>;

fn error(s: StatusCode, m: &str) -> (StatusCode, Json<Value>) {
    (s, Json(json!({"mensaje": m})))
}

fn mapear_error(err: ErrorGrupo) -> (StatusCode, Json<Value>) {
    match err {
        ErrorGrupo::DatosInvalidos => error(StatusCode::BAD_REQUEST, "Nombre o moneda inválidos."),
        ErrorGrupo::Oculto => error(StatusCode::NOT_FOUND, "Grupo no encontrado."),
        ErrorGrupo::SoloAdmin => error(
            StatusCode::FORBIDDEN,
            "Solo el administrador puede invitar.",
        ),
        ErrorGrupo::SoloAmigos => error(StatusCode::FORBIDDEN, "Solo puedes invitar a tus amigos."),
        ErrorGrupo::ConflictoInvitacion => error(
            StatusCode::CONFLICT,
            "Ya existe una invitación o membresía.",
        ),
        ErrorGrupo::SinInvitacionPendiente => {
            error(StatusCode::CONFLICT, "No hay una invitación pendiente.")
        }
        ErrorGrupo::Interno => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo completar la operación.",
        ),
    }
}

fn user(h: &HeaderMap, s: &State) -> Api<Uuid> {
    auth::autenticar(h, s)
        .map_err(|_| error(StatusCode::UNAUTHORIZED, "Sesión inválida o vencida."))
}

#[derive(Deserialize)]
struct Crear {
    nombre: String,
    descripcion: Option<String>,
    actividad: Option<String>,
    moneda: String,
}

async fn crear(
    AxumState(s): AxumState<State>,
    h: HeaderMap,
    Json(q): Json<Crear>,
) -> Api<(StatusCode, Json<Value>)> {
    let u = user(&h, &s)?;
    let id = aplicacion::crear_grupo(
        &s.pool,
        Uuid::new_v4(),
        u,
        &q.nombre,
        q.descripcion.as_deref(),
        &q.moneda,
        q.actividad.as_deref(),
    )
    .await
    .map_err(mapear_error)?;
    Ok((
        StatusCode::CREATED,
        Json(
            json!({"id": id, "nombre": q.nombre.trim(), "descripcion": q.descripcion, "moneda": q.moneda, "actividad": q.actividad}),
        ),
    ))
}

async fn listar(AxumState(s): AxumState<State>, h: HeaderMap) -> Api<Json<Value>> {
    let u = user(&h, &s)?;
    let listado = aplicacion::listar_grupos(&s.pool, u)
        .await
        .map_err(mapear_error)?;
    let convertir = |g: repositorio::GrupoResumen| json!({"id": g.id, "nombre": g.nombre, "descripcion": g.descripcion, "moneda": g.moneda, "actividad": g.actividad, "es_admin": g.es_admin});
    let grupos = listado
        .grupos
        .into_iter()
        .map(convertir)
        .collect::<Vec<_>>();
    let invitaciones = listado
        .invitaciones
        .into_iter()
        .map(convertir)
        .collect::<Vec<_>>();
    Ok(Json(
        json!({"grupos": grupos, "invitaciones": invitaciones}),
    ))
}

#[derive(Deserialize)]
struct Invitar {
    usuario_id: Uuid,
}

async fn invitar(
    AxumState(s): AxumState<State>,
    h: HeaderMap,
    Path(g): Path<Uuid>,
    Json(q): Json<Invitar>,
) -> Api<(StatusCode, Json<Value>)> {
    let u = user(&h, &s)?;
    aplicacion::invitar_miembro(&s.pool, u, g, q.usuario_id)
        .await
        .map_err(mapear_error)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"grupo_id": g, "usuario_id": q.usuario_id, "estado": "pendiente"})),
    ))
}

#[derive(Deserialize)]
struct Respuesta {
    aceptar: bool,
}

async fn responder(
    AxumState(s): AxumState<State>,
    h: HeaderMap,
    Path(g): Path<Uuid>,
    Json(q): Json<Respuesta>,
) -> Api<Json<Value>> {
    let u = user(&h, &s)?;
    let estado = aplicacion::responder_invitacion(&s.pool, u, g, q.aceptar)
        .await
        .map_err(mapear_error)?;
    Ok(Json(json!({"grupo_id": g, "estado": estado})))
}

async fn detalle(
    AxumState(s): AxumState<State>,
    h: HeaderMap,
    Path(g): Path<Uuid>,
) -> Api<Json<Value>> {
    let u = user(&h, &s)?;
    let d = aplicacion::obtener_detalle(&s.pool, u, g)
        .await
        .map_err(mapear_error)?;
    let miembros = d
        .miembros
        .into_iter()
        .map(|m| {
            json!({"id": m.id, "nombre_usuario": m.nombre_usuario, "nombre_visible": m.nombre_visible, "es_admin": m.es_admin})
        })
        .collect::<Vec<_>>();
    Ok(Json(
        json!({"id": g, "nombre": d.info.nombre, "descripcion": d.info.descripcion, "moneda": d.info.moneda, "actividad": d.info.actividad, "miembros": miembros, "gastos": d.gastos, "balances": d.balances}),
    ))
}

pub fn routes(s: State) -> Router {
    Router::new()
        .route("/grupos", post(crear).get(listar))
        .route("/grupos/{id}", get(detalle))
        // Delega el registro de gastos al handler con control de idempotencia.
        .route("/grupos/{id}/gastos", post(crate::registrar_gasto_http))
        .route("/grupos/{id}/miembros", post(invitar))
        .route("/grupos/{id}/miembros/yo/respuesta", post(responder))
        .with_state(s)
}

#[cfg(test)]
mod tests;
