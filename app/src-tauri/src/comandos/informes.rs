//! Comandos IPC para informes financieros, gráficas y comparación entre períodos.

use crate::domain::{self, ErrorDominio};
use crate::{AppState, RelojSistema};
use tauri::State;

/// Consulta el informe jerárquico de gastos por categoría para un rango y cuenta opcional.
#[tauri::command(async)]
pub fn consultar_informe_gastos_por_categoria(
    state: State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
    cuenta_id: Option<String>,
) -> Result<domain::InformeGastosPorCategoria, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::informe_gastos::consultar_informe_gastos_por_categoria(
        &*repo,
        desde.as_deref(),
        hasta.as_deref(),
        cuenta_id.as_deref(),
        &RelojSistema,
    )
}

#[tauri::command(async)]
pub fn consultar_informe_gastos(
    state: State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
    cuenta_id: Option<String>,
) -> Result<serde_json::Value, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::datos_graficas::consultar_grafica_gastos(
        &*repo,
        desde.as_deref(),
        hasta.as_deref(),
        cuenta_id.as_deref(),
        chrono::Utc::now().date_naive(),
    )
}

#[tauri::command(async)]
pub fn consultar_informe_patrimonio(
    state: State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
    cuenta_id: Option<String>,
) -> Result<serde_json::Value, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::datos_graficas::consultar_grafica_patrimonio(
        &*repo,
        desde.as_deref(),
        hasta.as_deref(),
        cuenta_id.as_deref(),
        chrono::Utc::now().date_naive(),
    )
}

#[tauri::command(async)]
pub fn consultar_informe_evolucion(
    state: State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
    cuenta_id: Option<String>,
) -> Result<serde_json::Value, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::datos_graficas::consultar_grafica_evolucion(
        &*repo,
        desde.as_deref(),
        hasta.as_deref(),
        cuenta_id.as_deref(),
        chrono::Utc::now().date_naive(),
    )
}

#[tauri::command]
pub async fn consultar_comparacion_periodos(
    state: State<'_, AppState>,
    desde1: String,
    hasta1: String,
    desde2: String,
    hasta2: String,
    cuenta_id: Option<String>,
) -> Result<domain::DatosComparacion, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro."))?
        .clone();

    let hoy = domain::Reloj::ahora(&RelojSistema).date_naive();

    tokio::task::spawn_blocking(move || {
        cuentas_claras_aplicacion::comparacion_periodos::consultar_comparacion_periodos(
            &repo,
            &desde1,
            &hasta1,
            &desde2,
            &hasta2,
            cuenta_id.as_deref(),
            hoy,
        )
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron comparar los periodos."))?
}
