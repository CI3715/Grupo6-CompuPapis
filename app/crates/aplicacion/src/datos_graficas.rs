use crate::consultas_informes::{
    consultar_evolucion_mensual_filtrada, consultar_gastos_por_categoria_filtrados,
    consultar_saldos_mensuales_filtrados,
};
use chrono::NaiveDate;
use cuentas_claras_dominio::{
    CierreSaldosMensual, ErrorDominio, EstadoPresupuesto, PresupuestoEnInforme, RepositorioEventos,
    ResultadoAvancePresupuesto, TasaFaltanteInforme, TasasFaltantesMes,
};
use serde_json::{Value, json};

fn avisos(tasas: &[TasaFaltanteInforme]) -> Vec<Value> {
    let mut resp = Vec::new();

    for t in tasas {
        resp.push(json!({
            "origen": t.origen,
            "destino": t.destino,
            "fecha": t.fecha.to_string(),
            "mensaje": t.mensaje,
        }));
    }

    resp
}

fn avisos_por_mes(meses: &[TasasFaltantesMes]) -> Vec<Value> {
    let mut resp = Vec::new();

    for mes in meses {
        resp.push(json!({
            "mes": mes.mes,
            "faltantes": avisos(&mes.tasas_faltantes),
        }));
    }

    resp
}

fn punto(cierre: &CierreSaldosMensual) -> Value {
    let faltantes = avisos(&cierre.valoracion.tasas_faltantes);

    json!({
        "mes": cierre.fecha.format("%Y-%m").to_string(),
        "fecha": cierre.fecha.to_string(),
        "valor": cierre.valoracion.total_en_base.map(|m| m.to_string()),
        "tasaFaltante": faltantes.first(),
        "faltantes": faltantes,
    })
}

pub fn consultar_grafica_patrimonio<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<Value, ErrorDominio> {
    let datos = consultar_saldos_mensuales_filtrados(repo, desde, hasta, cuenta_id, hoy)?;
    let mut evolucion = Vec::new();
    let mut sin_datos = datos.saldo_al_final.cuentas.is_empty();

    // Sacamos un punto por cada cierre de mes
    for mes in &datos.cierres {
        if !mes.cuentas.is_empty() {
            sin_datos = false;
        }

        evolucion.push(punto(mes));
    }

    let cierre = &datos.saldo_al_final;
    let mut cuentas = Vec::new();
    let mut monedas = Vec::new();

    // Guardamos tambien los saldos en la moneda de cada cuenta
    for cta in &cierre.cuentas {
        let valor = cierre
            .valoracion
            .por_cuenta
            .get(&cta.cuenta_id)
            .copied()
            .flatten();

        cuentas.push(json!({
            "id": cta.cuenta_id,
            "nombre": cta.nombre,
            "moneda": cta.moneda,
            "saldo": cta.saldo.to_string(),
            "valor": valor.map(|m| m.to_string()),
        }));
    }

    // Dejamos los subtotales y la tasa que se uso para cada moneda
    for (moneda, dato) in &cierre.valoracion.por_moneda {
        monedas.push(json!({
            "moneda": moneda,
            "saldo": dato.saldo.to_string(),
            "valor": dato.en_base.map(|m| m.to_string()),
            "tasa": dato.tasa,
            "inversa": dato.inversa,
        }));
    }

    // El saldo final va aparte porque el mes puede no haber terminado
    Ok(json!({
        "monedaBase": datos.moneda_base,
        "sinDatos": sin_datos,
        "evolucion": evolucion,
        "saldoAlFinal": punto(cierre),
        "porCuenta": cuentas,
        "porMoneda": monedas,
        "monedas": datos.monedas,
    }))
}

pub fn consultar_grafica_evolucion<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<Value, ErrorDominio> {
    let datos = consultar_evolucion_mensual_filtrada(repo, desde, hasta, cuenta_id, hoy)?;
    let mut meses = Vec::new();
    let mut sin_datos = true;

    // Un mes con movimientos sigue teniendo datos aunque falte una tasa
    for mes in &datos.meses {
        if mes.cantidad_movimientos > 0 {
            sin_datos = false;
        }

        let total = mes.totales_en_base.as_ref();
        let faltantes = avisos(&mes.tasas_faltantes);
        let mut monedas = Vec::new();

        // Si falta una tasa aun podemos mostrar los montos originales
        for (moneda, t) in &mes.por_moneda {
            monedas.push(json!({
                "moneda": moneda,
                "ingresos": t.ingresos.to_string(),
                "gastos": t.gastos.to_string(),
                "neto": t.neto.to_string(),
            }));
        }

        meses.push(json!({
            "mes": mes.mes,
            "desde": mes.desde.to_string(),
            "hasta": mes.hasta.to_string(),
            "cantidadMovimientos": mes.cantidad_movimientos,
            "ingresos": total.map(|t| t.ingresos.to_string()),
            "gastos": total.map(|t| t.gastos.to_string()),
            "neto": total.map(|t| t.neto.to_string()),
            "tasaFaltante": faltantes.first(),
            "faltantes": faltantes,
            "porMoneda": monedas,
        }));
    }

    // No volvemos a sumar los montos que ya calculo Rust
    let total = datos.totales_en_base.as_ref();

    Ok(json!({
        "monedaBase": datos.moneda_base,
        "decimalesBase": datos.decimales_base,
        "sinDatos": sin_datos,
        "totalIngresos": total.map(|t| t.ingresos.to_string()),
        "totalGastos": total.map(|t| t.gastos.to_string()),
        "totalNeto": total.map(|t| t.neto.to_string()),
        "meses": meses,
    }))
}

