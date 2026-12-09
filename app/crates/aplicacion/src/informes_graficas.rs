//! Adaptación del informe de gastos a los datos consumidos por las gráficas.
use cuentas_claras_dominio::{
    EstadoPresupuesto, InformeGastosPorCategoria, ResultadoAvancePresupuesto, TasaFaltanteGasto,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TasaFaltanteGrafica {
    origen: String,
    destino: String,
    fecha: String,
}

impl From<TasaFaltanteGasto> for TasaFaltanteGrafica {
    fn from(t: TasaFaltanteGasto) -> Self {
        Self {
            origen: t.origen,
            destino: t.destino,
            fecha: t.fecha,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubcategoriaGrafica {
    id: String,
    nombre: String,
    total: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoriaGrafica {
    id: String,
    nombre: String,
    total: Option<String>,
    presupuesto: Option<String>,
    estado_presupuesto: Option<&'static str>,
    subcategorias: Vec<SubcategoriaGrafica>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InformeGastosGrafica {
    moneda_base: String,
    total: Option<String>,
    categorias: Vec<CategoriaGrafica>,
    faltantes: Vec<TasaFaltanteGrafica>,
}

/// No calcula importes: conserva los valores y estados ya calculados por el dominio.
pub fn preparar_grafica_gastos(informe: InformeGastosPorCategoria) -> InformeGastosGrafica {
    let categorias = informe
        .categorias
        .into_iter()
        .map(|c| {
            let (presupuesto, estado_presupuesto) = match c.presupuesto {
                Some(p) => {
                    let estado = match p.resultado {
                        ResultadoAvancePresupuesto::Calculado { estado, .. } => {
                            Some(match estado {
                                EstadoPresupuesto::EnOrden => "normal",
                                EstadoPresupuesto::CercaDelLimite => "riesgo",
                                EstadoPresupuesto::Excedido => "excedido",
                            })
                        }
                        ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. } => None,
                    };
                    (Some(p.limite.cantidad().to_string()), estado)
                }
                None => (None, None),
            };
            CategoriaGrafica {
                id: c.categoria_id,
                nombre: c.categoria_nombre,
                total: c.total_en_base.map(|m| m.cantidad().to_string()),
                presupuesto,
                estado_presupuesto,
                subcategorias: c
                    .subcategorias
                    .into_iter()
                    .map(|s| SubcategoriaGrafica {
                        id: s.categoria_id,
                        nombre: s.categoria_nombre,
                        total: s.total_en_base.map(|m| m.cantidad().to_string()),
                    })
                    .collect(),
            }
        })
        .collect();
    InformeGastosGrafica {
        moneda_base: informe.moneda_base,
        total: informe
            .total_general_en_base
            .map(|m| m.cantidad().to_string()),
        categorias,
        faltantes: informe
            .tasas_faltantes
            .into_iter()
            .map(Into::into)
            .collect(),
    }
}

/// Datos mensuales en el contrato consumido por la interfaz de informes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PuntoPatrimonio {
    mes: String,
    valor: Option<String>,
    tasa_faltante: Option<TasaFaltanteGrafica>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InformePatrimonioGrafica {
    moneda_base: String,
    evolucion: Vec<PuntoPatrimonio>,
}

pub fn preparar_grafica_patrimonio(
    datos: cuentas_claras_dominio::DatosPatrimonioMensual,
) -> InformePatrimonioGrafica {
    InformePatrimonioGrafica {
        moneda_base: datos.moneda_base,
        evolucion: datos
            .cierres
            .into_iter()
            .map(|c| PuntoPatrimonio {
                mes: c.fecha.format("%Y-%m").to_string(),
                valor: c.valoracion.total_en_base.map(|m| m.to_string()),
                tasa_faltante: c.valoracion.tasas_faltantes.into_iter().next().map(|t| {
                    TasaFaltanteGrafica {
                        origen: t.origen,
                        destino: t.destino,
                        fecha: t.fecha.to_string(),
                    }
                }),
            })
            .collect(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MesEvolucionGrafica {
    mes: String,
    ingresos: Option<String>,
    gastos: Option<String>,
    neto: Option<String>,
    tasa_faltante: Option<TasaFaltanteGrafica>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InformeEvolucionGrafica {
    moneda_base: String,
    total_ingresos: Option<String>,
    total_gastos: Option<String>,
    total_neto: Option<String>,
    meses: Vec<MesEvolucionGrafica>,
}

pub fn preparar_grafica_evolucion(
    datos: cuentas_claras_dominio::DatosEvolucionMensual,
) -> InformeEvolucionGrafica {
    let decimales = datos.decimales_base;
    let importe = |v: rust_decimal::Decimal| format!("{:.*}", decimales as usize, v);
    let total = datos.totales_en_base;
    InformeEvolucionGrafica {
        moneda_base: datos.moneda_base,
        total_ingresos: total.as_ref().map(|t| importe(t.ingresos)),
        total_gastos: total.as_ref().map(|t| importe(t.gastos)),
        total_neto: total.as_ref().map(|t| importe(t.neto)),
        meses: datos
            .meses
            .into_iter()
            .map(|m| MesEvolucionGrafica {
                mes: m.mes,
                ingresos: m.totales_en_base.as_ref().map(|t| importe(t.ingresos)),
                gastos: m.totales_en_base.as_ref().map(|t| importe(t.gastos)),
                neto: m.totales_en_base.as_ref().map(|t| importe(t.neto)),
                tasa_faltante: m
                    .tasas_faltantes
                    .into_iter()
                    .next()
                    .map(|t| TasaFaltanteGrafica {
                        origen: t.origen,
                        destino: t.destino,
                        fecha: t.fecha.to_string(),
                    }),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cuentas_claras_dominio::{FilaCategoriaInforme, FilaSubcategoriaInforme, Monto};

    #[test]
    fn conserva_importes_subcategorias_y_tasas_faltantes() {
        let informe = InformeGastosPorCategoria {
            desde: "2026-01-01".into(),
            hasta: "2026-01-31".into(),
            cuenta_id: None,
            cuenta_nombre: None,
            moneda_base: "USD".into(),
            presupuestos_aplicables: true,
            total_general_en_base: None,
            subtotales_generales_por_moneda: vec![],
            cantidad_gastos: 2,
            tasas_faltantes: vec![TasaFaltanteGasto {
                origen: "EUR".into(),
                destino: "USD".into(),
                fecha: "2026-01-15".into(),
                mensaje: "Falta tasa".into(),
            }],
            categorias: vec![FilaCategoriaInforme {
                categoria_id: "c".into(),
                categoria_nombre: "Salud".into(),
                archivada: false,
                total_en_base: None,
                subtotales_por_moneda: vec![],
                cantidad_gastos: 2,
                tasas_faltantes: vec![],
                presupuesto: None,
                subcategorias: vec![FilaSubcategoriaInforme {
                    categoria_id: "s".into(),
                    categoria_nombre: "Farmacia".into(),
                    archivada: false,
                    total_en_base: Some(Monto::desde_str("12.34", "USD").unwrap()),
                    subtotales_por_moneda: vec![],
                    cantidad_gastos: 1,
                    tasas_faltantes: vec![],
                    presupuesto: None,
                }],
            }],
        };
        let json = serde_json::to_value(preparar_grafica_gastos(informe)).unwrap();
        assert!(json["total"].is_null());
        assert_eq!(json["faltantes"][0]["origen"], "EUR");
        assert_eq!(json["categorias"][0]["subcategorias"][0]["total"], "12.34");
        assert!(json["categorias"][0]["total"].is_null());
    }

    #[test]
    fn evolucion_serializa_montos_y_oculta_mes_sin_tasa() {
        use chrono::NaiveDate;
        use cuentas_claras_dominio::{
            DatosEvolucionMensual, MesEvolucion, TasaFaltanteEvolucion, TotalesEvolucion,
        };
        use std::collections::BTreeMap;
        let fecha = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let mes = MesEvolucion {
            mes: "2026-01".into(),
            desde: fecha,
            hasta: fecha,
            cantidad_movimientos: 1,
            por_moneda: BTreeMap::new(),
            totales_en_base: None,
            tasas_faltantes: vec![TasaFaltanteEvolucion {
                origen: "EUR".into(),
                destino: "USD".into(),
                fecha,
                mensaje: "Falta tasa".into(),
            }],
        };
        let informe = DatosEvolucionMensual {
            moneda_base: "USD".into(),
            decimales_base: 2,
            meses: vec![mes],
            totales_en_base: None,
        };
        let json = serde_json::to_value(preparar_grafica_evolucion(informe)).unwrap();
        assert!(json["meses"][0]["ingresos"].is_null());
        assert!(json["totalNeto"].is_null());
        assert_eq!(json["meses"][0]["tasaFaltante"]["fecha"], "2026-01-31");
        let importe = TotalesEvolucion {
            ingresos: "12.345".parse().unwrap(),
            gastos: "2.00".parse().unwrap(),
            neto: "10.345".parse().unwrap(),
        };
        let informe = DatosEvolucionMensual {
            moneda_base: "USD".into(),
            decimales_base: 2,
            meses: vec![],
            totales_en_base: Some(importe),
        };
        let json = serde_json::to_value(preparar_grafica_evolucion(informe)).unwrap();
        assert_eq!(json["totalGastos"], "2.00");
    }

    #[test]
    fn patrimonio_muestra_cierres_y_no_inventa_valor_sin_tasa() {
        use chrono::NaiveDate;
        use cuentas_claras_dominio::{
            CierreSaldosMensual, DatosPatrimonioMensual, TasaFaltanteCierre, ValoracionCierre,
        };
        let fecha = NaiveDate::from_ymd_opt(2026, 2, 28).unwrap();
        let cierre = CierreSaldosMensual {
            fecha,
            cuentas: vec![],
            valoracion: ValoracionCierre {
                tasas_faltantes: vec![TasaFaltanteCierre {
                    origen: "EUR".into(),
                    destino: "USD".into(),
                    fecha,
                    mensaje: "Falta tasa".into(),
                }],
                ..Default::default()
            },
        };
        let informe = DatosPatrimonioMensual {
            moneda_base: "USD".into(),
            monedas: vec![],
            tasas: vec![],
            cierres: vec![cierre.clone()],
            saldo_al_final: cierre,
        };
        let json = serde_json::to_value(preparar_grafica_patrimonio(informe)).unwrap();
        assert_eq!(json["evolucion"][0]["mes"], "2026-02");
        assert!(json["evolucion"][0]["valor"].is_null());
        assert_eq!(json["evolucion"][0]["tasaFaltante"]["origen"], "EUR");
    }
}
