#[path = "infraestructura/autenticacion.rs"]
mod autenticacion;
// Agrupa módulos de infraestructura sin crear un archivo mod.rs adicional
pub mod infraestructura {
    pub mod config_servidor;
}
mod diagnostico_libro;
mod exportar_informes_csv;
mod exportar_resumen_grupo;
pub mod respaldo;
pub mod sincronizacion;
pub mod sincronizacion_personal;
#[path = "infraestructura/social.rs"]
mod social;
use crate::domain::RegistrarMovimiento;
pub mod domain;
#[path = "infraestructura/sqlite_repo.rs"]
pub mod sqlite_repo;
pub mod tasas_monedas;

#[cfg(test)]
#[path = "pruebas/soporte/memoria_pruebas.rs"]
mod memoria_pruebas;
#[cfg(test)]
#[path = "pruebas/respaldo_y_sincronizacion/mod.rs"]
mod pruebas_respaldo_y_sincronizacion;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/categorias_jerarquicas.rs"]
mod pruebas_categorias_jerarquicas;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/pruebas_bd9.rs"]
mod pruebas_bd9;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/pruebas_bd10.rs"]
mod pruebas_bd10;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/presupuestos.rs"]
mod pruebas_presupuestos;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/gasto_mensual.rs"]
mod pruebas_gasto_mensual;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/informe_y_avisos.rs"]
mod pruebas_informe_y_avisos;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/entrega9_cierre.rs"]
mod pruebas_entrega9_cierre;
#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/sugerencias_y_grupos.rs"]
mod pruebas_sugerencias_y_grupos;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/pruebas_movimientos.rs"]
mod pruebas_movimientos;

#[cfg(test)]
#[path = "pruebas/cuentas_y_movimientos/pruebas_integracion.rs"]
mod pruebas_integracion;

#[cfg(test)]
#[path = "pruebas/monedas_y_patrimonio/pruebas_patrimonio.rs"]
mod pruebas_patrimonio;

// Registra el módulo de pruebas de tasas y monedas para cargo test
#[cfg(test)]
#[path = "pruebas/sincronizacion_grupal/pruebas_sincronizacion.rs"]
mod pruebas_sincronizacion;
#[cfg(test)]
#[path = "pruebas/monedas_y_patrimonio/pruebas_tasas_cambio.rs"]
mod pruebas_tasas_cambio;
#[cfg(test)]
#[path = "pruebas/monedas_y_patrimonio/pruebas_tasas_monedas.rs"]
mod pruebas_tasas_monedas;

// Importa los tipos y casos de uso del dominio, incluyendo consulta de patrimonio
use domain::{
    Categoria, Cuenta, DetalleCuenta, ErrorDominio, Moneda, ResumenCuentas, TasaCambio,
    ejecutar_corregir_movimiento_con_puertos, ejecutar_crear_categoria_con_puertos,
    ejecutar_crear_cuenta_con_puertos, ejecutar_listar_categorias, ejecutar_listar_cuentas,
    ejecutar_listar_monedas, ejecutar_obtener_detalle_cuenta, ejecutar_obtener_moneda_base,
};

use sqlite_repo::RepositorioSqlite;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

pub struct PingState {
    pub http_client: reqwest::Client,
}

pub struct AppState {
    pub repo: Mutex<RepositorioSqlite>,
    pub server_url: String,
    pub ruta_token_fallback: PathBuf,
    pub app_dir: PathBuf,
    pub dispositivo_id: String,
    pub cambio_libro: std::sync::Arc<tokio::sync::Mutex<()>>,
}

// Obtiene la fecha y hora UTC del sistema
struct RelojSistema;

impl tasas_monedas::Reloj for RelojSistema {
    // Retorna el instante actual en UTC consultando el reloj del sistema
    fn ahora(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }
}

// Adaptador real que genera identificadores únicos
struct GeneradorUuid;

impl tasas_monedas::GeneradorId for GeneradorUuid {
    // Genera un identificador único
    fn nuevo_id(&self) -> String {
        let id = uuid::Uuid::new_v4();
        id.to_string()
    }
}

// Red explícita y separada del libro financiero local.
#[derive(serde::Deserialize)]
struct PingResponse {
    estado: String,
    mensaje: String,
    version: String,
    timestamp: String,
}

#[derive(serde::Serialize)]
struct PingResult {
    estado: String,
    mensaje: String,
    version: String,
    timestamp: String,
    latencia_ms: u128,
}

// Traduce errores de conexión o espera de ping a mensajes claros en español
fn mensaje_error_ping(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "El servidor tardó demasiado en responder; puede estar iniciándose. Tus cuentas locales siguen disponibles sin conexión."
            .to_string()
    } else {
        "No se pudo conectar con el servidor; puede estar iniciándose o no disponible. Tus cuentas locales siguen disponibles sin conexión."
            .to_string()
    }
}

