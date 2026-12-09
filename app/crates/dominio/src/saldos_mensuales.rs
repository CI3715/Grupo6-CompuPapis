use crate::{
    DatosInformes, ErrorDominio, Moneda, RangoFechasInforme, TasaCambio,
    TipoCuenta, sumar_exacto,
};
use chrono::{Datelike, Duration, NaiveDate};
use rust_decimal::Decimal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaldoCuentaMensual {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: String,
    pub saldo: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CierreSaldosMensual {
    pub fecha: NaiveDate,
    pub cuentas: Vec<SaldoCuentaMensual>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DatosPatrimonioMensual {
    pub moneda_base: String,
    pub monedas: Vec<Moneda>,
    pub tasas: Vec<TasaCambio>,
    pub cierres: Vec<CierreSaldosMensual>,
}

pub fn calcular_saldos_mensuales(
    datos: &DatosInformes,
    desde: NaiveDate,
    hasta: NaiveDate,
    hoy: NaiveDate,
) -> Result<DatosPatrimonioMensual, ErrorDominio> {

    if desde > hasta {
        return Err(ErrorDominio::nuevo("desde", "La fecha inicial es mayor que la final."));
    }

    if hasta > hoy {
        return Err(ErrorDominio::nuevo("hasta", "La fecha no puede ser futura."));
    }

    if desde.year() < 1 || hasta.year() > 9999 {
        return Err(ErrorDominio::nuevo("fecha", "Rango de fechas no válido."));
    }

    let mut resp = DatosPatrimonioMensual {
        moneda_base: datos.datos_gastos.moneda_base.clone(),
        monedas: datos.datos_gastos.monedas.clone(),
        tasas: datos.datos_gastos.tasas.clone(),
        cierres: Vec::new(),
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
        });

        if fecha == hasta {
            break;
        }

        dia = fecha + Duration::days(1);
    }

    if resp.cierres.is_empty() {
        return Ok(resp);
    }

    let fin = resp.cierres[resp.cierres.len() - 1].fecha;

    for cta in &datos.cuentas {
        if cta.fecha_creacion > fin {
            continue;
        }

        let mut movs = Vec::new();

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

    return Ok(resp);
}