// Arranque del servidor HTTP de Cuentas Claras y composición de rutas

pub mod aplicacion;
pub mod dominio;
pub mod infraestructura;

pub use aplicacion::{auth, gastos, grupos, sincronizacion, social};
pub use dominio::division;
pub use infraestructura::postgres::{
    self as db, amistades as amistades_db, gastos as gastos_db, montos as montos_db,
    sincronizacion as sincronizacion_db, usuarios as usuarios_db,
};

pub use gastos::*;
pub use infraestructura::http::gastos::*;
pub use infraestructura::http::sincronizacion::obtener_cambios_http;
pub use sincronizacion::*;
pub use sincronizacion_db::emitir_eventos_gasto;

use axum::{Json, Router, routing::get};
use serde::Serialize;

#[derive(Serialize)]
struct PingResponse {
    estado: &'static str,
    mensaje: &'static str,
    version: &'static str,
    timestamp: String,
}

async fn ping() -> Json<PingResponse> {
    Json(PingResponse {
        estado: "ok",
        mensaje: "Servidor Cuentas Claras activo",
        version: "0.1.0",
        timestamp: chrono::Utc::now().to_rfc3339(),
    })
}

pub fn construir_app(estado: auth::State) -> Router {
    Router::new()
        .route("/ping", get(ping))
        .route("/cambios", get(obtener_cambios_http))
        .with_state(estado.clone())
        .merge(grupos::routes(estado.clone()))
        .merge(social::routes(estado.clone()))
        .merge(auth::routes(estado))
}

fn cargar_entorno() {
    if dotenvy::dotenv().is_err() {
        let ruta_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
        let _ = dotenvy::from_path(ruta_manifest);
    }
}

// Construye la dirección host:puerto desde variables opcionales o devuelve error si el puerto es inválido
pub(crate) fn resolver_direccion_servidor(
    host: Option<&str>,
    port: Option<&str>,
) -> Result<String, String> {
    let host_final = match host.map(str::trim) {
        Some(valor) if !valor.is_empty() => valor,
        _ => "0.0.0.0",
    };

    let puerto_final: u16 = match port.map(str::trim) {
        Some(valor) if !valor.is_empty() => valor.parse::<u16>().map_err(|_| {
            format!("PORT inválido: '{valor}'. Debe ser un número entero entre 0 y 65535")
        })?,
        _ => 8000,
    };

    Ok(format!("{host_final}:{puerto_final}"))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    cargar_entorno();

    let database_url = std::env::var("DATABASE_URL").map_err(|_| "Falta DATABASE_URL")?;
    let secret = std::env::var("JWT_SECRET").map_err(|_| "Falta JWT_SECRET")?;
    if secret.len() < 32 {
        return Err("JWT_SECRET debe tener al menos 32 bytes".into());
    }

    let pool = db::conectar_y_migrar(&database_url).await?;

    let modo_demostracion = std::env::var("TOKEN_DEMO_1_MINUTO").as_deref() == Ok("1");
    let estado = auth::State::new(pool, secret).con_modo_demostracion(modo_demostracion);
    let app = construir_app(estado);

    let host = std::env::var("HOST").ok();
    let port = std::env::var("PORT").ok();
    let direccion = resolver_direccion_servidor(host.as_deref(), port.as_deref())?;

    let listener = tokio::net::TcpListener::bind(&direccion).await?;
    println!("Servidor activo en http://{direccion}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod pruebas;
