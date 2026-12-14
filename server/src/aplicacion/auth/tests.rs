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
    duplicate["nombre_usuario"] = format!("v{}", &Uuid::new_v4().simple().to_string()[..20]).into();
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
