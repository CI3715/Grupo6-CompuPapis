//! Casos de uso de categorías con repositorio, reloj e identificadores inyectados.
use cuentas_claras_dominio::{
    CategoriaCreadaV2, CategoriaJerarquica, CategoriaModificada, CategoriaRenombrada, ErrorDominio,
    EventoLibro, GeneradorId, Reloj, RepositorioEventos, TipoMovimiento, id_categoria_gasto_grupo,
    id_categoria_movimiento, normalizar_nombre_categoria, proyectar_categorias,
};
use serde::Serialize;

fn invalido() -> ErrorDominio {
    ErrorDominio::nuevo(
        "almacenamiento",
        "No se pudo preparar el evento de categoría.",
    )
}

pub use crate::consultas_categorias::listar_categorias_jerarquicas;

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
    let momento = cuentas_claras_dominio::momento_causal(reloj.ahora(), &eventos)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo ordenar el evento."))?;
    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: tipo.into(),
        momento_registro: momento,
        dispositivo_origen: dispositivo.into(),
        datos_json: serde_json::to_string(&datos).map_err(|_| invalido())?,
    };
    eventos.push(evento.clone());
    cuentas_claras_dominio::validar_proyeccion_eventos(&eventos)?;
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

pub fn desarchivar_categoria_jerarquica<R: RepositorioEventos>(
    repo: &mut R,
    id: &str,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let categorias = listar_categorias_jerarquicas(repo)?;
    let actual = categorias
        .iter()
        .find(|c| c.id == id && c.archivada)
        .ok_or_else(|| {
            ErrorDominio::nuevo(
                "categoria",
                "La categoría no existe o no está archivada.",
            )
        })?;

    if let Some(padre_id) = &actual.padre_id {
        let padre_activo = categorias
            .iter()
            .any(|c| &c.id == padre_id && !c.archivada);
        if !padre_activo {
            return Err(ErrorDominio::nuevo(
                "categoria",
                "Primero debes desarchivar la categoría padre.",
            ));
        }
    }

    let clave = normalizar_nombre_categoria(&actual.nombre);
    let conflicto = categorias.iter().any(|c| {
        c.id != actual.id
            && !c.archivada
            && c.tipo == actual.tipo
            && c.padre_id == actual.padre_id
            && normalizar_nombre_categoria(&c.nombre) == clave
    });
    if conflicto {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "Ya existe una categoría activa con ese nombre.",
        ));
    }

    guardar(
        repo,
        "CategoriaDesarchivada",
        CategoriaModificada {
            categoria_id: id.into(),
        },
        dispositivo,
        reloj,
        ids,
    )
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
                let cid = id_categoria_movimiento(&ev.datos_json)?;

                afectados.iter().any(|c| c.id == cid)
            }

            "GastoDeGrupoAplicado" => {
                let cid = id_categoria_gasto_grupo(&ev.datos_json)?;

                afectados.iter().any(|c| c.id == cid)
            }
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
