use crate::{
    CierreSaldosMensual, DatosEvolucionMensual, DatosInformes, ErrorDominio, FiltroInforme,
    InformeGastosPorCategoria, RangoFechasInforme, TotalesEvolucion,
    calcular_evolucion_mensual_filtrada, calcular_gastos_por_categoria_filtrada,
    calcular_saldos_mensuales_filtrados, sumar_exacto,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FilaComparacion {
    pub nombre: String,
    pub moneda: String,
    pub primero: Option<String>,
    pub segundo: Option<String>,
    pub diferencia: Option<String>,
    pub porcentaje: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct AvisoTasaPeriodo {
    pub origen: String,
    pub destino: String,
    pub fecha: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ResumenPeriodo {
    pub desde: String,
    pub hasta: String,
    pub dias: i64,
    pub meses: usize,
    pub movimientos: usize,
    pub cuentas: usize,
    pub faltantes: Vec<AvisoTasaPeriodo>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BarraComparacion {
    pub nombre: String,
    pub primero: String,
    pub segundo: String,
    pub ancho1: String,
    pub ancho2: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DatosComparacion {
    pub moneda_base: String,
    pub periodo1: ResumenPeriodo,
    pub periodo2: ResumenPeriodo,
    pub resumen: Vec<FilaComparacion>,
    pub promedios: Vec<FilaComparacion>,
    pub por_moneda: Vec<FilaComparacion>,
    pub categorias: Vec<FilaComparacion>,
    pub barras: Vec<BarraComparacion>,
}

struct Periodo {
    resumen: ResumenPeriodo,
    evolucion: DatosEvolucionMensual,
    cierre: CierreSaldosMensual,
    gastos: InformeGastosPorCategoria,
    por_moneda: BTreeMap<String, TotalesEvolucion>,
}

fn diferencia(a: Option<Decimal>, b: Option<Decimal>) -> Result<Option<Decimal>, ErrorDominio> {
    if let (Some(a), Some(b)) = (a, b) {
        return Ok(Some(sumar_exacto(b, -a)?));
    }

    Ok(None)
}

fn fila(
    nombre: &str,
    moneda: &str,
    a: Option<Decimal>,
    b: Option<Decimal>,
) -> Result<FilaComparacion, ErrorDominio> {
    let dif = diferencia(a, b)?;
    let mut porcentaje = None;

    // Solo sacamos el porcentaje si tenemos un valor con el cual comparar
    if let (Some(a), Some(dif)) = (a, dif) {
        if a != Decimal::ZERO {
            porcentaje = dif
                .checked_div(a.abs())
                .and_then(|v| v.checked_mul(Decimal::from(100)))
                .map(|v| v.round_dp(2).to_string());
        }
    }

    Ok(FilaComparacion {
        nombre: nombre.to_string(),
        moneda: moneda.to_string(),
        primero: a.map(|v| v.to_string()),
        segundo: b.map(|v| v.to_string()),
        diferencia: dif.map(|v| v.to_string()),
        porcentaje,
    })
}

fn sacar_periodo(
    datos: &DatosInformes,
    filtro: &FiltroInforme,
    hoy: NaiveDate,
) -> Result<Periodo, ErrorDominio> {
    let rango = filtro.rango();

    // Sacamos los ingresos y gastos del periodo
    let evolucion = calcular_evolucion_mensual_filtrada(datos, filtro)?;

    // Para el patrimonio solo necesitamos el saldo de la fecha final
    let filtro_cierre = FiltroInforme::nuevo(
        RangoFechasInforme {
            desde: rango.hasta,
            hasta: rango.hasta,
        },
        filtro.cuenta_id(),
        hoy,
    )?;

    let patrimonio = calcular_saldos_mensuales_filtrados(datos, &filtro_cierre)?;
    let cierre = patrimonio.saldo_al_final;

    let gastos = calcular_gastos_por_categoria_filtrada(datos, filtro, hoy)?.informe;

    let mut movimientos = 0;
    let mut faltantes = Vec::new();
    let mut por_moneda: BTreeMap<String, TotalesEvolucion> = BTreeMap::new();

    // Recorremos los meses y juntamos los montos de una misma moneda
    for mes in &evolucion.meses {
        movimientos += mes.cantidad_movimientos;

        for (moneda, t) in &mes.por_moneda {
            let total = por_moneda.entry(moneda.clone()).or_default();

            total.ingresos = sumar_exacto(total.ingresos, t.ingresos)?;
            total.gastos = sumar_exacto(total.gastos, t.gastos)?;
            total.neto = sumar_exacto(total.ingresos, -total.gastos)?;
        }

        for t in &mes.tasas_faltantes {
            faltantes.push(AvisoTasaPeriodo {
                origen: t.origen.clone(),
                destino: t.destino.clone(),
                fecha: t.fecha.to_string(),
            });
        }
    }

    // Tambien revisamos si faltaron tasas para sacar el patrimonio
    for t in &cierre.valoracion.tasas_faltantes {
        faltantes.push(AvisoTasaPeriodo {
            origen: t.origen.clone(),
            destino: t.destino.clone(),
            fecha: t.fecha.to_string(),
        });
    }

    for t in &gastos.tasas_faltantes {
        faltantes.push(AvisoTasaPeriodo {
            origen: t.origen.clone(),
            destino: t.destino.clone(),
            fecha: t.fecha.clone(),
        });
    }

    faltantes.sort();
    faltantes.dedup();

    let resumen = ResumenPeriodo {
        desde: rango.desde.to_string(),
        hasta: rango.hasta.to_string(),
        dias: (rango.hasta - rango.desde).num_days() + 1,
        meses: evolucion.meses.len(),
        movimientos,
        cuentas: cierre.cuentas.len(),
        faltantes,
    };

    Ok(Periodo {
        resumen,
        evolucion,
        cierre,
        gastos,
        por_moneda,
    })
}

fn patrimonio(p: &Periodo) -> Option<Decimal> {
    if p.cierre.cuentas.is_empty() {
        return None;
    }

    p.cierre.valoracion.total_en_base
}

fn saldo_moneda(p: &Periodo, moneda: &str) -> Option<Decimal> {
    if p.cierre.cuentas.is_empty() {
        return None;
    }

    match p.cierre.valoracion.por_moneda.get(moneda) {
        Some(dato) => Some(dato.saldo),
        None => Some(Decimal::ZERO),
    }
}

fn promedio(valor: Option<Decimal>, n: usize, decimales: u32) -> Option<Decimal> {
    if n == 0 {
        return None;
    }

    valor
        .and_then(|v| v.checked_div(Decimal::from(n as u64)))
        .map(|v| v.round_dp(decimales))
}

fn comparar_monedas(a: &Periodo, b: &Periodo) -> Result<Vec<FilaComparacion>, ErrorDominio> {
    let mut monedas = BTreeSet::new();
    let mut filas = Vec::new();

    // Vemos todas las monedas que aparecen en los 2 periodos
    monedas.extend(a.por_moneda.keys().cloned());
    monedas.extend(b.por_moneda.keys().cloned());
    monedas.extend(a.cierre.valoracion.por_moneda.keys().cloned());
    monedas.extend(b.cierre.valoracion.por_moneda.keys().cloned());

    for moneda in monedas {
        let t1 = a.por_moneda.get(&moneda).cloned().unwrap_or_default();
        let t2 = b.por_moneda.get(&moneda).cloned().unwrap_or_default();

        filas.push(fila(
            "Ingresos",
            &moneda,
            Some(t1.ingresos),
            Some(t2.ingresos),
        )?);

        filas.push(fila("Gastos", &moneda, Some(t1.gastos), Some(t2.gastos))?);

        filas.push(fila("Neto", &moneda, Some(t1.neto), Some(t2.neto))?);

        filas.push(fila(
            "Patrimonio",
            &moneda,
            saldo_moneda(a, &moneda),
            saldo_moneda(b, &moneda),
        )?);
    }

    Ok(filas)
}

fn comparar_categorias(
    a: &Periodo,
    b: &Periodo,
    moneda: &str,
) -> Result<Vec<FilaComparacion>, ErrorDominio> {
    let mut categorias = BTreeMap::new();

    // Guardamos los gastos por categoria del primer periodo
    for c in &a.gastos.categorias {
        if c.cantidad_gastos == 0 {
            continue;
        }

        categorias.insert(
            c.categoria_id.clone(),
            (
                c.categoria_nombre.clone(),
                c.total_en_base.as_ref().map(|m| m.cantidad()),
                Some(Decimal::ZERO),
            ),
        );
    }

    // Ahora agregamos los gastos del segundo periodo
    for c in &b.gastos.categorias {
        if c.cantidad_gastos == 0 {
            continue;
        }

        let dato = categorias.entry(c.categoria_id.clone()).or_insert((
            c.categoria_nombre.clone(),
            Some(Decimal::ZERO),
            Some(Decimal::ZERO),
        ));

        dato.0 = c.categoria_nombre.clone();
        dato.2 = c.total_en_base.as_ref().map(|m| m.cantidad());
    }

    let mut filas = Vec::new();

    for (_, (nombre, v1, v2)) in categorias {
        let dif = diferencia(v1, v2)?;
        let dato = fila(&nombre, moneda, v1, v2)?;

        filas.push((dif, dato));
    }

    // Ponemos primero las categorias donde mas aumentaron los gastos
    filas.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.nombre.cmp(&b.1.nombre)));

    Ok(filas.into_iter().map(|(_, dato)| dato).collect())
}

fn ancho(valor: Decimal, maximo: Decimal) -> Result<String, ErrorDominio> {
    if maximo == Decimal::ZERO {
        return Ok("0".to_string());
    }

    let resp = valor
        .abs()
        .checked_div(maximo)
        .and_then(|v| v.checked_mul(Decimal::from(100)))
        .ok_or_else(|| ErrorDominio::nuevo("monto", "No se pudo preparar la grafica."))?;

    Ok(resp.round_dp(2).to_string())
}

fn preparar_barras(
    a: Option<&TotalesEvolucion>,
    b: Option<&TotalesEvolucion>,
) -> Result<Vec<BarraComparacion>, ErrorDominio> {
    let mut barras = Vec::new();

    // Si falta una tasa no dibujamos una comparacion con montos incompletos
    if let (Some(a), Some(b)) = (a, b) {
        let mut maximo = Decimal::ZERO;

        for valor in [a.ingresos, b.ingresos, a.gastos, b.gastos] {
            if valor.abs() > maximo {
                maximo = valor.abs();
            }
        }

        let datos = [
            ("Ingresos", a.ingresos, b.ingresos),
            ("Gastos", a.gastos, b.gastos),
        ];

        for (nombre, v1, v2) in datos {
            barras.push(BarraComparacion {
                nombre: nombre.to_string(),
                primero: v1.to_string(),
                segundo: v2.to_string(),
                ancho1: ancho(v1, maximo)?,
                ancho2: ancho(v2, maximo)?,
            });
        }
    }

    Ok(barras)
}

pub fn calcular_comparacion_periodos(
    datos: &DatosInformes,
    filtro1: &FiltroInforme,
    filtro2: &FiltroInforme,
    hoy: NaiveDate,
) -> Result<DatosComparacion, ErrorDominio> {
    if filtro1.cuenta_id() != filtro2.cuenta_id() {
        return Err(ErrorDominio::nuevo(
            "cuenta",
            "Los periodos deben usar la misma cuenta.",
        ));
    }

    let a = sacar_periodo(datos, filtro1, hoy)?;
    let b = sacar_periodo(datos, filtro2, hoy)?;

    let moneda = a.evolucion.moneda_base.clone();
    let decimales = a.evolucion.decimales_base;

    let t1 = a.evolucion.totales_en_base.as_ref();
    let t2 = b.evolucion.totales_en_base.as_ref();

    let ingresos1 = t1.map(|t| t.ingresos);
    let ingresos2 = t2.map(|t| t.ingresos);

    let gastos1 = t1.map(|t| t.gastos);
    let gastos2 = t2.map(|t| t.gastos);

    let neto1 = t1.map(|t| t.neto);
    let neto2 = t2.map(|t| t.neto);

    // Armamos el resumen con los valores de los 2 periodos
    let resumen = vec![
        fila("Ingresos", &moneda, ingresos1, ingresos2)?,
        fila("Gastos", &moneda, gastos1, gastos2)?,
        fila("Neto", &moneda, neto1, neto2)?,
        fila(
            "Patrimonio al cierre",
            &moneda,
            patrimonio(&a),
            patrimonio(&b),
        )?,
    ];

    let meses1 = a.resumen.meses;
    let meses2 = b.resumen.meses;

    // Sacamos el promedio por mes dentro de cada periodo
    let promedios = vec![
        fila(
            "Ingresos",
            &moneda,
            promedio(ingresos1, meses1, decimales),
            promedio(ingresos2, meses2, decimales),
        )?,
        fila(
            "Gastos",
            &moneda,
            promedio(gastos1, meses1, decimales),
            promedio(gastos2, meses2, decimales),
        )?,
        fila(
            "Neto",
            &moneda,
            promedio(neto1, meses1, decimales),
            promedio(neto2, meses2, decimales),
        )?,
    ];

    let por_moneda = comparar_monedas(&a, &b)?;
    let categorias = comparar_categorias(&a, &b, &moneda)?;
    let barras = preparar_barras(t1, t2)?;

    Ok(DatosComparacion {
        moneda_base: moneda,
        periodo1: a.resumen,
        periodo2: b.resumen,
        resumen,
        promedios,
        por_moneda,
        categorias,
        barras,
    })
}
