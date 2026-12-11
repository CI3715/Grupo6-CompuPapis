use crate::{
    DatosEvolucionMensual, DatosPatrimonioMensual, ErrorDominio, InformeGastosPorCategoria,
    PresupuestoEnInforme, ResultadoAvancePresupuesto, TasaFaltanteGasto, error_libro,
};
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TasaFaltanteInforme {
    pub origen: String,
    pub destino: String,
    pub fecha: NaiveDate,
    pub mensaje: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasasFaltantesMes {
    pub mes: String,
    pub tasas_faltantes: Vec<TasaFaltanteInforme>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasasFaltantesPresupuesto {
    pub categoria_id: String,
    pub meses: Vec<TasasFaltantesMes>,
}

fn agrupar_tasas(tasas: Vec<TasaFaltanteInforme>) -> Vec<TasasFaltantesMes> {
    let mut meses: BTreeMap<String, Vec<TasaFaltanteInforme>> = BTreeMap::new();

    // Juntamos las tasas que faltan en cada mes
    for tasa in tasas {
        let mes = tasa.fecha.format("%Y-%m").to_string();
        meses.entry(mes).or_default().push(tasa);
    }

    let mut resp = Vec::new();

    // Quitamos los avisos repetidos, pero dejamos los de otras fechas
    for (mes, mut tasas) in meses {
        tasas.sort();
        tasas.dedup();
        resp.push(TasasFaltantesMes {
            mes,
            tasas_faltantes: tasas,
        });
    }

    resp
}

pub(crate) fn agrupar_avisos_gastos(
    faltantes: &[TasaFaltanteGasto],
) -> Result<Vec<TasasFaltantesMes>, ErrorDominio> {
    let mut tasas = Vec::new();

    // Pasamos las fechas del informe de gastos al mismo formato
    for t in faltantes {
        let fecha = NaiveDate::parse_from_str(&t.fecha, "%Y-%m-%d").map_err(|_| error_libro())?;

        tasas.push(TasaFaltanteInforme {
            origen: t.origen.clone(),
            destino: t.destino.clone(),
            fecha,
            mensaje: t.mensaje.clone(),
        });
    }

    Ok(agrupar_tasas(tasas))
}

fn agregar_aviso_presupuesto(
    id: &str,
    presupuesto: Option<&PresupuestoEnInforme>,
    resp: &mut Vec<TasasFaltantesPresupuesto>,
) -> Result<(), ErrorDominio> {
    if let Some(p) = presupuesto {
        if let ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes, ..
        } = &p.resultado
        {
            let meses = agrupar_avisos_gastos(tasas_faltantes)?;
            resp.push(TasasFaltantesPresupuesto {
                categoria_id: id.to_string(),
                meses,
            });
        }
    }

    Ok(())
}

pub(crate) fn avisos_presupuestos(
    informe: &InformeGastosPorCategoria,
) -> Result<Vec<TasasFaltantesPresupuesto>, ErrorDominio> {
    let mut resp = Vec::new();

    // Los avisos del presupuesto van aparte de los gastos
    for cat in &informe.categorias {
        agregar_aviso_presupuesto(&cat.categoria_id, cat.presupuesto.as_ref(), &mut resp)?;

        for sub in &cat.subcategorias {
            agregar_aviso_presupuesto(&sub.categoria_id, sub.presupuesto.as_ref(), &mut resp)?;
        }
    }

    Ok(resp)
}

impl DatosPatrimonioMensual {
    pub fn tasas_faltantes_por_mes(&self) -> Vec<TasasFaltantesMes> {
        let mut tasas = Vec::new();

        // Solo tomamos los cierres de meses completos
        for cierre in &self.cierres {
            tasas.extend_from_slice(&cierre.valoracion.tasas_faltantes);
        }

        agrupar_tasas(tasas)
    }
}

impl DatosEvolucionMensual {
    pub fn tasas_faltantes_por_mes(&self) -> Vec<TasasFaltantesMes> {
        let mut tasas = Vec::new();

        for mes in &self.meses {
            tasas.extend_from_slice(&mes.tasas_faltantes);
        }

        agrupar_tasas(tasas)
    }
}
