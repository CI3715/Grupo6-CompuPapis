//! Categorías jerárquicas reconstruidas a partir del libro inmutable.
use crate::{ErrorDominio, EventoLibro, TipoMovimiento, ordenar_eventos_determinista};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoriaJerarquica {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoMovimiento,
    pub padre_id: Option<String>,
    pub archivada: bool,
    pub eliminada: bool,
    pub duplicada: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoriaCreadaV2 {
    pub categoria_id: String,
    pub nombre: String,
    pub tipo: TipoMovimiento,
    pub padre_id: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoriaRenombrada {
    pub categoria_id: String,
    pub nombre: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoriaModificada {
    pub categoria_id: String,
}

pub fn normalizar_nombre_categoria(nombre: &str) -> String {
    nombre
        .trim()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn invalido() -> ErrorDominio {
    ErrorDominio::nuevo(
        "almacenamiento",
        "El libro contiene una categoría incompatible; los datos se conservaron.",
    )
}

/// Proyecta todas las categorías, incluyendo archivadas y eliminadas para consultar historia.
pub fn proyectar_categorias(
    eventos: &[EventoLibro],
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let ordenados = ordenar_eventos_determinista(eventos);
    proyectar_categorias_ordenadas(&ordenados)
}

pub(crate) fn proyectar_categorias_ordenadas(
    ordenados: &[&EventoLibro],
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let categorias = crate::categorias_historicas::catalogo_historico(ordenados)?;
    proyectar_categorias_con_base(ordenados, categorias)
}

pub(crate) fn proyectar_categorias_con_base(
    ordenados: &[&EventoLibro],
    mut categorias: Vec<CategoriaJerarquica>,
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let mut vistos = HashSet::new();

    for &ev in ordenados {
        if !matches!(
            ev.tipo.as_str(),
            "CategoriaJerarquicaCreada"
                | "CategoriaRenombrada"
                | "CategoriaArchivada"
                | "CategoriaDesarchivada"
                | "CategoriaEliminada"
        ) || !vistos.insert(ev.id.as_str())
        {
            continue;
        }
        match ev.tipo.as_str() {
            "CategoriaJerarquicaCreada" => {
                let d: CategoriaCreadaV2 =
                    serde_json::from_str(&ev.datos_json).map_err(|_| invalido())?;
                if d.categoria_id.is_empty()
                    || d.nombre.trim().is_empty()
                    || categorias.iter().any(|c| c.id == d.categoria_id)
                {
                    return Err(invalido());
                }
                if let Some(padre_id) = &d.padre_id {
                    let padre = categorias
                        .iter()
                        .find(|c| &c.id == padre_id)
                        .ok_or_else(invalido)?;
                    if padre.padre_id.is_some() || padre.tipo != d.tipo {
                        return Err(invalido());
                    }
                }
                categorias.push(CategoriaJerarquica {
                    id: d.categoria_id,
                    nombre: d.nombre,
                    tipo: d.tipo,
                    padre_id: d.padre_id,
                    archivada: false,
                    eliminada: false,
                    duplicada: false,
                });
            }
            "CategoriaRenombrada" => {
                let d: CategoriaRenombrada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| invalido())?;
                if d.nombre.trim().is_empty() {
                    return Err(invalido());
                }
                categorias
                    .iter_mut()
                    .find(|c| c.id == d.categoria_id)
                    .ok_or_else(invalido)?
                    .nombre = d.nombre;
            }
            "CategoriaArchivada" | "CategoriaDesarchivada" | "CategoriaEliminada" => {
                let d: CategoriaModificada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| invalido())?;
                if !categorias.iter().any(|c| c.id == d.categoria_id) {
                    return Err(invalido());
                }
                for c in &mut categorias {
                    let seleccionada = c.id == d.categoria_id;
                    match ev.tipo.as_str() {
                        "CategoriaArchivada" if seleccionada => c.archivada = true,
                        "CategoriaDesarchivada" if seleccionada && !c.eliminada => {
                            c.archivada = false;
                        }
                        "CategoriaEliminada"
                            if seleccionada || c.padre_id.as_deref() == Some(&d.categoria_id) =>
                        {
                            c.eliminada = true;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    // Una subcategoría recibida después del archivado de su padre sigue oculta.
    let padres_inactivos: HashSet<String> = categorias
        .iter()
        .filter(|c| c.padre_id.is_none() && (c.archivada || c.eliminada))
        .map(|c| c.id.clone())
        .collect();
    for c in &mut categorias {
        if c.padre_id
            .as_ref()
            .is_some_and(|id| padres_inactivos.contains(id))
        {
            c.archivada = true;
        }
    }
    let mut nombres = HashMap::new();
    for c in categorias.iter().filter(|c| !c.eliminada && !c.archivada) {
        *nombres
            .entry((c.padre_id.clone(), normalizar_nombre_categoria(&c.nombre)))
            .or_insert(0usize) += 1;
    }
    for c in &mut categorias {
        c.duplicada = !c.eliminada
            && !c.archivada
            && nombres
                .get(&(c.padre_id.clone(), normalizar_nombre_categoria(&c.nombre)))
                .copied()
                .unwrap_or(0)
                > 1;
    }
    Ok(categorias)
}
