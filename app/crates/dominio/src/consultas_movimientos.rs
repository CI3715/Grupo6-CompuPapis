use crate::{
    CategoriaJerarquica, ErrorDominio, EventoLibro, MovimientoVista,
    SubtotalMoneda, buscar_moneda_en, error_libro,
    normalizar_nombre_categoria, proyectar_libro, sumar_exacto,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltroMovimientos {
    pub cuenta_id: Option<String>,
    pub categoria_id: Option<String>,
    pub subcategoria_id: Option<String>,
    pub desde: Option<String>,
    pub hasta: Option<String>,
    pub moneda: Option<String>,
    pub texto: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovimientoConsultado {
    pub cuenta_id: String,
    pub cuenta_nombre: String,
    pub moneda: String,
    pub categoria_padre_id: Option<String>,
    pub categoria_archivada: bool,
    #[serde(flatten)]
    pub movimiento: MovimientoVista,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoMovimientos {
    pub movimientos: Vec<MovimientoConsultado>,
    pub cantidad: usize,
    pub subtotales: Vec<SubtotalMoneda>,
}

fn leer_fecha(
    fecha: Option<&str>,
    campo: &str,
) -> Result<Option<NaiveDate>, ErrorDominio> {
    match fecha {
        Some(f) => {
            let dia = NaiveDate::parse_from_str(f, "%Y-%m-%d")
                .map_err(|_| ErrorDominio::nuevo(
                    campo, "La fecha debe tener el formato YYYY-MM-DD."
                ))?;

            Ok(Some(dia))
        }
        None => Ok(None),
    }
}

// Buscamos la categoria junto a sus subcategorias
pub fn ids_de_categoria(
    cats: &[CategoriaJerarquica],
    id: &str,
) -> Result<HashSet<String>, ErrorDominio> {
    let mut ids = HashSet::new();

    for c in cats {
        if c.id == id && !c.eliminada {
            ids.insert(c.id.clone());
            break;
        }
    }

    if ids.is_empty() {
        return Err(ErrorDominio::nuevo(
            "categoria", "La categoria no existe."
        ));
    }

    for c in cats {
        if !c.eliminada && c.padre_id.as_deref() == Some(id) {
            ids.insert(c.id.clone());
        }
    }

    Ok(ids)
}

fn cumple_fecha(
    fecha: NaiveDate,
    desde: Option<NaiveDate>,
    hasta: Option<NaiveDate>,
) -> bool {
    if let Some(d) = desde {
        if fecha < d {
            return false;
        }
    }

    if let Some(h) = hasta {
        if fecha > h {
            return false;
        }
    }

    true
}

fn cumple_categoria(
    mov: &MovimientoVista,
    ids: Option<&HashSet<String>>,
    subcategoria: Option<&str>,
) -> bool {
    if let Some(ids) = ids {
        match &mov.categoria_id {
            Some(id) if ids.contains(id) => {}
            _ => return false,
        }
    }

    if let Some(id) = subcategoria {
        if mov.categoria_id.as_deref() != Some(id) {
            return false;
        }
    }

    true
}

fn cumple_texto(
    mov: &MovimientoVista,
    texto: Option<&str>,
) -> bool {
    match texto {
        Some(t) => {
            if t.is_empty() {
                return true;
            }

            match &mov.nota {
                Some(nota) => {
                    normalizar_nombre_categoria(nota).contains(t)
                }
                None => false,
            }
        }
        None => true,
    }
}

pub fn filtrar_movimientos(
    eventos: &[EventoLibro],
    filtro: &FiltroMovimientos,
) -> Result<ResultadoMovimientos, ErrorDominio> {
    let desde = leer_fecha(filtro.desde.as_deref(), "desde")?;
    let hasta = leer_fecha(filtro.hasta.as_deref(), "hasta")?;

    if let (Some(d), Some(h)) = (desde, hasta) {
        if d > h {
            return Err(ErrorDominio::nuevo(
                "hasta", "La fecha final es menor que la inicial."
            ));
        }
    }

    // Reconstruimos el libro una vez
    let libro = proyectar_libro(eventos)?;

    if let Some(id) = &filtro.cuenta_id {
        if !libro.cuentas.contains_key(id) {
            return Err(ErrorDominio::nuevo(
                "cuenta", "La cuenta no existe."
            ));
        }
    }

    let moneda = match &filtro.moneda {
        Some(m) => Some(buscar_moneda_en(m, &libro.monedas)?.codigo),
        None => None,
    };

    let ids = match &filtro.categoria_id {
        Some(id) => Some(ids_de_categoria(&libro.arbol_categorias, id)?),
        None => None,
    };

    let mut cats = HashMap::new();

    for c in &libro.arbol_categorias {
        cats.insert(c.id.as_str(), c);
    }

    if let Some(id) = &filtro.subcategoria_id {
        let c = cats.get(id.as_str()).ok_or_else(|| {
            ErrorDominio::nuevo(
                "subcategoria", "La subcategoria no existe."
            )
        })?;

        if c.eliminada || c.padre_id.is_none() {
            return Err(ErrorDominio::nuevo(
                "subcategoria", "La subcategoria no es valida."
            ));
        }

        if let Some(ids) = &ids {
            if !ids.contains(id) {
                return Err(ErrorDominio::nuevo(
                    "subcategoria",
                    "La subcategoria no pertenece a la categoria elegida."
                ));
            }
        }
    }

    let texto = filtro.texto.as_deref()
        .map(normalizar_nombre_categoria);

    let mut resp = Vec::new();
    let mut sumas: BTreeMap<String, Decimal> = BTreeMap::new();

    for id in &libro.cuentas_orden {
        if let Some(cid) = &filtro.cuenta_id {
            if cid != id {
                continue;
            }
        }

        let cta = libro.cuentas.get(id).ok_or_else(error_libro)?;

        if let Some(m) = &moneda {
            if m != &cta.moneda {
                continue;
            }
        }

        // Revisamos los movimientos de la cuenta
        for mov in &cta.movimientos {
            let fecha = NaiveDate::parse_from_str(
                &mov.fecha, "%Y-%m-%d"
            ).map_err(|_| error_libro())?;

            if !cumple_fecha(fecha, desde, hasta) {
                continue;
            }

            if !cumple_categoria(
                mov, ids.as_ref(), filtro.subcategoria_id.as_deref()
            ) {
                continue;
            }

            if !cumple_texto(mov, texto.as_deref()) {
                continue;
            }

            let cat = match mov.categoria_id.as_deref() {
                Some(id) => Some(
                    *cats.get(id).ok_or_else(error_libro)?
                ),
                None => None,
            };

            let padre = match cat {
                Some(c) => c.padre_id.clone(),
                None => None,
            };

            let archivada = match cat {
                Some(c) => c.archivada,
                None => false,
            };

            // Sumamos el efecto real del movimiento en la cuenta
            let monto = Decimal::from_str(&mov.monto)
                .map_err(|_| error_libro())?;

            let total = sumas.entry(cta.moneda.clone())
                .or_insert(Decimal::ZERO);

            *total = sumar_exacto(*total, monto)?;

            resp.push(MovimientoConsultado {
                cuenta_id: cta.id.clone(),
                cuenta_nombre: cta.nombre.clone(),
                moneda: cta.moneda.clone(),
                categoria_padre_id: padre,
                categoria_archivada: archivada,
                movimiento: mov.clone(),
            });
        }
    }

    // Ordenamos del mas nuevo al mas viejo
    resp.sort_by(|a, b| {
        b.movimiento.fecha.cmp(&a.movimiento.fecha)
            .then_with(|| a.movimiento.id.cmp(&b.movimiento.id))
    });

    let mut subtotales = Vec::new();

    for (codigo, total) in sumas {
        let m = buscar_moneda_en(&codigo, &libro.monedas)?;

        subtotales.push(SubtotalMoneda {
            codigo,
            simbolo: m.simbolo,
            subtotal: format!("{:.*}", m.decimales as usize, total),
        });
    }

    Ok(ResultadoMovimientos {
        cantidad: resp.len(),
        movimientos: resp,
        subtotales,
    })
}