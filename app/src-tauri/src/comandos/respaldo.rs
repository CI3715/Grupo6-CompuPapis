//! Comandos IPC para copias de seguridad cifradas/claras y resolución de conflictos.

use crate::domain::{self, ErrorDominio};
use crate::{AppState, respaldo, sincronizacion_personal};
use tauri::State;

/// Construye la ruta sugerida para guardar una copia de seguridad.
pub(crate) fn ruta_respaldo_sugerida_con_estado(
    state: &AppState,
    cifrado: bool,
) -> Result<String, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo abrir el libro."))?;

    let fecha = chrono::Utc::now().format("%Y%m%d-%H%M%SZ");
    let ext = if cifrado { "ccbackup" } else { "ndjson" };

    let ruta = repo
        .directorio_libro()
        .join("respaldos")
        .join(format!("cuentas-claras-{fecha}.{ext}"));

    Ok(ruta.to_string_lossy().to_string())
}

#[tauri::command]
pub fn ruta_respaldo_sugerida(
    state: State<'_, AppState>,
    cifrado: bool,
) -> Result<String, ErrorDominio> {
    ruta_respaldo_sugerida_con_estado(&state, cifrado)
}

/// Valida la ruta y exporta el libro local a disco con su advertencia.
pub(crate) async fn exportar_copia_seguridad_con_estado(
    state: &AppState,
    ruta: String,
    cifrado: bool,
    frase: Option<String>,
    confirmacion: Option<String>,
) -> Result<respaldo::ResumenExportacion, ErrorDominio> {
    if ruta.trim().is_empty() {
        return Err(ErrorDominio::nuevo(
            "ruta",
            "Indica la ruta donde guardar el archivo de copia de seguridad.",
        ));
    }
    let guardia =
        state.cambio_libro.clone().try_lock_owned().map_err(|_| {
            ErrorDominio::nuevo("general", "Ya hay otra operacion del libro en curso.")
        })?;
    let repo_clon = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
        .clone();
    tokio::task::spawn_blocking(move || {
        let _guardia = guardia;
        respaldo::exportar_a_archivo(
            &repo_clon,
            std::path::Path::new(ruta.trim()),
            cifrado,
            frase.as_deref(),
            confirmacion.as_deref(),
        )
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("exportacion", "Error interno al exportar la copia."))?
}

/// Exporta el libro local a disco devolviendo el resumen con su advertencia.
#[tauri::command]
pub async fn exportar_copia_seguridad(
    state: State<'_, AppState>,
    ruta: String,
    cifrado: bool,
    frase: Option<String>,
    confirmacion: Option<String>,
) -> Result<respaldo::ResumenExportacion, ErrorDominio> {
    exportar_copia_seguridad_con_estado(&state, ruta, cifrado, frase, confirmacion).await
}

/// Indica si el archivo de respaldo en disco tiene formato cifrado.
#[tauri::command]
pub fn verificar_archivo_cifrado(ruta: String) -> Result<bool, ErrorDominio> {
    if ruta.trim().is_empty() {
        return Err(ErrorDominio::nuevo(
            "ruta",
            "Indica la ruta del archivo de copia de seguridad a verificar.",
        ));
    }
    let bytes = std::fs::read(ruta.trim()).map_err(|_| {
        ErrorDominio::nuevo(
            "ruta",
            "No se pudo abrir el archivo indicado. Verifica que exista.",
        )
    })?;
    Ok(respaldo::es_archivo_cifrado(&bytes))
}

/// Valida la ruta e importa una copia de seguridad al libro local.
pub(crate) async fn importar_copia_seguridad_con_estado(
    state: &AppState,
    ruta: String,
    frase: Option<String>,
) -> Result<domain::ResultadoFusion, ErrorDominio> {
    if ruta.trim().is_empty() {
        return Err(ErrorDominio::nuevo(
            "ruta",
            "Indica la ruta del archivo de copia de seguridad a importar.",
        ));
    }
    let guardia =
        state.cambio_libro.clone().try_lock_owned().map_err(|_| {
            ErrorDominio::nuevo("general", "Ya hay otra operacion del libro en curso.")
        })?;
    let mut repo_clon = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
        .clone();
    tokio::task::spawn_blocking(move || {
        let _guardia = guardia;
        respaldo::importar_desde_archivo(
            &mut repo_clon,
            std::path::Path::new(ruta.trim()),
            frase.as_deref(),
        )
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("importacion", "Error interno al importar la copia."))?
}

#[tauri::command]
pub async fn importar_copia_seguridad(
    state: State<'_, AppState>,
    ruta: String,
    frase: Option<String>,
) -> Result<domain::ResultadoFusion, ErrorDominio> {
    importar_copia_seguridad_con_estado(&state, ruta, frase).await
}

/// Registra la decisión del usuario sobre un gasto de grupo en conflicto. Agrega un evento
/// nuevo al libro; no modifica ni borra ningún evento existente.
pub(crate) fn resolver_conflicto_gasto_grupo_con_estado(
    state: &AppState,
    evento_id: &str,
    cuenta_id: &str,
) -> Result<(), ErrorDominio> {
    if evento_id.trim().is_empty() || cuenta_id.trim().is_empty() {
        return Err(ErrorDominio::nuevo(
            "general",
            "Indica el conflicto y la cuenta que quieres conservar.",
        ));
    }
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    repo.resolver_conflicto_gasto_grupo(evento_id.trim(), cuenta_id.trim())
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub fn resolver_conflicto_gasto_grupo(
    state: State<'_, AppState>,
    evento_id: String,
    cuenta_id: String,
) -> Result<(), ErrorDominio> {
    resolver_conflicto_gasto_grupo_con_estado(&state, &evento_id, &cuenta_id)
}

#[tauri::command]
pub fn consultar_conflictos_sync(
    state: State<'_, AppState>,
    solo_pendientes: Option<bool>,
) -> Result<Vec<domain::EventoRechazado>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    sincronizacion_personal::consultar_conflictos_sync(&*repo, solo_pendientes.unwrap_or(true))
}
