use cuentas_claras_dominio::{
    CategoriaJerarquica, ErrorDominio, RepositorioEventos, TipoMovimiento,
    normalizar_nombre_categoria, proyectar_categorias,
};
use std::collections::HashMap;

pub fn listar_categorias_jerarquicas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    consultar_categorias_locales(repo, None, None, None)
}

fn cumple(
    c: &CategoriaJerarquica,
    estado: &str,
    tipo: Option<&TipoMovimiento>,
    id: Option<&str>,
) -> bool {
    if c.eliminada {
        return false;
    }

    if estado == "activas" && c.archivada {
        return false;
    }

    if estado == "archivadas" && !c.archivada {
        return false;
    }

    if let Some(t) = tipo {
        if &c.tipo != t {
            return false;
        }
    }

    if let Some(id) = id {
        if c.id != id && c.padre_id.as_deref() != Some(id) {
            return false;
        }
    }

    true
}

pub fn consultar_categorias_locales<R: RepositorioEventos>(
    repo: &R,
    estado: Option<&str>,
    tipo: Option<&str>,
    categoria_id: Option<&str>,
) -> Result<Vec<CategoriaJerarquica>, ErrorDominio> {
    let estado = estado.unwrap_or("todas");

    if estado != "todas" && estado != "activas" && estado != "archivadas" {
        return Err(ErrorDominio::nuevo(
            "estado",
            "Estado de categoria invalido.",
        ));
    }

    let tipo = match tipo {
        Some(t) => Some(TipoMovimiento::desde_str(t)?),
        None => None,
    };

    let eventos = match repo.obtener_eventos_categorias() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudieron cargar las categorias.",
            ));
        }
    };

    let mut cats = proyectar_categorias(&eventos)?;

    if let Some(id) = categoria_id {
        // Revisamos si la categoria existe
        let mut existe = false;

        for c in &cats {
            if c.id == id && !c.eliminada {
                existe = true;
                break;
            }
        }

        if !existe {
            return Err(ErrorDominio::nuevo("categoria", "La categoria no existe."));
        }
    }

    cats.sort_by_cached_key(|c| (normalizar_nombre_categoria(&c.nombre), c.id.clone()));

    let mut padres = Vec::new();
    let mut hijos: HashMap<String, Vec<CategoriaJerarquica>> = HashMap::new();

    // Separamos los padres de sus hijos
    for c in cats {
        if let Some(padre) = &c.padre_id {
            hijos.entry(padre.clone()).or_default().push(c);
        } else {
            padres.push(c);
        }
    }

    let mut resp = Vec::new();

    // Revisamos al padre y despues a sus hijos
    for c in padres {
        let lista = hijos.remove(&c.id);

        if cumple(&c, estado, tipo.as_ref(), categoria_id) {
            resp.push(c);
        }

        if let Some(lista) = lista {
            for h in lista {
                if cumple(&h, estado, tipo.as_ref(), categoria_id) {
                    resp.push(h);
                }
            }
        }
    }

    Ok(resp)
}
