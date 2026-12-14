use crate::proyeccion::EstadoCuentaInterno;
use crate::{
    ErrorDominio, EventoLibro, Moneda, Monto, MovimientoVista, buscar_moneda_en, error_libro,
    id_derivado_evento_servidor, sumar_exacto,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasaTransferencia {
    #[serde(with = "rust_decimal::serde::str")]
    pub numerador: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub denominador: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosTransferenciaRegistrada {
    pub cuenta_origen: String,
    pub cuenta_destino: String,
    pub monto_origen: Monto,
    pub monto_destino: Monto,
    pub tasa: TasaTransferencia,
    pub fecha: String,
    pub nota: Option<String>,
}

fn error_transferencia() -> ErrorDominio {
    ErrorDominio::nuevo("transferencia", "Los datos de la transferencia no cuadran.")
}

fn revisar_monto(
    monto: &Monto,
    cta: &EstadoCuentaInterno,
    monedas: &[Moneda],
) -> Result<Decimal, ErrorDominio> {
    if monto.moneda() != cta.moneda {
        return Err(error_transferencia());
    }

    let moneda = buscar_moneda_en(&cta.moneda, monedas)?;
    let dato = Monto::desde_str_con_moneda(&monto.cantidad().to_string(), &moneda, "monto", false)?;

    Ok(dato.cantidad())
}

// No aceptamos un producto deba perder decimales
fn producto_exacto(a: Decimal, b: Decimal) -> Result<Decimal, ErrorDominio> {
    let a = a.normalize();
    let b = b.normalize();

    let mantisa = a
        .mantissa()
        .checked_mul(b.mantissa())
        .ok_or_else(error_transferencia)?;

    if a.scale() + b.scale() > 28 || mantisa > Decimal::MAX.mantissa() {
        return Err(error_transferencia());
    }

    a.checked_mul(b).ok_or_else(error_transferencia)
}

fn guardar_parte(
    cta: &mut EstadoCuentaInterno,
    id: String,
    otra: String,
    d: &DatosTransferenciaRegistrada,
    cant: Decimal,
    moneda: &Moneda,
) -> Result<(), ErrorDominio> {
    cta.transferencias = sumar_exacto(cta.transferencias, cant)?;

    let dec = moneda.decimales as usize;

    cta.movimientos.push(MovimientoVista {
        id,
        fecha: d.fecha.clone(),
        tipo: "transferencia".into(),
        categoria: "Transferencia".into(),
        categoria_id: None,
        nota: d.nota.clone(),
        monto: format!("{:.*}", dec, cant),
        monto_vigente: format!("{:.*}", dec, cant.abs()),
        corregido: false,
        es_ajuste: false,
        referencia_id: Some(otra),
        es_gasto_de_grupo: false,
        fecha_naive: crate::proyeccion::parse_fecha_iso(&d.fecha),
        monto_num: cant,
        monto_vigente_num: cant.abs(),
    });

    cta.saldo_actual()?;

    Ok(())
}

pub(crate) fn aplicar_transferencia(
    ev: &EventoLibro,
    cuentas: &mut HashMap<String, EstadoCuentaInterno>,
    monedas: &[Moneda],
    ids: &mut HashSet<String>,
) -> Result<(), ErrorDominio> {
    let d: DatosTransferenciaRegistrada =
        serde_json::from_str(&ev.datos_json).map_err(|_| error_transferencia())?;

    // No podemos transferir a la misma cuenta
    if d.cuenta_origen == d.cuenta_destino
        || ev.id.trim().is_empty()
        || ev.dispositivo_origen.trim().is_empty()
    {
        return Err(error_transferencia());
    }

    let origen = cuentas.get(&d.cuenta_origen).ok_or_else(error_libro)?;
    let destino = cuentas.get(&d.cuenta_destino).ok_or_else(error_libro)?;

    let dia = NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").map_err(|_| error_transferencia())?;

    if dia.format("%Y-%m-%d").to_string() != d.fecha
        || d.fecha < origen.fecha_minima_transferencia
        || d.fecha < destino.fecha_minima_transferencia
    {
        return Err(error_transferencia());
    }

    let sale = revisar_monto(&d.monto_origen, origen, monedas)?;
    let entra = revisar_monto(&d.monto_destino, destino, monedas)?;

    let num = d.tasa.numerador;
    let den = d.tasa.denominador;

    // Si las monedas son iguales sale y entra lo mismo
    if num <= Decimal::ZERO
        || den <= Decimal::ZERO
        || (origen.moneda == destino.moneda && (sale != entra || num != den))
    {
        return Err(error_transferencia());
    }

    // Comparamos los montos sin dividir ni redondear la tasa
    let a = producto_exacto(sale, num)?;
    let b = producto_exacto(entra, den)?;

    if a != b {
        return Err(error_transferencia());
    }

    let moneda_o = buscar_moneda_en(&origen.moneda, monedas)?;
    let moneda_d = buscar_moneda_en(&destino.moneda, monedas)?;

    let id_o = id_derivado_evento_servidor("cuentas-claras:transferencia-origen", &ev.id);
    let id_d = id_derivado_evento_servidor("cuentas-claras:transferencia-destino", &ev.id);

    if !ids.insert(id_o.clone()) || !ids.insert(id_d.clone()) {
        return Err(error_transferencia());
    }

    // El mismo evento resta de una cuenta y suma en la otra
    let cta = cuentas.get_mut(&d.cuenta_origen).ok_or_else(error_libro)?;
    // Si tenemos una transferencia vieja sabemos que la cuenta ya existia ese dia
    if d.fecha < cta.fecha_creacion {
        cta.fecha_creacion = d.fecha.clone();
    }
    guardar_parte(cta, id_o.clone(), id_d.clone(), &d, -sale, &moneda_o)?;

    let cta = cuentas.get_mut(&d.cuenta_destino).ok_or_else(error_libro)?;
    if d.fecha < cta.fecha_creacion {
        cta.fecha_creacion = d.fecha.clone();
    }
    guardar_parte(cta, id_d, id_o, &d, entra, &moneda_d)?;

    Ok(())
}
