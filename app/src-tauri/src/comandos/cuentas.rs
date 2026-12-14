//! Comandos IPC para cuentas, movimientos, correcciones y consultas de gastos.

use crate::domain::{
    self, Cuenta, DetalleCuenta, ErrorDominio, RegistrarMovimiento, ResumenCuentas,
    ejecutar_corregir_movimiento_con_puertos, ejecutar_crear_cuenta_con_puertos,
    ejecutar_listar_cuentas, ejecutar_obtener_detalle_cuenta,
};
use crate::{AppState, GeneradorUuid, RelojSistema};
use tauri::State;

#[tauri::command]
pub fn evaluar_movimiento(
    state: State<'_, AppState>,
    cuenta_id: String,
    tipo: String,
    monto: String,
) -> Result<domain::EvaluacionMovimiento, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    domain::evaluar_movimiento(&*repo, &cuenta_id, &tipo, &monto)
}

#[tauri::command(async)]
pub fn listar_cuentas(state: State<'_, AppState>) -> Result<ResumenCuentas, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    ejecutar_listar_cuentas(&*repo)
}

#[tauri::command]
pub fn crear_cuenta(
    state: State<'_, AppState>,
    nombre: String,
    tipo: String,
    moneda: String,
    saldo_inicial: String,
) -> Result<Cuenta, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    ejecutar_crear_cuenta_con_puertos(
        &mut *repo,
        &nombre,
        &tipo,
        &moneda,
        &saldo_inicial,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command(async)]
pub fn obtener_detalle_cuenta(
    state: State<'_, AppState>,
    cuenta_id: String,
) -> Result<DetalleCuenta, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    ejecutar_obtener_detalle_cuenta(&*repo, &cuenta_id)
}

#[tauri::command(async)]
pub fn consultar_movimientos(
    state: State<'_, AppState>,
    filtro: Option<domain::FiltroMovimientos>,
) -> Result<domain::ResultadoMovimientos, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro local."))?;

    let filtro = filtro.unwrap_or_default();

    cuentas_claras_aplicacion::consultas_movimientos::consultar_movimientos_locales(&*repo, &filtro)
}

#[tauri::command]
pub fn consultar_datos_gastos(
    state: State<'_, AppState>,
    filtro: Option<domain::FiltroGastos>,
) -> Result<domain::DatosConsultaGastos, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro local."))?;

    let filtro = filtro.unwrap_or_default();

    cuentas_claras_aplicacion::consultas_gastos::consultar_datos_gastos_locales(&*repo, &filtro)
}

#[tauri::command]
pub fn consultar_valoracion_gasto(
    state: State<'_, AppState>,
    movimiento_id: String,
    moneda_base: Option<String>,
) -> Result<Option<domain::TasaAplicadaGasto>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo acceder al libro local."))?;

    cuentas_claras_aplicacion::valoraciones_gastos::consultar_valoracion_gasto(
        &*repo,
        &movimiento_id,
        moneda_base.as_deref(),
    )
}

// El registro consulta y proyecta SQLite; ejecutarlo fuera del hilo principal
// mantiene la ventana disponible mientras se completa la operación.
#[tauri::command(async)]
pub fn registrar_movimiento(
    state: State<'_, AppState>,
    cuenta_id: String,
    tipo: String,
    monto: String,
    fecha: String,
    categoria: String,
    nota: Option<String>,
) -> Result<cuentas_claras_aplicacion::avisos_presupuesto::ResultadoRegistroMovimiento, ErrorDominio>
{
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::avisos_presupuesto::registrar_movimiento_con_avisos(
        &mut *repo,
        RegistrarMovimiento {
            cuenta_id: &cuenta_id,
            tipo_str: &tipo,
            monto_str: &monto,
            fecha_str: &fecha,
            categoria_str: &categoria,
            nota_opt: nota,
            dispositivo_id: &dispositivo,
        },
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command(async)]
pub fn corregir_movimiento(
    state: State<'_, AppState>,
    cuenta_id: String,
    movimiento_id: String,
    monto_correcto: String,
) -> Result<DetalleCuenta, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    ejecutar_corregir_movimiento_con_puertos(
        &mut *repo,
        &cuenta_id,
        &movimiento_id,
        &monto_correcto,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}
