//! Comandos IPC para presupuestos mensuales y seguimiento de avance.

use crate::domain::{self, ErrorDominio};
use crate::{AppState, GeneradorUuid, RelojSistema};
use tauri::State;

#[tauri::command]
pub fn listar_presupuestos(
    state: State<'_, AppState>,
    mes: Option<String>,
) -> Result<Vec<domain::PresupuestoMensual>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro local."))?;

    cuentas_claras_aplicacion::consultas_presupuestos::listar_presupuestos_mes(
        &*repo,
        mes.as_deref(),
        &RelojSistema,
    )
}

#[tauri::command]
pub fn consultar_historial_presupuestos(
    state: State<'_, AppState>,
    categoria_id: Option<String>,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<Vec<domain::CambioPresupuesto>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro local."))?;

    cuentas_claras_aplicacion::consultas_presupuestos::consultar_historial_presupuestos(
        &*repo,
        categoria_id.as_deref(),
        desde.as_deref(),
        hasta.as_deref(),
    )
}

/// Define un presupuesto mensual para una categoría de gasto activa.
#[tauri::command]
pub fn definir_presupuesto(
    state: State<'_, AppState>,
    categoria_id: String,
    monto: String,
    moneda: String,
    umbral_aviso: Option<u8>,
) -> Result<domain::PresupuestoMensual, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::presupuestos::definir_presupuesto(
        &mut *repo,
        &categoria_id,
        &monto,
        &moneda,
        umbral_aviso,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

/// Actualiza el monto o umbral de un presupuesto vigente desde el mes actual.
#[tauri::command]
pub fn cambiar_presupuesto(
    state: State<'_, AppState>,
    categoria_id: String,
    monto: String,
    moneda: String,
    umbral_aviso: Option<u8>,
) -> Result<domain::PresupuestoMensual, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::presupuestos::cambiar_presupuesto(
        &mut *repo,
        &categoria_id,
        &monto,
        &moneda,
        umbral_aviso,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

/// Retira la vigencia de un presupuesto desde el mes actual sin borrar historial.
#[tauri::command]
pub fn quitar_presupuesto(
    state: State<'_, AppState>,
    categoria_id: String,
) -> Result<(), ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::presupuestos::quitar_presupuesto(
        &mut *repo,
        &categoria_id,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

/// Consulta el resumen mensual de gastos de una categoría en la moneda base.
#[tauri::command(async)]
pub fn consultar_gasto_mensual_categoria(
    state: State<'_, AppState>,
    categoria_id: String,
    mes: Option<String>,
) -> Result<domain::ResumenGastoMensual, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::gasto_mensual::consultar_gasto_mensual_categoria(
        &*repo,
        &categoria_id,
        mes.as_deref(),
        &RelojSistema,
    )
}

/// Consulta el avance mensual de los presupuestos vigentes frente al gasto real.
#[tauri::command(async)]
pub fn consultar_avance_presupuestos(
    state: State<'_, AppState>,
    mes: Option<String>,
) -> Result<Vec<cuentas_claras_aplicacion::gasto_mensual::AvancePresupuestoMensual>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::gasto_mensual::consultar_avance_presupuestos_mes(
        &*repo,
        mes.as_deref(),
        &RelojSistema,
    )
}