// Consulta el estado del servidor configurado sin bloquear las operaciones locales
#[tauri::command]
async fn ping_servidor(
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
fn fecha_local_actual() -> String {
    chrono::Utc::now().date_naive().to_string()
}

#[tauri::command]
fn evaluar_movimiento(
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

#[tauri::command]
fn listar_monedas(state: State<'_, AppState>) -> Result<Vec<Moneda>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    ejecutar_listar_monedas(&*repo)
}

#[tauri::command]
fn crear_moneda(
    state: State<'_, AppState>,
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: String,
) -> Result<Moneda, ErrorDominio> {
    let mut repo = match state.repo.lock() {
        Ok(r) => r,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "Error de acceso al almacenamiento.",
            ));
        }
    };

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    let moneda = tasas_monedas::ejecutar_crear_moneda(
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
    )?;

    Ok(moneda)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn registrar_tasa(
    state: State<'_, AppState>,
    origen: Option<String>,
    destino: Option<String>,
    valor: Option<String>,
    fecha: Option<String>,
    fuente: Option<String>,
    vigente_desde: Option<String>,
    vigente_hasta: Option<String>,
) -> Result<TasaCambio, ErrorDominio> {
    let mut repo = match state.repo.lock() {
        Ok(r) => r,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar los datos.",
            ));
        }
    };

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
fn listar_tasas(state: State<'_, AppState>) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    domain::ejecutar_listar_tasas(&*repo)
}

#[tauri::command]
fn consultar_grafica_tasas(
    state: State<'_, AppState>,
    origen: String,
    destino: String,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<cuentas_claras_aplicacion::historial_graficas::GraficaHistorialTasas, ErrorDominio> {
    let repo = match state.repo.lock() {
        Ok(r) => r,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las tasas.",
            ));
        }
    };

    cuentas_claras_aplicacion::historial_graficas::consultar_grafica_tasas(
        &*repo,
        &origen,
        &destino,
        desde.as_deref(),
        hasta.as_deref(),
    )
}

#[tauri::command]
fn consultar_patrimonio(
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
fn historial_tasas(
    state: State<'_, AppState>,
    origen: String,
    destino: String,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let repo = match state.repo.lock() {
        Ok(r) => r,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar los datos.",
            ));
        }
    };

    let resp = tasas_monedas::ejecutar_historial_tasas(&*repo, &origen, &destino)?;

    Ok(resp)
}

#[tauri::command]
fn eliminar_tasa(state: State<'_, AppState>, tasa_id: String) -> Result<(), ErrorDominio> {
    let mut repo = match state.repo.lock() {
        Ok(r) => r,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar los datos.",
            ));
        }
    };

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
fn obtener_moneda_base(state: State<'_, AppState>) -> Result<String, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    let resp = ejecutar_obtener_moneda_base(&*repo)?;

    Ok(resp)
}

#[tauri::command]
fn cambiar_moneda_base(state: State<'_, AppState>, codigo: String) -> Result<String, ErrorDominio> {
    let mut repo;

    match state.repo.lock() {
        Ok(r) => {
            repo = r;
        }
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar los datos.",
            ));
        }
    }

    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    let resp = tasas_monedas::ejecutar_cambiar_moneda_base(
        &mut *repo,
        &codigo,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )?;

    Ok(resp)
}

#[tauri::command(async)]
fn listar_cuentas(state: State<'_, AppState>) -> Result<ResumenCuentas, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    ejecutar_listar_cuentas(&*repo)
}

