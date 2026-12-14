//! Comandos IPC para monedas, moneda base, tasas de cambio y consulta de patrimonio.

use crate::domain::{
    self, ErrorDominio, Moneda, TasaCambio, ejecutar_listar_monedas, ejecutar_obtener_moneda_base,
};
use crate::{AppState, GeneradorUuid, RelojSistema, tasas_monedas};
use tauri::State;

#[tauri::command]
pub fn listar_monedas(state: State<'_, AppState>) -> Result<Vec<Moneda>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    ejecutar_listar_monedas(&*repo)
}

#[tauri::command]
pub fn crear_moneda(
    state: State<'_, AppState>,
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: String,
) -> Result<Moneda, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    tasas_monedas::ejecutar_crear_moneda(
        &mut *repo,
        &codigo,
        &nombre,
        &simbolo,
        decimales
            .parse::<u32>()
            .map_err(|_| ErrorDominio::nuevo("decimales", "Indica un entero de 0 a 8."))?,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn registrar_tasa(
    state: State<'_, AppState>,
    origen: Option<String>,
    destino: Option<String>,
    valor: Option<String>,
    fecha: Option<String>,
    fuente: Option<String>,
    vigente_desde: Option<String>,
    vigente_hasta: Option<String>,
) -> Result<TasaCambio, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    tasas_monedas::registrar_tasa_desde_entrada(
        &mut *repo,
        tasas_monedas::EntradaTasa {
            origen,
            destino,
            valor,
            fecha,
            fuente,
            vigente_desde,
            vigente_hasta,
        },
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
pub fn listar_tasas(state: State<'_, AppState>) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    domain::ejecutar_listar_tasas(&*repo)
}

#[tauri::command]
pub fn consultar_grafica_tasas(
    state: State<'_, AppState>,
    origen: String,
    destino: String,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<cuentas_claras_aplicacion::historial_graficas::GraficaHistorialTasas, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar las tasas."))?;

    cuentas_claras_aplicacion::historial_graficas::consultar_grafica_tasas(
        &*repo,
        &origen,
        &destino,
        desde.as_deref(),
        hasta.as_deref(),
    )
}

#[tauri::command]
pub fn consultar_patrimonio(
    state: State<'_, AppState>,
    fecha: Option<String>,
) -> Result<domain::Patrimonio, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    domain::ejecutar_consultar_patrimonio(
        &*repo,
        fecha.as_deref(),
        chrono::Utc::now().date_naive(),
    )
}

#[tauri::command]
pub fn historial_tasas(
    state: State<'_, AppState>,
    origen: String,
    destino: String,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    tasas_monedas::ejecutar_historial_tasas(&*repo, &origen, &destino)
}

#[tauri::command]
pub fn eliminar_tasa(state: State<'_, AppState>, tasa_id: String) -> Result<(), ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    tasas_monedas::ejecutar_eliminar_tasa(
        &mut *repo,
        &tasa_id,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
pub fn obtener_moneda_base(state: State<'_, AppState>) -> Result<String, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    ejecutar_obtener_moneda_base(&*repo)
}

#[tauri::command]
pub fn cambiar_moneda_base(
    state: State<'_, AppState>,
    codigo: String,
) -> Result<String, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    tasas_monedas::ejecutar_cambiar_moneda_base(
        &mut *repo,
        &codigo,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}
