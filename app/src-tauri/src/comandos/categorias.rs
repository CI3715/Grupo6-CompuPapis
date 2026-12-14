//! Comandos IPC para categorías (planas y jerárquicas) y sugerencias automáticas.

use crate::domain::{
    self, Categoria, ErrorDominio, ejecutar_crear_categoria_con_puertos, ejecutar_listar_categorias,
};
use crate::{AppState, GeneradorUuid, RelojSistema};
use tauri::State;

#[tauri::command]
pub fn listar_categorias(state: State<'_, AppState>) -> Result<Vec<Categoria>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    ejecutar_listar_categorias(&*repo)
}

#[tauri::command]
pub fn crear_categoria(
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
pub fn listar_categorias_jerarquicas(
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
pub fn crear_categoria_jerarquica(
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
pub fn renombrar_categoria_jerarquica(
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
pub fn archivar_categoria_jerarquica(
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
pub fn desarchivar_categoria_jerarquica(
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
pub fn eliminar_categoria_jerarquica(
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

#[tauri::command]
pub fn sugerir_categoria(
    state: State<'_, AppState>,
    texto: String,
) -> Result<Option<cuentas_claras_aplicacion::sugerencias::SugerenciaRespuesta>, ErrorDominio> {
    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
    cuentas_claras_aplicacion::sugerencias::sugerir_categoria_para_gasto(&*repo, &texto)
}
