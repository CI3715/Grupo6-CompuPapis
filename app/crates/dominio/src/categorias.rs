//! Categorías jerárquicas reconstruidas a partir del libro inmutable.
use crate::{
    Categoria, DatosCategoriaCreada, ErrorDominio, EventoLibro, GeneradorId, Reloj,
    RepositorioEventos, TipoMovimiento, categorias_de_fabrica, id_derivado_evento_servidor,
    ordenar_eventos_determinista,
};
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

pub(crate) fn id_historico(nombre: &str, tipo: &TipoMovimiento) -> String {
    let tipo = match tipo {
        TipoMovimiento::Ingreso => "ingreso",
        TipoMovimiento::Gasto => "gasto",
    };
    id_derivado_evento_servidor(
        "cuentas-claras:categoria-historica",
        &format!("{tipo}:{}", nombre.trim().to_lowercase()),
    )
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
    let mut categorias: Vec<CategoriaJerarquica> = categorias_de_fabrica()
        .into_iter()
        .map(|c| CategoriaJerarquica {
            id: id_historico(&c.nombre, &c.tipo),
            nombre: c.nombre,
            tipo: c.tipo,
            padre_id: None,
            archivada: false,
            eliminada: false,
            duplicada: false,
        })
        .collect();
    let mut vistos = HashSet::new();
    for ev in ordenar_eventos_determinista(eventos) {
        if !vistos.insert(ev.id.clone()) {
            continue;
        }
        match ev.tipo.as_str() {
            "CategoriaCreada" => {
                let d: DatosCategoriaCreada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| invalido())?;
                let id = id_historico(&d.nombre, &d.tipo);
                if !categorias.iter().any(|c| c.id == id) {
                    categorias.push(CategoriaJerarquica {
                        id,
                        nombre: d.nombre,
                        tipo: d.tipo,
                        padre_id: None,
                        archivada: false,
                        eliminada: false,
                        duplicada: false,
                    });
                }
            }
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
            "CategoriaArchivada" | "CategoriaEliminada" => {
                let d: CategoriaModificada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| invalido())?;
                if !categorias.iter().any(|c| c.id == d.categoria_id) {
                    return Err(invalido());
                }
                for c in &mut categorias {
                    if c.id == d.categoria_id || c.padre_id.as_deref() == Some(&d.categoria_id) {
                        if ev.tipo == "CategoriaArchivada" {
                            c.archivada = true;
                        } else {
                            c.eliminada = true;
                        }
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

pub fn listar_categorias_jerarquicas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron cargar las categorías.")
    })?;
    Ok(proyectar_categorias(&eventos)?
        .into_iter()
        .filter(|c| !c.eliminada)
        .collect())
}

fn guardar<R: RepositorioEventos>(
    repo: &mut R,
    tipo: &str,
    datos: impl Serialize,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let mut eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))?;
    let momento = crate::momento_causal(reloj.ahora(), &eventos)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo ordenar el evento."))?;
    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: tipo.into(),
        momento_registro: momento,
        dispositivo_origen: dispositivo.into(),
        datos_json: serde_json::to_string(&datos).map_err(|_| invalido())?,
    };
    eventos.push(evento.clone());
    crate::validar_proyeccion_eventos(&eventos)?;
    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo guardar la categoría."))
}

pub fn crear_categoria_jerarquica<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo: &str,
    padre_id: Option<&str>,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<CategoriaJerarquica, ErrorDominio> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "El nombre de la categoría no puede estar vacío.",
        ));
    }
    let tipo = TipoMovimiento::desde_str(tipo)?;
    let categorias = listar_categorias_jerarquicas(repo)?;
    if let Some(padre_id) = padre_id {
        let padre = categorias
            .iter()
            .find(|c| c.id == padre_id && !c.archivada)
            .ok_or_else(|| {
                ErrorDominio::nuevo("padre", "La categoría padre no existe o está archivada.")
            })?;
        if padre.padre_id.is_some() {
            return Err(ErrorDominio::nuevo(
                "padre",
                "Solo se permiten dos niveles de categorías.",
            ));
        }
        if padre.tipo != tipo {
            return Err(ErrorDominio::nuevo(
                "tipo",
                "La subcategoría debe tener el mismo tipo que su categoría.",
            ));
        }
    }
    if categorias.iter().any(|c| {
        c.padre_id.as_deref() == padre_id
            && normalizar_nombre_categoria(&c.nombre) == normalizar_nombre_categoria(nombre)
    }) {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "Ya existe una categoría hermana con ese nombre.",
        ));
    }
    let categoria = CategoriaJerarquica {
        id: ids.nuevo_id(),
        nombre: nombre.into(),
        tipo,
        padre_id: padre_id.map(str::to_owned),
        archivada: false,
        eliminada: false,
        duplicada: false,
    };
    let d = CategoriaCreadaV2 {
        categoria_id: categoria.id.clone(),
        nombre: categoria.nombre.clone(),
        tipo: categoria.tipo.clone(),
        padre_id: categoria.padre_id.clone(),
    };
    guardar(
        repo,
        "CategoriaJerarquicaCreada",
        d,
        dispositivo,
        reloj,
        ids,
    )?;
    Ok(categoria)
}

