use crate::eventos_e9::mes_valido;
use crate::{
    CategoriaJerarquica, ErrorDominio, EventoLibro, HistorialValoraciones, Moneda, ProyeccionLibro,
    TasaAplicable, TasaCambio, TipoMovimiento, buscar_moneda_en, error_libro, ids_de_categoria,
    proyectar_libro,
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoVigenteLibro {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub fecha: NaiveDate,
    pub categoria_id: String,
    pub moneda: String,
    pub monto_vigente: Decimal,
    pub es_gasto_de_grupo: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AjusteGasto {
    pub ajuste_id: String,
    pub movimiento_id: String,
    pub fecha: NaiveDate,
    pub fecha_gasto: NaiveDate,
    pub diferencia: Decimal,
    pub monto_corregido: Decimal,
    pub moneda: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatosConsultaGastos {
    pub gastos: Vec<GastoVigenteLibro>,
    pub ajustes: Vec<AjusteGasto>,
    pub categorias: Vec<CategoriaJerarquica>,
    pub monedas: Vec<Moneda>,
    pub tasas: Vec<TasaCambio>,
    pub moneda_base: String,
    #[serde(skip)]
    pub(crate) historial_valoraciones: HistorialValoraciones,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltroGastos {
    pub categoria_id: Option<String>,
    pub cuenta_id: Option<String>,
    pub moneda: Option<String>,
    pub mes: Option<String>,
    pub desde: Option<String>,
    pub hasta: Option<String>,
}

fn leer_decimal(monto: &str) -> Result<Decimal, ErrorDominio> {
    Decimal::from_str_exact(monto).map_err(|_| error_libro())
}

fn leer_fecha(fecha: &str) -> Result<NaiveDate, ErrorDominio> {
    NaiveDate::parse_from_str(fecha, "%Y-%m-%d").map_err(|_| error_libro())
}

fn fecha_filtro(fecha: Option<&str>, campo: &str) -> Result<Option<NaiveDate>, ErrorDominio> {
    match fecha {
        Some(f) => {
            let dia = NaiveDate::parse_from_str(f, "%Y-%m-%d").map_err(|_| {
                ErrorDominio::nuevo(campo, "La fecha debe tener el formato YYYY-MM-DD.")
            })?;

            Ok(Some(dia))
        }
        None => Ok(None),
    }
}

pub(crate) fn datos_desde_libro(
    libro: ProyeccionLibro,
) -> Result<DatosConsultaGastos, ErrorDominio> {
    let mut gastos = Vec::new();
    let mut ajustes = Vec::new();

    for id in &libro.cuentas_orden {
        let cta = libro.cuentas.get(id).ok_or_else(error_libro)?;

        for mov in &cta.movimientos {
            // El monto vigente ya tiene las correcciones aplicadas
            if mov.tipo == "gasto" && !mov.es_ajuste {
                let categoria = mov.categoria_id.clone().ok_or_else(error_libro)?;

                let monto = leer_decimal(&mov.monto_vigente)?;

                if monto < Decimal::ZERO {
                    return Err(error_libro());
                }

                gastos.push(GastoVigenteLibro {
                    movimiento_id: mov.id.clone(),
                    cuenta_id: cta.id.clone(),
                    fecha: leer_fecha(&mov.fecha)?,
                    categoria_id: categoria,
                    moneda: cta.moneda.clone(),
                    monto_vigente: monto,
                    es_gasto_de_grupo: mov.es_gasto_de_grupo,
                });

                continue;
            }

            if !mov.es_ajuste {
                continue;
            }

            let referencia = mov.referencia_id.as_deref().ok_or_else(error_libro)?;

            let original = cta.originales.get(referencia).ok_or_else(error_libro)?;

            // No tomamos los ajustes de ingresos
            if original.0 != TipoMovimiento::Gasto {
                continue;
            }

            ajustes.push(AjusteGasto {
                ajuste_id: mov.id.clone(),
                movimiento_id: referencia.to_string(),
                fecha: leer_fecha(&mov.fecha)?,
                fecha_gasto: leer_fecha(&original.3)?,
                diferencia: leer_decimal(&mov.monto)?,
                monto_corregido: leer_decimal(&mov.monto_vigente)?,
                moneda: cta.moneda.clone(),
            });
        }
    }

    Ok(datos_desde_partes(libro, gastos, ajustes))
}

pub(crate) fn datos_desde_partes(
    libro: ProyeccionLibro,
    mut gastos: Vec<GastoVigenteLibro>,
    mut ajustes: Vec<AjusteGasto>,
) -> DatosConsultaGastos {
    gastos.sort_by(|a, b| {
        a.fecha
            .cmp(&b.fecha)
            .then_with(|| a.movimiento_id.cmp(&b.movimiento_id))
    });

    ajustes.sort_by(|a, b| {
        a.fecha
            .cmp(&b.fecha)
            .then_with(|| a.ajuste_id.cmp(&b.ajuste_id))
    });

    DatosConsultaGastos {
        gastos,
        ajustes,
        categorias: libro.arbol_categorias,
        monedas: libro.monedas,
        tasas: libro.tasas,
        moneda_base: libro.moneda_base,
        historial_valoraciones: libro.historial_valoraciones,
    }
}

pub fn reconstruir_datos_gastos(
    eventos: &[EventoLibro],
) -> Result<DatosConsultaGastos, ErrorDominio> {
    let libro = proyectar_libro(eventos)?;
    datos_desde_libro(libro)
}

pub fn extraer_gastos_vigentes_del_libro(
    eventos: &[EventoLibro],
) -> Result<Vec<GastoVigenteLibro>, ErrorDominio> {
    let datos = reconstruir_datos_gastos(eventos)?;
    Ok(datos.gastos)
}

pub fn gastos_en_mes(
    gastos: &[GastoVigenteLibro],
    anio: i32,
    mes: u32,
    ids: &HashSet<String>,
) -> Vec<GastoVigenteLibro> {
    let mut resp = Vec::new();

    for g in gastos {
        let dia = g.fecha;

        if dia.year() == anio
            && dia.month() == mes
            && ids.contains(&g.categoria_id)
            && g.monto_vigente > Decimal::ZERO
        {
            resp.push(g.clone());
        }
    }

    resp
}

// Consultamos la tasa de la fecha original
pub fn tasa_para_gasto(
    gasto: &GastoVigenteLibro,
    moneda_base: &str,
    datos: &DatosConsultaGastos,
) -> Result<TasaAplicable, ErrorDominio> {
    let base = buscar_moneda_en(moneda_base, &datos.monedas)?;
    datos.historial_valoraciones.buscar(gasto, &base.codigo)
}

pub fn consultar_datos_gastos(
    eventos: &[EventoLibro],
    filtro: &FiltroGastos,
) -> Result<DatosConsultaGastos, ErrorDominio> {
    let desde = fecha_filtro(filtro.desde.as_deref(), "desde")?;
    let hasta = fecha_filtro(filtro.hasta.as_deref(), "hasta")?;

    if let (Some(d), Some(h)) = (desde, hasta) {
        if d > h {
            return Err(ErrorDominio::nuevo(
                "hasta",
                "La fecha final es menor que la inicial.",
            ));
        }
    }

    let mes = match filtro.mes.as_deref() {
        Some(m) => {
            if desde.is_some() || hasta.is_some() {
                return Err(ErrorDominio::nuevo(
                    "mes",
                    "Indica un mes o un rango de fechas.",
                ));
            }

            if !mes_valido(m) {
                return Err(ErrorDominio::nuevo(
                    "mes",
                    "El mes debe tener el formato YYYY-MM.",
                ));
            }

            let dia = NaiveDate::parse_from_str(&format!("{}-01", m), "%Y-%m-%d")
                .map_err(|_| ErrorDominio::nuevo("mes", "El mes no es valido."))?;

            Some((dia.year(), dia.month()))
        }
        None => None,
    };

    let libro = proyectar_libro(eventos)?;

    if let Some(id) = &filtro.cuenta_id {
        if !libro.cuentas.contains_key(id) {
            return Err(ErrorDominio::nuevo("cuenta", "La cuenta no existe."));
        }
    }

    let moneda = match &filtro.moneda {
        Some(m) => Some(buscar_moneda_en(m, &libro.monedas)?.codigo),
        None => None,
    };

    let ids = match &filtro.categoria_id {
        Some(id) => {
            let cat = libro
                .arbol_categorias
                .iter()
                .find(|c| c.id == *id && !c.eliminada)
                .ok_or_else(|| ErrorDominio::nuevo("categoria", "La categoria no existe."))?;

            if cat.tipo != TipoMovimiento::Gasto {
                return Err(ErrorDominio::nuevo(
                    "categoria",
                    "La categoria debe ser de gasto.",
                ));
            }

            Some(ids_de_categoria(&libro.arbol_categorias, id)?)
        }
        None => None,
    };

    let mut datos = datos_desde_libro(libro)?;

    // Filtramos por la fecha del gasto, no por la de sus ajustes
    datos.gastos.retain(|g| {
        if g.monto_vigente <= Decimal::ZERO {
            return false;
        }

        if let Some((a, m)) = mes {
            if g.fecha.year() != a || g.fecha.month() != m {
                return false;
            }
        }

        if desde.is_some_and(|d| g.fecha < d) || hasta.is_some_and(|h| g.fecha > h) {
            return false;
        }

        if let Some(ids) = &ids {
            if !ids.contains(&g.categoria_id) {
                return false;
            }
        }

        if let Some(id) = &filtro.cuenta_id {
            if g.cuenta_id != *id {
                return false;
            }
        }

        if let Some(m) = &moneda {
            if g.moneda != *m {
                return false;
            }
        }

        true
    });

    let seleccionados: HashSet<&str> = datos
        .gastos
        .iter()
        .map(|g| g.movimiento_id.as_str())
        .collect();

    // Dejamos los ajustes de los gastos que hallamos
    datos
        .ajustes
        .retain(|a| seleccionados.contains(a.movimiento_id.as_str()));

    Ok(datos)
}
