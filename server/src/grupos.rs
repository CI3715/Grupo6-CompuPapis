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
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use jsonwebtoken::{EncodingKey, Header, encode};
    use serde::Serialize;
    use tower::ServiceExt;
    #[derive(Serialize)]
    struct Claims {
        sub: Uuid,
        exp: i64,
    }
    #[tokio::test]
    #[ignore = "requiere PostgreSQL de pruebas"]
    async fn flujo_grupo_y_aislamiento() {
        let url = std::env::var("E5_TEST_DATABASE_URL").unwrap();
        let pool = crate::db::conectar_y_migrar(&url).await.unwrap();
        let secret = "secreto de prueba con al menos 32 bytes";
        let state = State::new(pool.clone(), secret.into());
        let app = Router::new()
            .merge(routes(state.clone()))
            .merge(crate::social::routes(state));
        let ana = Uuid::new_v4();
        let beto = Uuid::new_v4();
        let ajeno = Uuid::new_v4();
        for id in [ana, beto, ajeno] {
            let nombre = format!("u{}", &id.simple().to_string()[..20]);
            sqlx::query("INSERT INTO usuarios(id,nombre_usuario,nombre_visible,correo,password_hash) VALUES($1,$2,$2,$3,'test')").bind(id).bind(&nombre).bind(format!("{nombre}@example.com")).execute(&pool).await.unwrap();
        }
        let token = |id| {
            encode(
                &Header::default(),
                &Claims {
                    sub: id,
                    exp: (chrono::Utc::now() + chrono::Duration::minutes(5)).timestamp(),
                },
                &EncodingKey::from_secret(secret.as_bytes()),
            )
            .unwrap()
        };
        let request = |method: &str, path: &str, id: Uuid, body: Value| {
            Request::builder()
                .method(method)
                .uri(path)
                .header("authorization", format!("Bearer {}", token(id)))
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let res = app
            .clone()
            .oneshot(request(
                "POST",
                "/amistades",
                ana,
                json!({"nombre_usuario":format!("u{}", &beto.simple().to_string()[..20])}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let b: Value =
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap();
        let solicitud = b["id"].as_str().unwrap();
        let res = app
            .clone()
            .oneshot(request(
                "POST",
                &format!("/amistades/{solicitud}/respuesta"),
                beto,
                json!({"aceptar":true}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let res = app
            .clone()
            .oneshot(request(
                "POST",
                "/grupos",
                ana,
                json!({"nombre":"Viaje","moneda":"USD","actividad":"Marzo"}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let b: Value =
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap();
        let grupo = b["id"].as_str().unwrap();
        let res = app
            .clone()
            .oneshot(request(
                "POST",
                &format!("/grupos/{grupo}/miembros"),
                ana,
                json!({"usuario_id":beto}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        for id in [beto, ajeno] {
            let res = app
                .clone()
                .oneshot(request("GET", &format!("/grupos/{grupo}"), id, json!({})))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
        }
        let res = app
            .clone()
            .oneshot(request(
                "POST",
                &format!("/grupos/{grupo}/miembros/yo/respuesta"),
                beto,
                json!({"aceptar":true}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let gasto = json!({"concepto":"Cena", "monto":"100.00", "fecha":"2026-10-23", "pagado_por":ana, "regla":"iguales", "participantes":[{"usuario_id":ana},{"usuario_id":beto}]});
        let ruta_gasto = format!("/grupos/{grupo}/gastos");
        for ruta in [
            ruta_gasto.clone(),
            format!("/grupos/{}/gastos", Uuid::new_v4()),
        ] {
            let r = app
                .clone()
                .oneshot(request("POST", &ruta, ajeno, gasto.clone()))
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::NOT_FOUND);
            let cuerpo = to_bytes(r.into_body(), 65536).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&cuerpo).unwrap(),
                json!({"mensaje":"Grupo no encontrado."})
            );
        }
        let mut invalido = gasto.clone();
        invalido["regla"] = "porcentajes".into();
        invalido["participantes"][0]["valor"] = "50".into();
        invalido["participantes"][1]["valor"] = "45".into();
        let r = app
            .clone()
            .oneshot(request("POST", &ruta_gasto, ana, invalido))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        let cuerpo = to_bytes(r.into_body(), 65536).await.unwrap();
        assert!(
            serde_json::from_slice::<Value>(&cuerpo).unwrap()["mensaje"]
                .as_str()
                .unwrap()
                .contains("faltan 5.00")
        );
        let r = app
            .clone()
            .oneshot(request("POST", &ruta_gasto, ana, gasto))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::CREATED);
        let res = app
            .clone()
            .oneshot(request("GET", &format!("/grupos/{grupo}"), beto, json!({})))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let cuerpo = to_bytes(res.into_body(), 65536).await.unwrap();
        let data: Value = serde_json::from_slice(&cuerpo).unwrap();
        assert_eq!(data["actividad"], "Marzo");
        assert_eq!(data["gastos"].as_array().unwrap().len(), 1);
        assert_eq!(data["gastos"][0]["partes"].as_array().unwrap().len(), 2);
        let balances = data["balances"].as_array().unwrap();
        assert_eq!(
            balances
                .iter()
                .find(|b| b["usuario_id"] == ana.to_string())
                .unwrap()["balance"],
            "50.00"
        );
        assert_eq!(
            balances
                .iter()
                .find(|b| b["usuario_id"] == beto.to_string())
                .unwrap()["balance"],
            "-50.00"
        );
        let amistad_id: Uuid = sqlx::query_scalar("SELECT id FROM amistades WHERE (usuario1_id=$1 AND usuario2_id=$2) OR (usuario1_id=$2 AND usuario2_id=$1)").bind(ana).bind(beto).fetch_one(&pool).await.unwrap();
        let borrada = app
            .clone()
            .oneshot(request(
                "DELETE",
                &format!("/amistades/{amistad_id}"),
                ana,
                json!({}),
            ))
            .await
            .unwrap();
        assert_eq!(borrada.status(), StatusCode::NO_CONTENT);
        let aun_visible = app
            .clone()
            .oneshot(request("GET", &format!("/grupos/{grupo}"), beto, json!({})))
            .await
            .unwrap();
        assert_eq!(aun_visible.status(), StatusCode::OK);
        let datos: Value =
            serde_json::from_slice(&to_bytes(aun_visible.into_body(), 65536).await.unwrap())
                .unwrap();
        assert_eq!(datos["gastos"].as_array().unwrap().len(), 1);

        sqlx::query("DELETE FROM eventos_usuario WHERE grupo_id=$1")
            .bind(Uuid::parse_str(grupo).unwrap())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM grupos WHERE id=$1")
            .bind(Uuid::parse_str(grupo).unwrap())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM amistades WHERE usuario1_id=$1 OR usuario2_id=$1")
            .bind(ana)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM solicitudes_amistad WHERE emisor_id=$1 OR destinatario_id=$1")
            .bind(ana)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM usuarios WHERE id=ANY($1)")
            .bind(&[ana, beto, ajeno][..])
            .execute(&pool)
            .await
            .unwrap();
    }
}
