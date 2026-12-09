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
}
