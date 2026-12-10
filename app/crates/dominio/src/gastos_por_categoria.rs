use crate::informe_gastos::construir_informe_gastos_historico;
use crate::tasas_informes::{agrupar_avisos_gastos, avisos_presupuestos};
use crate::{
    CambioPresupuesto, DatosInformes, ErrorDominio, ErrorInformeGastos,
    InformeGastosPorCategoria, PresupuestoMensual, RangoFechasInforme,
    TasasFaltantesMes, TasasFaltantesPresupuesto, normalizar_nombre_categoria,
};
use chrono::{Datelike, Duration};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitesMesInforme {
    pub mes: String,
    pub presupuestos: Vec<PresupuestoMensual>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosGastosPorCategoria {
    pub informe: InformeGastosPorCategoria,
    pub limites_por_mes: Vec<LimitesMesInforme>,
    pub tasas_faltantes_por_mes: Vec<TasasFaltantesMes>,
    pub tasas_faltantes_presupuestos: Vec<TasasFaltantesPresupuesto>,
}

fn limites_del_periodo(
    historial: &[CambioPresupuesto],
    rango: RangoFechasInforme,
) -> Vec<LimitesMesInforme> {
    let mut resp = Vec::new();
    let mut activos = HashMap::new();
    let mut i = 0;
    let mut dia = rango.desde;

    // El historial ya viene ordenado por mes y por orden de registro
    while dia <= rango.hasta {
        let mes = dia.format("%Y-%m").to_string();

        // Tomamos tambien los limites definidos antes del rango
        while i < historial.len() && historial[i].mes_vigencia <= mes {
            let c = &historial[i];

            if let (Some(monto), Some(umbral)) = (&c.monto, c.umbral_aviso) {
                activos.insert(c.categoria_id.clone(), PresupuestoMensual {
                    categoria_id: c.categoria_id.clone(),
                    categoria_nombre: c.categoria_nombre.clone(),
                    monto: monto.clone(),
                    umbral_aviso: umbral,
                    vigente_desde: c.mes_vigencia.clone(),
                });
            } else {
                // Si se quito el limite no lo arrastramos a otro mes
                activos.remove(&c.categoria_id);
            }

            i += 1;
        }

        let mut presupuestos: Vec<_> = activos.values().cloned().collect();

        presupuestos.sort_by_cached_key(|p| {
            (normalizar_nombre_categoria(&p.categoria_nombre), p.categoria_id.clone())
        });

        resp.push(LimitesMesInforme { mes, presupuestos });

        let fin = RangoFechasInforme::mes_en_curso(dia).hasta;

        if fin >= rango.hasta {
            break;
        }

        dia = fin + Duration::days(1);
    }

    resp
}

pub fn calcular_gastos_por_categoria(
    datos: &DatosInformes,
    rango: RangoFechasInforme,
    cuenta_id: Option<&str>,
) -> Result<DatosGastosPorCategoria, ErrorDominio> {
    if rango.desde > rango.hasta {
        return Err(ErrorInformeGastos::RangoInvertido.into());
    }

    if rango.desde.year() < 1 || rango.hasta.year() > 9999 {
        return Err(ErrorDominio::nuevo("fecha", "Rango de fechas no válido."));
    }

    let id = cuenta_id.map(str::trim).filter(|id| !id.is_empty());

    let nombre = match id {
        Some(id) => {
            let cta = datos.cuentas.iter().find(|c| c.id == id)
                .ok_or(ErrorInformeGastos::CuentaInexistente)?;

            Some(cta.nombre.as_str())
        }
        None => None,
    };

    let limites = limites_del_periodo(&datos.historial_presupuestos, rango);

    // Los presupuestos son del mes completo y no de una sola cuenta
    let presupuestos = if id.is_none() && rango.mes_calendario_completo().is_some() {
        limites.first().map(|m| m.presupuestos.as_slice()).unwrap_or(&[])
    } else {
        &[]
    };

    let informe = construir_informe_gastos_historico(
        rango, id, nombre, &datos.datos_gastos, presupuestos,
    )?;

    let faltantes = agrupar_avisos_gastos(&informe.tasas_faltantes)?;

    let pendientes = avisos_presupuestos(&informe)?;
    Ok(DatosGastosPorCategoria {
        informe,
        limites_por_mes: limites,
        tasas_faltantes_por_mes: faltantes,
        tasas_faltantes_presupuestos: pendientes,
    })
}