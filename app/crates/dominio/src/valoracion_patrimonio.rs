use crate::{
    CierreSaldosMensual, ErrorDominio, Moneda, TasaCambio,
    convertir_monto_a_base, error_libro, sumar_exacto,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct SubtotalCierre {
    pub saldo: Decimal,
    pub en_base: Option<Decimal>,
    pub tasa: Option<TasaCambio>,
    pub inversa: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaFaltanteCierre {
    pub origen: String,
    pub destino: String,
    pub fecha: NaiveDate,
    pub mensaje: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValoracionCierre {
    pub por_cuenta: BTreeMap<String, Option<Decimal>>,
    pub por_moneda: BTreeMap<String, SubtotalCierre>,
    pub total_en_base: Option<Decimal>,
    pub tasas_faltantes: Vec<TasaFaltanteCierre>,
}

pub(crate) fn valorar_cierre(
    cierre: &CierreSaldosMensual,
    base: &Moneda,
    tasas: &[TasaCambio],
) -> Result<ValoracionCierre, ErrorDominio> {

    let mut resp = ValoracionCierre::default();
    let mut saldos = BTreeMap::new();

    // Juntamos los saldos de las cuentas que usan la misma moneda
    for cta in &cierre.cuentas {
        let saldo = saldos.entry(cta.moneda.clone()).or_insert(Decimal::ZERO);
        *saldo = sumar_exacto(*saldo, cta.saldo)?;
    }

    let mut total = Decimal::ZERO;

    // Pasamos los saldos a la moneda base
    for (moneda, saldo) in saldos {

        let mut dato = SubtotalCierre {
            saldo,
            en_base: None,
            tasa: None,
            inversa: false,
        };

        let conversion = convertir_monto_a_base(
            saldo, &moneda, &base.codigo, cierre.fecha, tasas,
        );

        match conversion {
            Ok((valor, tasa, inversa)) => {
                dato.en_base = Some(valor);
                dato.tasa = tasa;
                dato.inversa = inversa;

                total = sumar_exacto(total, valor)?;
            }
            Err(e) => {
                if e.campo != "tasa" {
                    return Err(e);
                }

                // Guardamos las tasas que nos faltan
                let faltante = TasaFaltanteCierre {
                    origen: moneda.clone(),
                    destino: base.codigo.clone(),
                    fecha: cierre.fecha,
                    mensaje: e.mensaje,
                };

                resp.tasas_faltantes.push(faltante);
            }
        }

        resp.por_moneda.insert(moneda, dato);
    }

    // Sacamos el valor de cada cuenta con la tasa que usamos antes
    for cta in &cierre.cuentas {

        let dato = match resp.por_moneda.get(&cta.moneda) {
            Some(d) => d,
            None => return Err(error_libro()),
        };

        let mut valor = None;

        if dato.en_base.is_some() {

            let tasas = match &dato.tasa {
                Some(t) => std::slice::from_ref(t),
                None => &[],
            };

            let (monto, _, _) = convertir_monto_a_base(
                cta.saldo, &cta.moneda, &base.codigo, cierre.fecha, tasas,
            )?;

            valor = Some(monto);
        }

        resp.por_cuenta.insert(cta.cuenta_id.clone(), valor);
    }

    // Solo sacamos el total si tenemos todas las tasas
    if resp.tasas_faltantes.is_empty() {
        let monto = total.round_dp(base.decimales);
        resp.total_en_base = Some(monto);
    }

    Ok(resp)
}