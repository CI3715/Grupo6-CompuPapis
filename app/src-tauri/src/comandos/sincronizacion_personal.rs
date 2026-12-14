//! Comandos IPC para configuración y ejecución de sincronización personal entre dispositivos.

use crate::domain::ErrorDominio;
use crate::{AppState, respaldo, sincronizacion_personal};
use tauri::State;

#[tauri::command]
pub fn obtener_config_sync_personal(
    state: State<'_, AppState>,
) -> Result<sincronizacion_personal::EstadoConfigSyncPersonal, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo_id = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    let secretos = sincronizacion_personal::AlmacenSecretosSo::nuevo(&dispositivo_id);
    sincronizacion_personal::obtener_estado_config_sync(&*repo, &secretos)
}

#[tauri::command]
pub fn guardar_config_sync_personal(
    state: State<'_, AppState>,
    tipo: sincronizacion_personal::TipoDestinoSync,
    destino: String,
    rama: Option<String>,
    usuario_git: Option<String>,
    frase: Option<String>,
    credencial_git: Option<String>,
) -> Result<sincronizacion_personal::EstadoConfigSyncPersonal, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo_id = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    let secretos = sincronizacion_personal::AlmacenSecretosSo::nuevo(&dispositivo_id);
    let config = sincronizacion_personal::ConfigSyncPersonal {
        tipo,
        destino,
        rama,
        usuario_git,
    };
    sincronizacion_personal::guardar_configuracion_sync(
        &*repo,
        &secretos,
        &config,
        frase.as_deref(),
        credencial_git.as_deref(),
    )
}

#[tauri::command]
pub fn limpiar_config_sync_personal(state: State<'_, AppState>) -> Result<(), ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo_id = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    let secretos = sincronizacion_personal::AlmacenSecretosSo::nuevo(&dispositivo_id);
    sincronizacion_personal::limpiar_configuracion_sync(&*repo, &secretos)
}

#[tauri::command]
pub async fn sincronizar_personal_ahora(
    state: State<'_, AppState>,
) -> Result<sincronizacion_personal::InformeSyncPersonal, ErrorDominio> {
    let guardia =
        state.cambio_libro.clone().try_lock_owned().map_err(|_| {
            ErrorDominio::nuevo("general", "Ya hay otra operacion del libro en curso.")
        })?;
    let mut repo_clon = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
        .clone();
    let app_dir = repo_clon.directorio_libro();
    let dispositivo_id = repo_clon
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    tokio::task::spawn_blocking(move || {
        let _guardia = guardia;
        let secretos = sincronizacion_personal::AlmacenSecretosSo::nuevo(&dispositivo_id);
        sincronizacion_personal::sincronizar_con_destino_configurado(
            &mut repo_clon,
            &secretos,
            &app_dir,
            respaldo::ParametrosKdf::estandar(),
        )
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("sincronizacion", "Error interno al sincronizar."))?
}