fn datos_presupuesto(p: Option<&PresupuestoEnInforme>, base: &str) -> Value {
    let Some(p) = p else {
        return Value::Null;
    };

    let mut limite = None;

    // No ponemos un limite en dolares en una grafica de euros
    if p.limite.moneda() == base {
        limite = Some(p.limite.cantidad().to_string());
    }

    let (estado, gastado, faltantes) = match &p.resultado {
        ResultadoAvancePresupuesto::Calculado {
            estado,
            gastado_en_base,
            ..
        } => {
            let estado = match estado {
                EstadoPresupuesto::EnOrden => "normal",
                EstadoPresupuesto::CercaDelLimite => "riesgo",
                EstadoPresupuesto::Excedido => "excedido",
            };

            (
                Some(estado),
                Some(gastado_en_base.cantidad().to_string()),
                Vec::new(),
            )
        }

        ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes, ..
        } => (None, None, tasas_faltantes.clone()),
    };

    json!({
        "valorEnBase": limite,
        "limite": p.limite.cantidad().to_string(),
        "moneda": p.limite.moneda(),
        "gastado": gastado,
        "estado": estado,
        "umbralAviso": p.umbral_aviso,
        "faltantes": faltantes,
    })
}

pub fn consultar_grafica_gastos<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<Value, ErrorDominio> {
    let datos = consultar_gastos_por_categoria_filtrados(repo, desde, hasta, cuenta_id, hoy)?;
    let informe = &datos.informe;
    let base = &informe.moneda_base;
    let mut categorias = Vec::new();

    // Dejamos cada subcategoria en la categoria que pertenece
    for cat in &informe.categorias {
        let mut subs = Vec::new();

        for sub in &cat.subcategorias {
            let p = datos_presupuesto(sub.presupuesto.as_ref(), base);

            subs.push(json!({
                "id": sub.categoria_id,
                "nombre": sub.categoria_nombre,
                "total": sub.total_en_base.as_ref().map(|m| m.cantidad().to_string()),
                "presupuesto": p["valorEnBase"],
                "estadoPresupuesto": p["estado"],
                "detallePresupuesto": p,
                "faltantes": sub.tasas_faltantes,
            }));
        }

        let p = datos_presupuesto(cat.presupuesto.as_ref(), base);

        categorias.push(json!({
            "id": cat.categoria_id,
            "nombre": cat.categoria_nombre,
            "total": cat.total_en_base.as_ref().map(|m| m.cantidad().to_string()),
            "presupuesto": p["valorEnBase"],
            "estadoPresupuesto": p["estado"],
            "detallePresupuesto": p,
            "subcategorias": subs,
            "faltantes": cat.tasas_faltantes,
        }));
    }

    let mut limites = Vec::new();

    // Si se consultan varios meses le dejamos los limites separados
    for mes in &datos.limites_por_mes {
        let mut presupuestos = Vec::new();

        for p in &mes.presupuestos {
            presupuestos.push(json!({
                "categoriaId": p.categoria_id,
                "limite": p.monto.cantidad().to_string(),
                "moneda": p.monto.moneda(),
                "umbralAviso": p.umbral_aviso,
            }));
        }

        limites.push(json!({
            "mes": mes.mes,
            "presupuestos": presupuestos,
        }));
    }

    // Los avisos de los presupuestos no hacen que el total de gastos sea nulo
    let mut pendientes = Vec::new();

    for p in &datos.tasas_faltantes_presupuestos {
        pendientes.push(json!({
            "categoriaId": p.categoria_id,
            "meses": avisos_por_mes(&p.meses),
        }));
    }

    Ok(json!({
        "monedaBase": base,
        "desde": informe.desde,
        "hasta": informe.hasta,
        "sinDatos": informe.cantidad_gastos == 0,
        "total": informe.total_general_en_base.as_ref().map(|m| m.cantidad().to_string()),
        "categorias": categorias,
        "faltantes": informe.tasas_faltantes,
        "faltantesPorMes": avisos_por_mes(&datos.tasas_faltantes_por_mes),
        "faltantesPresupuestos": pendientes,
        "limitesPorMes": limites,
        "presupuestosAplicables": informe.presupuestos_aplicables,
        "subtotalesPorMoneda": informe.subtotales_generales_por_moneda,
    }))
}
