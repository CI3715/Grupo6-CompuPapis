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
        serde_json::from_slice(&to_bytes(aun_visible.into_body(), 65536).await.unwrap()).unwrap();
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
