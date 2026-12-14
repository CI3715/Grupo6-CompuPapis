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
mod tests {
    use super::*;
    use argon2::{
        Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
        password_hash::{SaltString, rand_core::OsRng},
    };
    use criptografia::Claims;
    use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};

    fn validar_registro(r: &Registro) -> Result<(), ApiError> {
        aplicacion::validar_registro(&r.nombre_usuario, &r.nombre_visible, &r.correo, &r.password)
            .map_err(mapear_error)
    }
    use sqlx::Row;
    fn registro() -> Registro {
        Registro {
            nombre_usuario: "ana_1".into(),
            nombre_visible: "Ana".into(),
            correo: "ana@example.com".into(),
            password: "1234567890".into(),
        }
    }
    #[tokio::test]
    async fn rutas_rechazan_antes_de_consultar_la_base_de_datos() {
        use axum::{body::Body, http::Request};
        use tower::ServiceExt;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://test:test@127.0.0.1/test")
            .unwrap();
        let app = routes(State::new(
            pool,
            "secreto de prueba con al menos 32 bytes".into(),
        ));
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/usuarios/yo")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = app.oneshot(Request::builder().method("POST").uri("/usuarios").header("content-type", "application/json").body(Body::from(r#"{"nombre_usuario":"ana","nombre_visible":"Ana","correo":"invalido","password":"1234567890"}"#)).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    // Requiere una base PostgreSQL dedicada configurada en E5_TEST_DATABASE_URL.
    #[tokio::test]
    async fn registro_y_sesion_con_postgres() {
        use axum::{
            body::{Body, to_bytes},
            http::Request,
        };
        use tower::ServiceExt;
        let url = std::env::var("E5_TEST_DATABASE_URL")
            .expect("Configura E5_TEST_DATABASE_URL con una base de pruebas");
        let pool = sqlx::PgPool::connect(&url).await.unwrap();
        sqlx::raw_sql(include_str!("../../../migrations/001_usuarios.sql"))
            .execute(&pool)
            .await
            .unwrap();
        let app = routes(State::new(
            pool.clone(),
            "secreto de prueba con al menos 32 bytes".into(),
        ));
        let nombre = format!("u{}", &Uuid::new_v4().simple().to_string()[..20]);
        let correo = format!("{}@example.com", nombre);
        let registro = serde_json::json!({"nombre_usuario": nombre, "nombre_visible": "Ana", "correo": correo, "password": "clave-super-segura"});
        let request = |ruta: &str, body: serde_json::Value| {
            Request::builder()
                .method("POST")
                .uri(ruta)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let response = app
            .clone()
            .oneshot(request("/usuarios", registro.clone()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = to_bytes(response.into_body(), 65536).await.unwrap();
        let user: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(user.get("password_hash").is_none());
        assert!(user.get("password").is_none());
        let row = sqlx::query("SELECT password_hash FROM usuarios WHERE nombre_usuario=$1")
            .bind(&nombre)
            .fetch_one(&pool)
            .await
            .unwrap();
        let stored: String = row.get("password_hash");
        assert!(!stored.contains("clave-super-segura"));
        assert!(
            Argon2::default()
                .verify_password(b"clave-super-segura", &PasswordHash::new(&stored).unwrap())
                .is_ok()
        );
        let mut duplicate = registro.clone();
        duplicate["nombre_usuario"] =
            format!("v{}", &Uuid::new_v4().simple().to_string()[..20]).into();
        duplicate["correo"] = correo.to_uppercase().into();
        let response = app
            .clone()
            .oneshot(request("/usuarios", duplicate))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = to_bytes(response.into_body(), 65536).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["campo"],
            "correo"
        );
        let response = app
            .clone()
            .oneshot(request("/usuarios", registro))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = to_bytes(response.into_body(), 65536).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["campo"],
            "nombre_usuario"
        );
        let response = app
            .clone()
            .oneshot(request(
                "/sesiones",
                serde_json::json!({"correo": correo, "password": "clave-super-segura"}),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 65536).await.unwrap();
        let session: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let token = session["token"].as_str().unwrap();
        let decodificado = decode::<Claims>(
            token,
            &DecodingKey::from_secret(b"secreto de prueba con al menos 32 bytes"),
            &Validation::default(),
        )
        .unwrap()
        .claims;
        let restante = decodificado.exp as i64 - Utc::now().timestamp();
        assert!(
            (3580..=3600).contains(&restante),
            "Vigencia normal inesperada: {restante}"
        );
        let demo = routes(
            State::new(
                pool.clone(),
                "secreto de prueba con al menos 32 bytes".into(),
            )
            .con_modo_demostracion(true),
        );
        let respuesta_demo = demo
            .oneshot(request(
                "/sesiones",
                serde_json::json!({"correo": correo, "password": "clave-super-segura"}),
            ))
            .await
            .unwrap();
        assert_eq!(respuesta_demo.status(), StatusCode::OK);
        let datos_demo = to_bytes(respuesta_demo.into_body(), 65536).await.unwrap();
        let sesion_demo: serde_json::Value = serde_json::from_slice(&datos_demo).unwrap();
        let claims_demo = decode::<Claims>(
            sesion_demo["token"].as_str().unwrap(),
            &DecodingKey::from_secret(b"secreto de prueba con al menos 32 bytes"),
            &Validation::default(),
        )
        .unwrap()
        .claims;
        let restante_demo = claims_demo.exp as i64 - Utc::now().timestamp();
        assert!(
            (580..=600).contains(&restante_demo),
            "Vigencia de demostración inesperada: {restante_demo}"
        );
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/usuarios/yo")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut errors = Vec::new();
        for mail in [&correo, &"noexiste@example.com".to_string()] {
            let response = app
                .clone()
                .oneshot(request(
                    "/sesiones",
                    serde_json::json!({"correo": mail, "password": "incorrecta"}),
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            errors.push(to_bytes(response.into_body(), 65536).await.unwrap());
        }
        assert_eq!(errors[0], errors[1]);
        sqlx::query("DELETE FROM usuarios WHERE nombre_usuario=$1")
            .bind(&nombre)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn vigencia_normal_y_modo_demostracion() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://test:test@127.0.0.1/test")
            .unwrap();
        let normal = State::new(pool.clone(), "secreto de prueba".into());
        let demostracion = State::new(pool, "secreto de prueba".into()).con_modo_demostracion(true);
        assert_eq!(normal.duracion_sesion, Duration::minutes(60));
        assert_eq!(demostracion.duracion_sesion, Duration::minutes(10));
    }

    #[test]
    fn acepta_password_en_registro_y_sesion() {
        let registro = serde_json::json!({"nombre_usuario":"ana", "nombre_visible":"Ana", "correo":"ana@example.com", "password":"1234567890"});
        let datos: Registro = serde_json::from_value(registro).unwrap();
        assert!(validar_registro(&datos).is_ok());
        let credenciales = serde_json::json!({"correo":"ana@example.com", "password":"1234567890"});
        let datos: Credenciales = serde_json::from_value(credenciales).unwrap();
        assert_eq!(datos.password, "1234567890");
    }

    #[test]
    fn validaciones_de_registro() {
        assert!(validar_registro(&registro()).is_ok());
        for nombre in ["ab", "ANA", "abc-", "abcdefghijklmnopqrstuvwxyz12345"] {
            let mut r = registro();
            r.nombre_usuario = nombre.into();
            assert_eq!(
                validar_registro(&r).unwrap_err().1.0.campo,
                "nombre_usuario"
            );
        }
        let mut r = registro();
        r.nombre_visible = "  ".into();
        assert_eq!(
            validar_registro(&r).unwrap_err().1.0.campo,
            "nombre_visible"
        );
        for correo in ["a@", "@x.com", "a@x", "a@@x.com", "a b@x.com"] {
            let mut r = registro();
            r.correo = correo.into();
            assert_eq!(validar_registro(&r).unwrap_err().1.0.campo, "correo");
        }
        let mut r = registro();
        r.password = "123456789".into();
        assert_eq!(validar_registro(&r).unwrap_err().1.0.campo, "password");
    }
    #[test]
    fn hash_es_salado_y_verificable() {
        let a = Argon2::default()
            .hash_password(b"1234567890", &SaltString::generate(&mut OsRng))
            .unwrap()
            .to_string();
        let b = Argon2::default()
            .hash_password(b"1234567890", &SaltString::generate(&mut OsRng))
            .unwrap()
            .to_string();
        assert_ne!(a, b);
        assert!(!a.contains("1234567890"));
        assert!(
            Argon2::default()
                .verify_password(b"1234567890", &PasswordHash::new(&a).unwrap())
                .is_ok()
        );
    }
    #[test]
    fn tokens_alterados_y_vencidos_se_rechazan() {
        let secret = b"secreto para pruebas suficientemente largo";
        let mut validation = Validation::default();
        validation.leeway = 0;
        for exp in [
            (Utc::now() - Duration::minutes(1)).timestamp() as usize,
            (Utc::now() + Duration::minutes(1)).timestamp() as usize,
        ] {
            let token = encode(
                &Header::default(),
                &Claims {
                    sub: Uuid::new_v4(),
                    exp,
                },
                &EncodingKey::from_secret(secret),
            )
            .unwrap();
            assert_eq!(
                decode::<Claims>(&token, &DecodingKey::from_secret(secret), &validation).is_ok(),
                exp > Utc::now().timestamp() as usize
            );
            assert!(
                decode::<Claims>(
                    &token,
                    &DecodingKey::from_secret(b"otro secreto"),
                    &validation
                )
                .is_err()
            );
        }
    }
}
