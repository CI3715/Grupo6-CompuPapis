//! Raíz de composición de la aplicación Tauri (Cuentas Claras).
//!
//! Conecta los adaptadores de entrada (`comandos`) con los adaptadores de salida
//! (`infraestructura`) y los casos de uso de `cuentas_claras_aplicacion` / `cuentas_claras_dominio`.

pub mod comandos;
pub mod domain;
pub mod infraestructura;
pub mod tasas_monedas;

pub(crate) use infraestructura::autenticacion;
pub(crate) use infraestructura::csv::informes as exportar_informes_csv;
pub(crate) use infraestructura::csv::resumen_grupo as exportar_resumen_grupo;
pub(crate) use infraestructura::diagnostico_libro;
pub(crate) use infraestructura::reloj_y_id::{GeneradorUuid, RelojSistema};
pub use infraestructura::respaldo;
pub use infraestructura::sincronizacion::grupal as sincronizacion;
pub use infraestructura::sincronizacion::personal as sincronizacion_personal;
pub(crate) use infraestructura::social;
pub use infraestructura::sqlite as sqlite_repo;

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use comandos::respaldo::{
    exportar_copia_seguridad_con_estado, importar_copia_seguridad_con_estado,
    resolver_conflicto_gasto_grupo_con_estado, ruta_respaldo_sugerida_con_estado,
};

#[cfg(test)]
#[path = "pruebas/sqlite/mod.rs"]
mod pruebas_sqlite;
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
#[cfg(test)]
#[path = "pruebas/sincronizacion_grupal/pruebas_sincronizacion.rs"]
mod pruebas_sincronizacion;
#[cfg(test)]
#[path = "pruebas/sincronizacion_grupal/pruebas_motor.rs"]
mod pruebas_motor_sincronizacion;
#[cfg(test)]
#[path = "pruebas/sincronizacion_grupal/ping_tests.rs"]
mod ping_tests;
#[cfg(test)]
#[path = "pruebas/monedas_y_patrimonio/pruebas_tasas_cambio.rs"]
mod pruebas_tasas_cambio;
#[cfg(test)]
#[path = "pruebas/monedas_y_patrimonio/pruebas_tasas_monedas.rs"]
mod pruebas_tasas_monedas;

use sqlite_repo::RepositorioSqlite;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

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
            comandos::sistema::diagnosticar_libro,
            comandos::sistema::ping_servidor,
            comandos::sistema::fecha_local_actual,
            autenticacion::registrar_usuario,
            autenticacion::iniciar_sesion,
            autenticacion::obtener_perfil,
            autenticacion::cerrar_sesion,
            social::operacion_social,
            comandos::cuentas::evaluar_movimiento,
            comandos::cuentas::listar_cuentas,
            comandos::cuentas::crear_cuenta,
            comandos::cuentas::obtener_detalle_cuenta,
            comandos::cuentas::consultar_movimientos,
            comandos::cuentas::consultar_datos_gastos,
            comandos::cuentas::consultar_valoracion_gasto,
            comandos::cuentas::registrar_movimiento,
            comandos::cuentas::corregir_movimiento,
            comandos::tasas_monedas::listar_monedas,
            comandos::tasas_monedas::crear_moneda,
            comandos::tasas_monedas::registrar_tasa,
            comandos::tasas_monedas::historial_tasas,
            comandos::tasas_monedas::consultar_grafica_tasas,
            comandos::tasas_monedas::listar_tasas,
            comandos::tasas_monedas::consultar_patrimonio,
            comandos::tasas_monedas::eliminar_tasa,
            comandos::tasas_monedas::obtener_moneda_base,
            comandos::tasas_monedas::cambiar_moneda_base,
            comandos::categorias::listar_categorias,
            comandos::categorias::crear_categoria,
            comandos::categorias::listar_categorias_jerarquicas,
            comandos::categorias::crear_categoria_jerarquica,
            comandos::categorias::renombrar_categoria_jerarquica,
            comandos::categorias::archivar_categoria_jerarquica,
            comandos::categorias::desarchivar_categoria_jerarquica,
            comandos::categorias::eliminar_categoria_jerarquica,
            comandos::categorias::sugerir_categoria,
            comandos::presupuestos::listar_presupuestos,
            comandos::presupuestos::consultar_historial_presupuestos,
            comandos::presupuestos::definir_presupuesto,
            comandos::presupuestos::cambiar_presupuesto,
            comandos::presupuestos::quitar_presupuesto,
            comandos::presupuestos::consultar_gasto_mensual_categoria,
            comandos::presupuestos::consultar_avance_presupuestos,
            comandos::informes::consultar_informe_gastos_por_categoria,
            comandos::informes::consultar_informe_gastos,
            comandos::informes::consultar_informe_patrimonio,
            comandos::informes::consultar_informe_evolucion,
            comandos::informes::consultar_comparacion_periodos,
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
            comandos::respaldo::ruta_respaldo_sugerida,
            comandos::respaldo::exportar_copia_seguridad,
            exportar_informes_csv::exportar_informe_csv,
            comandos::respaldo::verificar_archivo_cifrado,
            comandos::respaldo::importar_copia_seguridad,
            comandos::respaldo::resolver_conflicto_gasto_grupo,
            comandos::respaldo::consultar_conflictos_sync,
            comandos::sincronizacion_personal::obtener_config_sync_personal,
            comandos::sincronizacion_personal::guardar_config_sync_personal,
            comandos::sincronizacion_personal::limpiar_config_sync_personal,
            comandos::sincronizacion_personal::sincronizar_personal_ahora,
        ])
        .run(tauri::generate_context!())
        .expect("Error al ejecutar la aplicación Tauri");
}
