use crate::{
    Categoria, CategoriaJerarquica, DatosCategoriaCreada, ErrorDominio, EventoLibro,
    TipoMovimiento, categorias_de_fabrica, error_libro, id_derivado_evento_servidor,
};
use std::collections::{HashMap, HashSet};

pub fn id_categoria_historica(nombre: &str, tipo: &TipoMovimiento) -> String {
    let prefijo = match tipo {
        TipoMovimiento::Ingreso => "cuentas-claras:categoria-historica:ingreso",
        TipoMovimiento::Gasto => "cuentas-claras:categoria-historica:gasto",
    };

    let nombre = nombre.trim().to_lowercase();

    id_derivado_evento_servidor(prefijo, &nombre)
}

pub(crate) fn clave_categoria(id: Option<&str>, nombre: &str, tipo: &TipoMovimiento) -> String {
    match id {
        Some(id) => id.to_string(),
        None => id_categoria_historica(nombre, tipo),
    }
}

fn agregar(
    cats: &mut Vec<CategoriaJerarquica>,
    ids: &mut HashSet<String>,
    cat: Categoria,
) -> Result<(), ErrorDominio> {
    if cat.nombre.trim().is_empty() {
        return Err(error_libro());
    }

    let id = id_categoria_historica(&cat.nombre, &cat.tipo);

    if ids.insert(id.clone()) {
        cats.push(CategoriaJerarquica {
            id,
            nombre: cat.nombre,
            tipo: cat.tipo,
            padre_id: None,
            archivada: false,
            eliminada: false,
            duplicada: false,
        });
    }

    Ok(())
}

pub(crate) fn catalogo_historico_desde_categorias(
    categorias_extra: impl IntoIterator<Item = Categoria>,
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let mut cats = Vec::new();
    let mut ids = HashSet::new();

    for cat in categorias_de_fabrica() {
        agregar(&mut cats, &mut ids, cat)?;
    }

    let mut nombres_gasto = HashSet::new();
    let mut nombres_ingreso = HashSet::new();

    for c in categorias_extra {
        let nombres = match c.tipo {
            TipoMovimiento::Gasto => &mut nombres_gasto,
            TipoMovimiento::Ingreso => &mut nombres_ingreso,
        };
        if !nombres.contains(&c.nombre) {
            nombres.insert(c.nombre.clone());
            agregar(&mut cats, &mut ids, c)?;
        }
    }

    Ok(cats)
}

pub(crate) fn catalogo_historico(
    eventos_ordenados: &[&EventoLibro],
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let mut cats = Vec::new();
    let mut ids = HashSet::new();

    for cat in categorias_de_fabrica() {
        agregar(&mut cats, &mut ids, cat)?;
    }

    let mut nombres_gasto = HashSet::new();
    let mut nombres_ingreso = HashSet::new();
    let mut vistos: HashMap<&str, &EventoLibro> = HashMap::with_capacity(eventos_ordenados.len());

    // Revisamos cada evento una sola vez
    for &ev in eventos_ordenados {
        if let Some(anterior) = vistos.insert(ev.id.as_str(), ev) {
            if !crate::eventos_equivalentes(anterior, ev) {
                return Err(error_libro());
            }

            continue;
        }
        let cat = match ev.tipo.as_str() {
            "CategoriaCreada" => {
                let d: DatosCategoriaCreada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;

                Some(Categoria {
                    nombre: d.nombre,
                    tipo: d.tipo,
                })
            }

            "MovimientoRegistrado" => {
                crate::proyeccion::categoria_movimiento_historico(&ev.datos_json)?
            }

            _ => None,
        };

        if let Some(c) = cat {
            let nombres = match c.tipo {
                TipoMovimiento::Gasto => &mut nombres_gasto,
                TipoMovimiento::Ingreso => &mut nombres_ingreso,
            };
            if !nombres.contains(&c.nombre) {
                nombres.insert(c.nombre.clone());
                agregar(&mut cats, &mut ids, c)?;
            }
        }
    }

    Ok(cats)
}

pub(crate) fn resolver_categoria<'a>(
    cats: &HashMap<&str, &'a CategoriaJerarquica>,
    id: &str,
    tipo: &TipoMovimiento,
) -> Result<&'a CategoriaJerarquica, ErrorDominio> {
    let cat = cats.get(id).copied().ok_or_else(error_libro)?;
    if cat.eliminada
        || cat
            .padre_id
            .as_ref()
            .and_then(|id| cats.get(id.as_str()))
            .is_some_and(|p| p.eliminada)
    {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "No se puede eliminar una categoria con movimientos.",
        ));
    }
    if &cat.tipo != tipo {
        return Err(error_libro());
    }

    Ok(cat)
}

#[derive(serde::Deserialize)]
struct ReferenciaGrupo {
    categoria_id: Option<String>,
}

pub(crate) fn referencia_gasto_grupo(datos: &str) -> Result<(String, bool), ErrorDominio> {
    let d: ReferenciaGrupo = serde_json::from_str(datos).map_err(|_| error_libro())?;

    match d.categoria_id {
        Some(id) => Ok((id, true)),
        None => Ok((
            id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto),
            false,
        )),
    }
}

pub fn id_categoria_gasto_grupo(datos: &str) -> Result<String, ErrorDominio> {
    let (id, _) = referencia_gasto_grupo(datos)?;
    Ok(id)
}

pub(crate) fn categorias_planas(cats: &[CategoriaJerarquica]) -> Vec<Categoria> {
    let mut lista = Vec::new();

    for c in cats {
        if c.archivada || c.eliminada || c.padre_id.is_some() {
            continue;
        }

        lista.push(Categoria {
            nombre: c.nombre.clone(),
            tipo: c.tipo.clone(),
        });
    }

    lista
}