#[tauri::command]
async fn diagnosticar_libro(
    state: State<'_, AppState>,
) -> Result<diagnostico_libro::DiagnosticoLibro, ErrorDominio> {
    use crate::domain::RepositorioEventos;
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

#[tauri::command]
fn crear_cuenta(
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
fn obtener_detalle_cuenta(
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
fn consultar_movimientos(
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
fn listar_presupuestos(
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
fn consultar_historial_presupuestos(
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

#[tauri::command]
fn consultar_datos_gastos(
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
fn consultar_valoracion_gasto(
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

#[tauri::command]
fn listar_categorias(state: State<'_, AppState>) -> Result<Vec<Categoria>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    ejecutar_listar_categorias(&*repo)
}

#[tauri::command]
fn crear_categoria(
    state: State<'_, AppState>,
    nombre: String,
    tipo: String,
) -> Result<Categoria, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    ejecutar_crear_categoria_con_puertos(
        &mut *repo,
        &nombre,
        &tipo,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
fn listar_categorias_jerarquicas(
    state: State<'_, AppState>,
    estado: Option<String>,
    tipo: Option<String>,
    categoria_id: Option<String>,
) -> Result<Vec<domain::CategoriaJerarquica>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    cuentas_claras_aplicacion::consultas_categorias::consultar_categorias_locales(
        &*repo,
        estado.as_deref(),
        tipo.as_deref(),
        categoria_id.as_deref(),
    )
}

#[tauri::command]
fn crear_categoria_jerarquica(
    state: State<'_, AppState>,
    nombre: String,
    tipo: String,
    padre_id: Option<String>,
) -> Result<domain::CategoriaJerarquica, ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::categorias::crear_categoria_jerarquica(
        &mut *repo,
        &nombre,
        &tipo,
        padre_id.as_deref(),
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
fn renombrar_categoria_jerarquica(
    state: State<'_, AppState>,
    categoria_id: String,
    nombre: String,
) -> Result<(), ErrorDominio> {
    let mut repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    let dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    cuentas_claras_aplicacion::categorias::renombrar_categoria_jerarquica(
        &mut *repo,
        &categoria_id,
        &nombre,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
fn archivar_categoria_jerarquica(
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

    cuentas_claras_aplicacion::categorias::archivar_categoria_jerarquica(
        &mut *repo,
        &categoria_id,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
fn desarchivar_categoria_jerarquica(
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

    cuentas_claras_aplicacion::categorias::desarchivar_categoria_jerarquica(
        &mut *repo,
        &categoria_id,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

#[tauri::command]
fn eliminar_categoria_jerarquica(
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

    cuentas_claras_aplicacion::categorias::eliminar_categoria_jerarquica(
        &mut *repo,
        &categoria_id,
        &dispositivo,
        &RelojSistema,
        &GeneradorUuid,
    )
}

/// Define un presupuesto mensual para una categoría de gasto activa.
#[tauri::command]
fn definir_presupuesto(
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
fn cambiar_presupuesto(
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
fn quitar_presupuesto(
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
fn consultar_gasto_mensual_categoria(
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
fn consultar_avance_presupuestos(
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

/// Consulta el informe jerárquico de gastos por categoría para un rango y cuenta opcional.
#[tauri::command(async)]
fn consultar_informe_gastos_por_categoria(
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
fn consultar_informe_gastos(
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
fn consultar_informe_patrimonio(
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
fn consultar_informe_evolucion(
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
async fn consultar_comparacion_periodos(
    state: State<'_, AppState>,
    desde1: String,
    hasta1: String,
    desde2: String,
    hasta2: String,
    cuenta_id: Option<String>,
) -> Result<domain::DatosComparacion, ErrorDominio> {
    // Buscamos el repositorio donde tenemos guardado el libro
    let repo = match state.repo.lock() {
        Ok(r) => r.clone(),
        Err(_) => {
            return Err(ErrorDominio::nuevo("general", "No se pudo leer el libro."));
        }
    };

    // Sacamos la fecha actual con el reloj que ya usamos
    let hoy = domain::Reloj::ahora(&RelojSistema)
        .with_timezone(&chrono::Local)
        .date_naive();

    // Hacemos la consulta aparte para no dejar pegada la interfaz
    tokio::task::spawn_blocking(move || {
        // Mandamos las fechas y la cuenta que escogio el usuario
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

#[tauri::command]
fn sugerir_categoria(
    state: State<'_, AppState>,
    texto: String,
) -> Result<Option<cuentas_claras_aplicacion::sugerencias::SugerenciaRespuesta>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::sugerencias::sugerir_categoria_para_gasto(&*repo, &texto)
}

// El registro consulta y proyecta SQLite; ejecutarlo fuera del hilo principal
// mantiene la ventana disponible mientras se completa la operación.
#[tauri::command(async)]
fn registrar_movimiento(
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
fn corregir_movimiento(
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

// --- COMANDOS ENTREGA 8: COPIA DE SEGURIDAD Y SINCRONIZACIÓN PERSONAL ---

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
fn ruta_respaldo_sugerida(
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
async fn exportar_copia_seguridad(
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
fn verificar_archivo_cifrado(ruta: String) -> Result<bool, ErrorDominio> {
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
async fn importar_copia_seguridad(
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
fn resolver_conflicto_gasto_grupo(
    state: State<'_, AppState>,
    evento_id: String,
    cuenta_id: String,
) -> Result<(), ErrorDominio> {
    resolver_conflicto_gasto_grupo_con_estado(&state, &evento_id, &cuenta_id)
}

#[tauri::command]
fn consultar_conflictos_sync(
    state: State<'_, AppState>,
    solo_pendientes: Option<bool>,
) -> Result<Vec<domain::EventoRechazado>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;

    sincronizacion_personal::consultar_conflictos_sync(&*repo, solo_pendientes.unwrap_or(true))
}

#[tauri::command]
fn obtener_config_sync_personal(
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
fn guardar_config_sync_personal(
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
fn limpiar_config_sync_personal(state: State<'_, AppState>) -> Result<(), ErrorDominio> {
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
async fn sincronizar_personal_ahora(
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let http_client = reqwest::Client::builder()
        .connect_timeout(infraestructura::config_servidor::TIMEOUT_CONEXION_HTTP)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    tauri::Builder::default()
        .manage(autenticacion::AuthState::default())
        .manage(PingState { http_client })
        .setup(|app| {
            let ruta_configurada = match std::env::var("CUENTAS_CLARAS_DATA_DIR") {
                Ok(dir) if !dir.trim().is_empty() => Some(dir),
                _ => None,
            };

            let app_dir = match &ruta_configurada {
                Some(dir) => PathBuf::from(dir.as_str()),
                None => app
                    .path()
                    .app_data_dir()
                    .expect("No se pudo obtener app_data_dir"),
            };
            let db_path = app_dir.join("cuentas_claras.sqlite");
            let ruta_token_fallback = app_dir.join(".sesion_token");
            let server_url = infraestructura::config_servidor::url_servidor_actual();
            println!("===> RUTA DE SQLITE: {:?}", db_path);

            if ruta_configurada.is_none()
                && let Ok(directorio_datos) = app.path().data_dir()
            {
                let anterior = directorio_datos
                    .join("com.tauri.dev")
                    .join("cuentas_claras.sqlite");
                sqlite_repo::migrar_libro_anterior(&anterior, &db_path)
                    .map_err(std::io::Error::other)?;
            }
            let repo = RepositorioSqlite::inicializar(db_path)
                .expect("No se pudo inicializar el archivo SQLite local");
            let dispositivo_id = repo
                .dispositivo_id()
                .expect("No se pudo obtener el identificador del dispositivo");
            let repo =
                RepositorioSqlite::abrir_libro_activo(&app_dir).map_err(std::io::Error::other)?;

            app.manage(AppState {
                repo: Mutex::new(repo),
                server_url,
                ruta_token_fallback,
                app_dir,
                dispositivo_id,
                cambio_libro: Default::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            diagnosticar_libro,
            ping_servidor,
            autenticacion::registrar_usuario,
            autenticacion::iniciar_sesion,
            autenticacion::obtener_perfil,
            autenticacion::cerrar_sesion,
            social::operacion_social,
            fecha_local_actual,
            evaluar_movimiento,
            listar_monedas,
            crear_moneda,
            registrar_tasa,
            historial_tasas,
            consultar_grafica_tasas,
            listar_tasas,
            consultar_patrimonio,
            eliminar_tasa,
            obtener_moneda_base,
            cambiar_moneda_base,
            listar_cuentas,
            crear_cuenta,
            obtener_detalle_cuenta,
            consultar_movimientos,
            listar_presupuestos,
            consultar_historial_presupuestos,
            consultar_datos_gastos,
            consultar_valoracion_gasto,
            listar_categorias,
            crear_categoria,
            listar_categorias_jerarquicas,
            crear_categoria_jerarquica,
            renombrar_categoria_jerarquica,
            archivar_categoria_jerarquica,
            desarchivar_categoria_jerarquica,
            eliminar_categoria_jerarquica,
            definir_presupuesto,
            cambiar_presupuesto,
            quitar_presupuesto,
            consultar_gasto_mensual_categoria,
            consultar_avance_presupuestos,
            consultar_informe_gastos_por_categoria,
            consultar_informe_gastos,
            consultar_informe_patrimonio,
            consultar_informe_evolucion,
            consultar_comparacion_periodos,
            sugerir_categoria,
            registrar_movimiento,
            corregir_movimiento,
            sincronizacion::sincronizar,
            sincronizacion::obtener_ultima_sincronizacion,
            sincronizacion::vincular_datos_anteriores,
            sincronizacion::obtener_cuenta_grupo,
            sincronizacion::elegir_cuenta_grupo,
            sincronizacion::obtener_categoria_grupo,
            sincronizacion::elegir_categoria_grupo,
            sincronizacion::listar_pendientes_aplicar,
            sincronizacion::listar_cola_gastos,
            sincronizacion::descartar_rechazo,
            sincronizacion::reiniciar_cursor,
            ruta_respaldo_sugerida,
            exportar_copia_seguridad,
            exportar_informes_csv::exportar_informe_csv,
            verificar_archivo_cifrado,
            importar_copia_seguridad,
            resolver_conflicto_gasto_grupo,
            consultar_conflictos_sync,
            obtener_config_sync_personal,
            guardar_config_sync_personal,
            limpiar_config_sync_personal,
            sincronizar_personal_ahora,
        ])
        .run(tauri::generate_context!())
        .expect("Error al ejecutar la aplicación Tauri");
}

#[cfg(test)]
mod ping_tests {
    use super::*;

    // Comprueba que ping_servidor consulte la URL configurada en AppState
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

    // Verifica que un servidor inaccesible devuelva mensaje claro sin afectar operaciones locales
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
}
