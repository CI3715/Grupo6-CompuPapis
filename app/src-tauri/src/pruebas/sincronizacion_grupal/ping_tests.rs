//! Pruebas de conectividad ping_servidor y aislamiento offline.

use crate::comandos::sistema::ping_servidor;
use crate::sqlite_repo::RepositorioSqlite;
use crate::{AppState, PingState, domain};
use std::sync::Mutex;
use tauri::Manager;

#[tokio::test]
async fn ping_servidor_usa_url_configurada_en_app_state() {
    use axum::{Json, Router, routing::get};
    use serde_json::{Value, json};
    use uuid::Uuid;

    async fn responder_ping() -> Json<Value> {
        Json(json!({
            "estado": "ok",
            "mensaje": "Servidor Cuentas Claras activo",
            "version": "0.1.0",
            "timestamp": "2026-12-10T00:00:00Z"
        }))
    }

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direccion = listener.local_addr().unwrap();
    let router = Router::new().route("/ping", get(responder_ping));
    let servidor = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let ruta = std::env::temp_dir().join(format!("ping-ok-{}.sqlite", Uuid::new_v4()));
    let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
    let dispositivo_id = repo.dispositivo_id().unwrap();
    let app = tauri::test::mock_app();
    app.manage(AppState {
        repo: Mutex::new(repo),
        server_url: format!("http://{direccion}"),
        ruta_token_fallback: ruta.clone(),
        app_dir: std::env::temp_dir(),
        dispositivo_id,
        cambio_libro: Default::default(),
    });
    app.manage(PingState {
        http_client: reqwest::Client::new(),
    });

    let resultado = ping_servidor(app.state(), app.state())
        .await
        .expect("El servidor de prueba debe responder al ping");
    assert_eq!(resultado.estado, "ok");
    assert_eq!(resultado.version, "0.1.0");

    servidor.abort();
    let _ = servidor.await;
    drop(app);
    let _ = std::fs::remove_file(ruta);
}

#[tokio::test]
async fn ping_servidor_inaccesible_devuelve_mensaje_claro_y_mantiene_operaciones_locales() {
    use uuid::Uuid;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direccion = listener.local_addr().unwrap();
    drop(listener);

    let ruta = std::env::temp_dir().join(format!("ping-offline-{}.sqlite", Uuid::new_v4()));
    let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
    let dispositivo_id = repo.dispositivo_id().unwrap();
    let app = tauri::test::mock_app();
    app.manage(AppState {
        repo: Mutex::new(repo),
        server_url: format!("http://{direccion}"),
        ruta_token_fallback: ruta.clone(),
        app_dir: std::env::temp_dir(),
        dispositivo_id,
        cambio_libro: Default::default(),
    });
    app.manage(PingState {
        http_client: reqwest::Client::new(),
    });

    let error = ping_servidor(app.state(), app.state())
        .await
        .err()
        .expect("Un servidor apagado debe devolver error");
    assert!(error.contains("servidor"));
    assert!(error.contains("sin conexión"));
    assert!(!error.contains("reqwest"));
    assert!(!error.contains("127.0.0.1"));

    let estado = app.state::<AppState>();
    let mut repo_local = estado.repo.lock().unwrap();
    let cuenta = domain::ejecutar_crear_cuenta(
        &mut *repo_local,
        "Efectivo",
        "efectivo",
        "USD",
        "50.00",
        "test",
    )
    .expect("Las cuentas locales deben crearse sin servidor");
    assert_eq!(cuenta.nombre(), "Efectivo");
    let resumen = domain::ejecutar_listar_cuentas(&*repo_local)
        .expect("Las cuentas locales deben listarse sin servidor");
    assert_eq!(resumen.cuentas.len(), 1);
    drop(repo_local);

    drop(app);
    let _ = std::fs::remove_file(ruta);
}
