//! Comandos de sistema: conectividad con el servidor, fecha UTC y diagnóstico del libro.

use crate::diagnostico_libro;
use crate::domain::{ErrorDominio, RepositorioEventos};
use crate::{AppState, PingState, infraestructura};
use tauri::State;

// Red explícita y separada del libro financiero local.
#[derive(serde::Deserialize)]
struct PingResponse {
    estado: String,
    mensaje: String,
    version: String,
    timestamp: String,
}

#[derive(serde::Serialize)]
pub struct PingResult {
    pub estado: String,
    pub mensaje: String,
    pub version: String,
    pub timestamp: String,
    pub latencia_ms: u128,
}

/// Traduce errores de conexión o espera de ping a mensajes claros en español.
fn mensaje_error_ping(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "El servidor tardó demasiado en responder; puede estar iniciándose. Tus cuentas locales siguen disponibles sin conexión."
            .to_string()
    } else {
        "No se pudo conectar con el servidor; puede estar iniciándose o no disponible. Tus cuentas locales siguen disponibles sin conexión."
            .to_string()
    }
}

/// Consulta el estado del servidor configurado sin bloquear las operaciones locales.
#[tauri::command]
pub async fn ping_servidor(
    state: State<'_, PingState>,
    app: State<'_, AppState>,
) -> Result<PingResult, String> {
    let inicio = std::time::Instant::now();
    let ping = state
        .http_client
        .get(format!("{}/ping", app.server_url))
        .timeout(infraestructura::config_servidor::TIMEOUT_PETICION_HTTP)
        .send()
        .await
        .map_err(|err| mensaje_error_ping(&err))?
        .error_for_status()
        .map_err(|_| "El servidor respondió con un error.".to_string())?
        .json::<PingResponse>()
        .await
        .map_err(|_| "No se pudo leer la respuesta del servidor.".to_string())?;
    Ok(PingResult {
        estado: ping.estado,
        mensaje: ping.mensaje,
        version: ping.version,
        timestamp: ping.timestamp,
        latencia_ms: inicio.elapsed().as_millis(),
    })
}

#[tauri::command]
pub fn fecha_local_actual() -> String {
    chrono::Utc::now().date_naive().to_string()
}

#[tauri::command]
pub async fn diagnosticar_libro(
    state: State<'_, AppState>,
) -> Result<diagnostico_libro::DiagnosticoLibro, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro."))?
        .clone();
    tokio::task::spawn_blocking(move || {
        let eventos = repo.obtener_eventos().map_err(|_| {
            ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudieron leer los eventos del libro.",
            )
        })?;
        Ok(diagnostico_libro::diagnosticar(&eventos))
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo completar el diagnóstico."))?
}
