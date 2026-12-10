
use crate::{
    DatosInformes, ErrorDominio, FiltroInforme, MovimientoInforme, RangoFechasInforme,
    TipoMovimiento, buscar_moneda_en, convertir_monto_a_base, sumar_exacto,
};
use chrono::{Datelike, Duration, NaiveDate};
use rust_decimal::Decimal;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TotalesEvolucion {
    pub ingresos: Decimal,
    pub gastos: Decimal,
    pub neto: Decimal,
}

impl TotalesEvolucion {
    fn agregar(&mut self, tipo: &TipoMovimiento, monto: Decimal) -> Result<(), ErrorDominio> {
        match tipo {
            TipoMovimiento::Ingreso => {
                self.ingresos = sumar_exacto(self.ingresos, monto)?;
            }
            TipoMovimiento::Gasto => {
                self.gastos = sumar_exacto(self.gastos, monto)?;
            }
        }

        self.neto = sumar_exacto(self.ingresos, -self.gastos)?;
        Ok(())
    }
}

pub type TasaFaltanteEvolucion = crate::TasaFaltanteInforme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MesEvolucion {
    pub mes: String,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    pub cantidad_movimientos: usize,
    pub por_moneda: BTreeMap<String, TotalesEvolucion>,
    pub totales_en_base: Option<TotalesEvolucion>,
    pub tasas_faltantes: Vec<TasaFaltanteEvolucion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosEvolucionMensual {
    pub moneda_base: String,
    pub decimales_base: u32,
    pub meses: Vec<MesEvolucion>,
    pub totales_en_base: Option<TotalesEvolucion>,
}

fn numero_mes(fecha: NaiveDate) -> i32 {
    fecha.year() * 12 + fecha.month0() as i32
}

fn preparar_meses(
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Vec<MesEvolucion> {
    let mut meses = Vec::new();
    let mut dia = desde;

    // Incluimos tambien los meses que no tienen movimientos
    while dia <= hasta {
        let fin = RangoFechasInforme::mes_en_curso(dia).hasta.min(hasta);
        meses.push(MesEvolucion {
            mes: dia.format("%Y-%m").to_string(),
            desde: dia,
            hasta: fin,
            cantidad_movimientos: 0,
            por_moneda: BTreeMap::new(),
            totales_en_base: Some(TotalesEvolucion::default()),
            tasas_faltantes: Vec::new(),
        });

        if fin == hasta {
            break;
        }
        dia = fin + Duration::days(1);
    }

    meses
}

fn valorar_movimiento(
    datos: &DatosInformes,
    mov: &MovimientoInforme,
    moneda: &str,
) -> Result<Decimal, ErrorDominio> {
    let base = &datos.datos_gastos.moneda_base;
    if moneda == base || mov.monto_vigente == Decimal::ZERO {
        return Ok(mov.monto_vigente);
    }

    let historial = &datos.datos_gastos.historial_valoraciones;
    let aplicada = historial.buscar_movimiento(&mov.id, moneda, mov.fecha, base)?;
    let tasas = match &aplicada.tasa {
        Some(tasa) => std::slice::from_ref(tasa),
        None => &[],
    };
    let (valor, _, _) = convertir_monto_a_base(
        mov.monto_vigente, moneda, base, mov.fecha, tasas,
    )?;
    Ok(valor)
}

pub fn calcular_evolucion_mensual(
    datos: &DatosInformes,
    desde: NaiveDate,
    hasta: NaiveDate,
    hoy: NaiveDate,
) -> Result<DatosEvolucionMensual, ErrorDominio> {
    let filtro = FiltroInforme::nuevo(RangoFechasInforme { desde, hasta }, None, hoy)?;

    calcular_evolucion_mensual_filtrada(datos, &filtro)
}

pub fn calcular_evolucion_mensual_filtrada(
    datos: &DatosInformes,
    filtro: &FiltroInforme,
) -> Result<DatosEvolucionMensual, ErrorDominio> {
    filtro.validar_cuenta(datos)?;

    let rango = filtro.rango();
    let desde = rango.desde;
    let hasta = rango.hasta;

    let base = &datos.datos_gastos.moneda_base;
    let decimales_base = buscar_moneda_en(base, &datos.datos_gastos.monedas)?.decimales;
    let mut meses = preparar_meses(desde, hasta);
    let primero = numero_mes(desde);

    for cta in &datos.cuentas {
        // Solo revisamos los movimientos de la cuenta elegida
        if !filtro.incluye_cuenta(&cta.id) {
            continue;
        }
        for mov in &cta.movimientos {
            // El monto vigente ya tiene los ajustes del movimiento
            if mov.es_ajuste || !filtro.incluye_fecha(mov.fecha) {
                continue;
            }
            // No contamos lo que se mueve entre cuentas propias
            let tipo = match &mov.tipo_original {
                Some(t) => t,
                None => continue,
            };
            let pos = (numero_mes(mov.fecha) - primero) as usize;
            let mes = &mut meses[pos];
            mes.cantidad_movimientos += 1;

            let subtotal = mes.por_moneda.entry(cta.moneda.clone()).or_default();
            subtotal.agregar(tipo, mov.monto_vigente)?;

            match valorar_movimiento(datos, mov, &cta.moneda) {
                Ok(valor) => {
                    if let Some(total) = &mut mes.totales_en_base {
                        total.agregar(tipo, valor)?;
                    }
                }
                Err(e) if e.campo == "tasa" => {
                    mes.totales_en_base = None;
                    mes.tasas_faltantes.push(TasaFaltanteEvolucion {
                        origen: cta.moneda.clone(),
                        destino: base.clone(),
                        fecha: mov.fecha,
                        mensaje: e.mensaje,
                    });
                }
                Err(e) => return Err(e),
            }
        }
    }

    let mut total = Some(TotalesEvolucion::default());
    for mes in &mut meses {
        // No repetimos el aviso si varios movimientos necesitan la misma tasa
        mes.tasas_faltantes.sort();
        mes.tasas_faltantes.dedup();

        if mes.totales_en_base.is_none() {
            total = None;
        }
        if let (Some(acum), Some(t)) = (&mut total, &mes.totales_en_base) {
            acum.agregar(&TipoMovimiento::Ingreso, t.ingresos)?;
            acum.agregar(&TipoMovimiento::Gasto, t.gastos)?;
        }
    }

    Ok(DatosEvolucionMensual {
        moneda_base: base.clone(),
        decimales_base,
        meses,
        totales_en_base: total,
    })
}
