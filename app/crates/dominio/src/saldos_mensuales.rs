use crate::{
    DatosInformes, ErrorDominio, FiltroInforme, Moneda, RangoFechasInforme, TasaCambio,
    TipoCuenta, ValoracionCierre, buscar_moneda_en, sumar_exacto,
};
use crate::valoracion_patrimonio::valorar_cierre;
use chrono::{Duration, NaiveDate};
use rust_decimal::Decimal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaldoCuentaMensual {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: String,
    pub saldo: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CierreSaldosMensual {
    pub fecha: NaiveDate,
    pub cuentas: Vec<SaldoCuentaMensual>,
    pub valoracion: ValoracionCierre,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DatosPatrimonioMensual {
    pub moneda_base: String,
    pub monedas: Vec<Moneda>,
    pub tasas: Vec<TasaCambio>,
    pub cierres: Vec<CierreSaldosMensual>,
    pub saldo_al_final: CierreSaldosMensual,
}

pub fn calcular_saldos_mensuales(
    datos: &DatosInformes,
    desde: NaiveDate,
    hasta: NaiveDate,
    hoy: NaiveDate,
) -> Result<DatosPatrimonioMensual, ErrorDominio> {

    let filtro = FiltroInforme::nuevo(RangoFechasInforme { desde, hasta }, None, hoy)?;

    calcular_saldos_mensuales_filtrados(datos, &filtro)
}

pub fn calcular_saldos_mensuales_filtrados(
    datos: &DatosInformes,
    filtro: &FiltroInforme,
) -> Result<DatosPatrimonioMensual, ErrorDominio> {
    filtro.validar_cuenta(datos)?;

    let rango = filtro.rango();
    let desde = rango.desde;
    let hasta = rango.hasta;

    let mut resp = DatosPatrimonioMensual {
        moneda_base: datos.datos_gastos.moneda_base.clone(),
        monedas: datos.datos_gastos.monedas.clone(),
        tasas: datos.datos_gastos.tasas.clone(),
        cierres: Vec::new(),
        saldo_al_final: CierreSaldosMensual {
            fecha: hasta,
            cuentas: Vec::new(),
            valoracion: ValoracionCierre::default(),
        },
    };

    let mut dia = desde;

    // Guardamos el último día de cada mes
    while dia <= hasta {
        let fecha = RangoFechasInforme::mes_en_curso(dia).hasta;

        if fecha > hasta {
            break;
        }

        resp.cierres.push(CierreSaldosMensual {
            fecha,
            cuentas: Vec::new(),
            valoracion: ValoracionCierre::default(),
        });

        if fecha == hasta {
            break;
        }

        dia = fecha + Duration::days(1);
    }

    // Calculamos tambien el saldo de la fecha final aunque no cierre el mes
    let falta_cierre = resp.cierres.last().map(|m| m.fecha) != Some(hasta);

    if falta_cierre {
        resp.cierres.push(CierreSaldosMensual {
            fecha: hasta,
            cuentas: Vec::new(),
            valoracion: ValoracionCierre::default(),
        });
    }

    let fin = hasta;

    for cta in &datos.cuentas {
        if !filtro.incluye_cuenta(&cta.id) || cta.fecha_creacion > fin {
            continue;
        }

        let mut movs = Vec::new();
        // Los movimientos anteriores al rango tambien afectan el saldo
        for mov in &cta.movimientos {
            if mov.fecha <= fin {
                movs.push(mov);
            }
        }

        movs.sort_by_key(|m| m.fecha);

        let mut saldo = cta.saldo_inicial;
        let mut i = 0;

        // Sacamos el saldo de cada mes
        for mes in &mut resp.cierres {
            if mes.fecha < cta.fecha_creacion {
                continue;
            }

            while i < movs.len() && movs[i].fecha <= mes.fecha {
                saldo = sumar_exacto(saldo, movs[i].monto)?;
                i = i + 1;
            }

            let dato = SaldoCuentaMensual {
                cuenta_id: cta.id.clone(),
                nombre: cta.nombre.clone(),
                tipo: cta.tipo.clone(),
                moneda: cta.moneda.clone(),
                saldo,
            };

            mes.cuentas.push(dato);
        }
    }

    let base = buscar_moneda_en(&resp.moneda_base, &resp.monedas)?;

    // Valoramos cada cierre con las tasas de ese dia
    for mes in &mut resp.cierres {
        mes.valoracion = valorar_cierre(mes, &base, &resp.tasas)?;
    }
    // Separamos la fecha final de los cierres de meses completos
    if falta_cierre {
        resp.saldo_al_final = resp.cierres.pop().ok_or_else(crate::error_libro)?;
    } else if let Some(cierre) = resp.cierres.last() {
        resp.saldo_al_final = cierre.clone();
    }
    return Ok(resp);
}