use crate::{
    Categoria, CategoriaJerarquica, DatosCategoriaCreada,
    ErrorDominio, EventoLibro, TipoMovimiento,
    categorias_de_fabrica, error_libro,
    id_derivado_evento_servidor, ordenar_eventos_determinista,
};
use std::collections::{HashMap, HashSet};

pub fn id_categoria_historica(
    nombre: &str,
    tipo: &TipoMovimiento,
) -> String {
    // El formato del id debe ser el mismo en todos los dispositivos
    let tipo = match tipo {
        TipoMovimiento::Ingreso => "ingreso",
        TipoMovimiento::Gasto => "gasto",
    };

    let clave = format!("{tipo}:{}", nombre.trim().to_lowercase());

    id_derivado_evento_servidor(
        "cuentas-claras:categoria-historica",
        &clave,
    )
}

pub(crate) fn clave_categoria(
    id: Option<&str>,
    nombre: &str,
    tipo: &TipoMovimiento,
) -> String {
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

pub(crate) fn catalogo_historico(
    eventos: &[EventoLibro],
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let mut cats = Vec::new();
    let mut ids = HashSet::new();

    for cat in categorias_de_fabrica() {
        agregar(&mut cats, &mut ids, cat)?;
    }

    // Recuperamos las categorias viejas antes de aplicar los cambios nuevos
    for ev in ordenar_eventos_determinista(eventos) {
        let cat = match ev.tipo.as_str() {
            "CategoriaCreada" => {
                let d: DatosCategoriaCreada =
                    serde_json::from_str(&ev.datos_json)
                        .map_err(|_| error_libro())?;

                Some(Categoria {
                    nombre: d.nombre,
                    tipo: d.tipo,
                })
            }

            "MovimientoRegistrado" => {
                crate::proyeccion::categoria_movimiento_historico(
                    &ev.datos_json,
                )?
            }

            _ => None,
        };

        if let Some(c) = cat {
            agregar(&mut cats, &mut ids, c)?;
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

    if &cat.tipo != tipo {
        return Err(error_libro());
    }

    Ok(cat)
}

#[derive(serde::Deserialize)]
struct ReferenciaGrupo {
    categoria_id: Option<String>,
}

pub fn id_categoria_gasto_grupo(
    datos: &str,
) -> Result<String, ErrorDominio> {
    let d: ReferenciaGrupo = serde_json::from_str(datos)
        .map_err(|_| error_libro())?;

    Ok(clave_categoria(
        d.categoria_id.as_deref(),
        "Otros gastos",
        &TipoMovimiento::Gasto,
    ))
}