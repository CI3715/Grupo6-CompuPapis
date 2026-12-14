use super::*;
use std::sync::Mutex;

#[test]
fn payload_no_incluye_datos_del_libro_personal() {
    let datos = json!({"concepto": "Cena", "monto": "10.00", "cuenta": "privada", "saldo": "100", "movimientos": [], "tasas": []});
    let payload = datos_gasto_grupo(&datos);
    for campo in ["cuenta", "saldo", "movimientos", "tasas"] {
        assert!(payload.get(campo).is_none());
    }
    assert_eq!(payload["concepto"], "Cena");
}

#[tokio::test]
async fn comandos_y_adaptador_http_cubren_operaciones_y_errores() {
    use crate::{autenticacion::SesionLocal, sqlite_repo::RepositorioSqlite};
    use axum::{
        Json, Router, extract::State as AxumState, http::StatusCode, response::IntoResponse,
        routing::any,
    };
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
    };
    use tauri::Manager;

    async fn respuesta(AxumState(codigo): AxumState<Arc<AtomicU16>>) -> impl IntoResponse {
        let estado = StatusCode::from_u16(codigo.load(Ordering::SeqCst)).unwrap();
        (
            estado,
            [(axum::http::header::CONNECTION, "close")],
            Json(json!({
                "id": "00000000-0000-0000-0000-000000000001",
                "nombre": "Grupo de prueba",
                "moneda": "USD",
                "miembros": [
                    {"id": "00000000-0000-0000-0000-000000000002", "nombre_usuario": "ana", "nombre_visible": "Ana", "es_admin": true},
                    {"id": "00000000-0000-0000-0000-000000000003", "nombre_usuario": "beto", "nombre_visible": "Beto", "es_admin": false}
                ],
                "gastos": [
                    {
                        "id": "00000000-0000-0000-0000-000000000004",
                        "pagado_por": "00000000-0000-0000-0000-000000000002",
                        "concepto": "Comida", "monto": "10.00", "fecha": "2026-11-20",
                        "partes": [
                            {"usuario_id": "00000000-0000-0000-0000-000000000002", "monto": "5.00"},
                            {"usuario_id": "00000000-0000-0000-0000-000000000003", "monto": "5.00"}
                        ]
                    }
                ],
                "balances": [
                    {"usuario_id": "00000000-0000-0000-0000-000000000002", "pagado": "10.00", "corresponde": "5.00", "balance": "5.00"},
                    {"usuario_id": "00000000-0000-0000-0000-000000000003", "pagado": "0.00", "corresponde": "5.00", "balance": "-5.00"}
                ],
                "grupos": [
                    {
                        "id": "00000000-0000-0000-0000-000000000001",
                        "moneda": "USD"
                    }
                ],
                "mensaje": "rechazo"
            })),
        )
    }
    let modo = Arc::new(AtomicU16::new(200));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direccion = listener.local_addr().unwrap();
    let router = Router::new()
        .fallback(any(respuesta))
        .with_state(modo.clone());
    let servidor = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let ruta = std::env::temp_dir().join(format!("social-test-{}.sqlite", Uuid::new_v4()));
    let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
    let usuario = Uuid::new_v4().to_string();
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
    app.manage(AuthState {
        sesion: Mutex::new(Some(SesionLocal {
            token: "token".into(),
            usuario_id: usuario.clone(),
            id_sesion: "sesion-prueba".into(),
        })),
    });
    let id = "00000000-0000-0000-0000-000000000001";
    let datos = json!({"id":id,"concepto":"Cena","monto":"10.00","fecha":"2026-11-20","pagado_por":id,"regla":"iguales","participantes":[],"usuario":"ana","nombre_usuario":"ana","nombre":"Grupo","moneda":"USD","aceptar":true,"usuario_id":id});
    for accion in [
        "buscar_usuario",
        "listar_amistades",
        "invitar_amistad",
        "responder_amistad",
        "eliminar_amistad",
        "listar_grupos",
        "crear_grupo",
        "detalle_grupo",
        "invitar_grupo",
        "responder_grupo",
        "registrar_gasto",
    ] {
        assert!(
            operacion_social(
                accion.into(),
                datos.clone(),
                app.state(),
                app.state(),
                app.state()
            )
            .await
            .is_ok(),
            "{accion}"
        );
    }
    let repo = app
        .state::<AppState>()
        .repo
        .lock()
        .unwrap()
        .para_usuario(&usuario)
        .unwrap();
    assert_eq!(
        repo.obtener_moneda_grupo(id).unwrap().as_deref(),
        Some("USD")
    );
    assert!(
        operacion_social(
            "inexistente".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .is_err()
    );
    assert!(
        operacion_social(
            "detalle_grupo".into(),
            json!({}),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .is_err()
    );
    // Consultamos los pagos del grupo
    let datos_deudas = json!({"id": id});

    let resp = operacion_social(
        "simplificar_deudas".into(),
        datos_deudas.clone(),
        app.state(),
        app.state(),
        app.state(),
    )
    .await
    .unwrap();

    assert_eq!(resp["grupo_id"], id);
    assert_eq!(resp["moneda"], "USD");
    assert_eq!(resp["minimo_comprobado"], true);

    let pagos = resp["pagos"].as_array().unwrap();

    assert_eq!(pagos.len(), 1);

    assert_eq!(pagos[0]["deudor"], "Beto (@beto)");
    assert_eq!(pagos[0]["acreedor"], "Ana (@ana)");
    assert_eq!(pagos[0]["monto"], "5.00");

    // Vemos que no se haya registrado otro gasto
    assert!(repo.listar_cola_gastos().unwrap().is_empty());

    // Probamos con un usuario que no puede entrar al grupo
    modo.store(404, Ordering::SeqCst);

    let resp = operacion_social(
        "simplificar_deudas".into(),
        datos_deudas.clone(),
        app.state(),
        app.state(),
        app.state(),
    )
    .await;

    assert!(resp.is_err());

    // Ahora probamos con la sesion vencida
    modo.store(401, Ordering::SeqCst);

    let error = operacion_social(
        "simplificar_deudas".into(),
        datos_deudas.clone(),
        app.state(),
        app.state(),
        app.state(),
    )
    .await
    .unwrap_err();

    assert_eq!(error.campo, "sesion");

    // Tampoco queremos una propuesta si el servidor no devuelve datos
    modo.store(204, Ordering::SeqCst);

    let resp = operacion_social(
        "simplificar_deudas".into(),
        datos_deudas,
        app.state(),
        app.state(),
        app.state(),
    )
    .await;

    assert!(resp.is_err());

    modo.store(200, Ordering::SeqCst);

    let ruta_csv = std::env::temp_dir().join(format!("resumen-grupo-{}.csv", Uuid::new_v4()));

    let datos_csv = json!({
        "id": id,
        "ruta": ruta_csv.to_string_lossy().to_string()
    });

    // Exportamos el grupo con una sesion activa
    let resultado = operacion_social(
        "exportar_resumen_grupo".into(),
        datos_csv.clone(),
        app.state(),
        app.state(),
        app.state(),
    )
    .await
    .unwrap();

    assert_eq!(resultado["ruta"].as_str(), ruta_csv.to_str());

    let contenido = std::fs::read_to_string(&ruta_csv).unwrap();

    assert!(contenido.contains("Grupo de prueba"));
    assert!(contenido.contains("balance"));

    // No deberiamos poder reemplazar el archivo anterior
    assert!(
        operacion_social(
            "exportar_resumen_grupo".into(),
            datos_csv.clone(),
            app.state(),
            app.state(),
            app.state(),
        )
        .await
        .is_err()
    );

    assert_eq!(std::fs::read_to_string(&ruta_csv).unwrap(), contenido);

    std::fs::remove_file(&ruta_csv).unwrap();

    // El servidor rechaza al usuario que no tiene acceso al grupo
    modo.store(404, Ordering::SeqCst);

    assert!(
        operacion_social(
            "exportar_resumen_grupo".into(),
            datos_csv.clone(),
            app.state(),
            app.state(),
            app.state(),
        )
        .await
        .is_err()
    );

    assert!(!ruta_csv.exists());

    // Tampoco exportamos si la sesion esta vencida
    modo.store(401, Ordering::SeqCst);

    let error = operacion_social(
        "exportar_resumen_grupo".into(),
        datos_csv,
        app.state(),
        app.state(),
        app.state(),
    )
    .await
    .unwrap_err();

    assert_eq!(error.campo, "sesion");
    assert!(!ruta_csv.exists());

    modo.store(401, Ordering::SeqCst);
    assert!(
        operacion_social(
            "listar_grupos".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .is_err()
    );
    assert!(
        operacion_social(
            "registrar_gasto".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .is_err()
    );
    for item in repo.listar_cola_gastos().unwrap() {
        repo.clone().eliminar_de_cola(&item.clave).unwrap();
    }
    modo.store(400, Ordering::SeqCst);
    assert!(
        operacion_social(
            "registrar_gasto".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .is_err()
    );
    assert_eq!(repo.listar_cola_gastos().unwrap()[0].estado, "rechazado");
    modo.store(500, Ordering::SeqCst);
    assert_eq!(
        operacion_social(
            "registrar_gasto".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .unwrap()["pendiente"],
        true
    );
    assert_eq!(
        operacion_social(
            "registrar_gasto".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .unwrap()["pendiente"],
        true
    );
    for item in repo.listar_cola_gastos().unwrap() {
        repo.clone().eliminar_de_cola(&item.clave).unwrap();
    }
    modo.store(204, Ordering::SeqCst);
    assert_eq!(
        operacion_social(
            "eliminar_amistad".into(),
            datos.clone(),
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .unwrap(),
        Value::Null
    );
    modo.store(200, Ordering::SeqCst);
    let ping = app.state::<PingState>();
    let estado = app.state::<AppState>();
    let http = ClienteSocialHttp {
        cliente: &ping.http_client,
        base: &estado.server_url,
        token: "token",
    };
    assert_eq!(
        http.obtener_cambios(0).await.unwrap().estado,
        StatusCode::OK
    );
    assert_eq!(
        http.enviar_gasto(id, "clave", &datos).await.unwrap().estado,
        StatusCode::OK
    );
    servidor.abort();
    let _ = servidor.await;
    assert_eq!(
        operacion_social(
            "registrar_gasto".into(),
            datos,
            app.state(),
            app.state(),
            app.state()
        )
        .await
        .unwrap()["pendiente"],
        true
    );
    drop(app);
    let _ = std::fs::remove_file(ruta);
}

// Comprueba que ping_servidor consulte la URL configurada en AppState
#[tokio::test]
async fn ping_servidor_usa_url_configurada_en_app_state() {
    use crate::sqlite_repo::RepositorioSqlite;
    use axum::{Json, Router, routing::get};
    use tauri::Manager;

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

    let resultado = crate::comandos::sistema::ping_servidor(app.state(), app.state())
        .await
        .expect("El servidor de prueba debe responder al ping");
    assert_eq!(resultado.estado, "ok");
    assert_eq!(resultado.version, "0.1.0");

    servidor.abort();
    let _ = servidor.await;
    drop(app);
    let _ = std::fs::remove_file(ruta);
}

// Verifica que un servidor inaccesible devuelva mensaje claro sin afectar operaciones locales
#[tokio::test]
async fn ping_servidor_inaccesible_devuelve_mensaje_claro_y_mantiene_operaciones_locales() {
    use crate::sqlite_repo::RepositorioSqlite;
    use tauri::Manager;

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

    let error = crate::comandos::sistema::ping_servidor(app.state(), app.state())
        .await
        .err()
        .expect("Un servidor apagado debe devolver error");
    assert!(error.contains("servidor"));
    assert!(error.contains("sin conexión"));
    assert!(!error.contains("reqwest"));
    assert!(!error.contains("127.0.0.1"));

    let estado = app.state::<AppState>();
    let mut repo_local = estado.repo.lock().unwrap();
    let cuenta = crate::domain::ejecutar_crear_cuenta(
        &mut *repo_local,
        "Efectivo",
        "efectivo",
        "USD",
        "50.00",
        "test",
    )
    .expect("Las cuentas locales deben crearse sin servidor");
    assert_eq!(cuenta.nombre(), "Efectivo");
    let resumen = crate::domain::ejecutar_listar_cuentas(&*repo_local)
        .expect("Las cuentas locales deben listarse sin servidor");
    assert_eq!(resumen.cuentas.len(), 1);
    drop(repo_local);

    drop(app);
    let _ = std::fs::remove_file(ruta);
}