pub fn renombrar_categoria_jerarquica<R: RepositorioEventos>(
    repo: &mut R,
    id: &str,
    nombre: &str,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "El nombre de la categoría no puede estar vacío.",
        ));
    }
    let categorias = listar_categorias_jerarquicas(repo)?;
    let actual = categorias
        .iter()
        .find(|c| c.id == id && !c.archivada)
        .ok_or_else(|| {
            ErrorDominio::nuevo("categoria", "La categoría no existe o está archivada.")
        })?;
    if categorias.iter().any(|c| {
        c.id != id
            && c.padre_id == actual.padre_id
            && normalizar_nombre_categoria(&c.nombre) == normalizar_nombre_categoria(nombre)
    }) {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "Ya existe una categoría hermana con ese nombre.",
        ));
    }
    guardar(
        repo,
        "CategoriaRenombrada",
        CategoriaRenombrada {
            categoria_id: id.into(),
            nombre: nombre.into(),
        },
        dispositivo,
        reloj,
        ids,
    )
}

pub fn archivar_categoria_jerarquica<R: RepositorioEventos>(
    repo: &mut R,
    id: &str,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let categorias = listar_categorias_jerarquicas(repo)?;
    if !categorias.iter().any(|c| c.id == id && !c.archivada) {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "La categoría no existe o ya está archivada.",
        ));
    }
    guardar(
        repo,
        "CategoriaArchivada",
        CategoriaModificada {
            categoria_id: id.into(),
        },
        dispositivo,
        reloj,
        ids,
    )
}

/// Vista anterior para consumidores de categorías planas.
pub fn categoria_plana(c: &CategoriaJerarquica) -> Categoria {
    Categoria {
        nombre: c.nombre.clone(),
        tipo: c.tipo.clone(),
    }
}

/// Elimina únicamente categorías sin historial asociado, sin reescribir eventos.
pub fn eliminar_categoria_jerarquica<R: RepositorioEventos>(
    repo: &mut R,
    id: &str,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron consultar los eventos.")
    })?;
    let categorias = proyectar_categorias(&eventos)?;
    let actual = categorias
        .iter()
        .find(|c| c.id == id && !c.eliminada)
        .ok_or_else(|| ErrorDominio::nuevo("categoria", "La categoría no existe."))?;
    let afectados: Vec<&CategoriaJerarquica> = categorias
        .iter()
        .filter(|c| !c.eliminada && (c.id == actual.id || c.padre_id.as_deref() == Some(id)))
        .collect();
    for ev in &eventos {
        let datos: serde_json::Value = match serde_json::from_str(&ev.datos_json) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let usado = match ev.tipo.as_str() {
            "MovimientoRegistrado" => {
                if let Some(categoria_id) = datos.get("categoria_id").and_then(|v| v.as_str()) {
                    afectados.iter().any(|c| c.id == categoria_id)
                } else if let (Some(nombre), Some(tipo)) = (
                    datos.get("categoria").and_then(|v| v.as_str()),
                    datos.get("tipo").or_else(|| datos.get("tipo_movimiento")),
                ) {
                    tipo.as_str()
                        .and_then(|valor| TipoMovimiento::desde_str(valor).ok())
                        .is_some_and(|t| afectados.iter().any(|c| c.id == id_historico(nombre, &t)))
                } else {
                    false
                }
            }
            "GastoDeGrupoAplicado" => afectados
                .iter()
                .any(|c| c.id == id_historico("Otros gastos", &TipoMovimiento::Gasto)),
            tipo if tipo.starts_with("Presupuesto") => datos
                .get("categoria_id")
                .or_else(|| datos.get("categoriaId"))
                .and_then(|v| v.as_str())
                .is_some_and(|cid| afectados.iter().any(|c| c.id == cid)),
            _ => false,
        };
        if usado {
            return Err(ErrorDominio::nuevo(
                "categoria",
                "La categoría tiene movimientos o presupuesto; puedes archivarla.",
            ));
        }
    }
    guardar(
        repo,
        "CategoriaEliminada",
        CategoriaModificada {
            categoria_id: id.into(),
        },
        dispositivo,
        reloj,
        ids,
    )
}
