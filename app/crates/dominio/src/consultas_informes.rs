use crate::consultas_gastos::datos_desde_partes;
use crate::consultas_presupuestos::leer_historial_con_categorias;
use crate::{
    AjusteGasto, CambioPresupuesto, DatosConsultaGastos, ErrorDominio, EventoLibro,
    GastoVigenteLibro, TipoCuenta, TipoMovimiento, error_libro,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovimientoInforme {
    pub id: String,
    pub fecha: NaiveDate,
    pub fecha_original: NaiveDate,
    pub tipo_original: Option<TipoMovimiento>,
    pub categoria_id: Option<String>,
    pub monto: Decimal,
    pub monto_vigente: Decimal,
    pub es_ajuste: bool,
    pub referencia_id: Option<String>,
    pub es_gasto_de_grupo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuentaInforme {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub moneda: String,
    pub fecha_creacion: NaiveDate,
    pub saldo_inicial: Decimal,
    pub movimientos: Vec<MovimientoInforme>,
}

#[derive(Debug, Clone)]
pub struct DatosInformes {
    pub cuentas: Vec<CuentaInforme>,
    pub datos_gastos: DatosConsultaGastos,
    pub historial_presupuestos: Vec<CambioPresupuesto>,
}

fn leer_fecha(fecha: &str) -> Result<NaiveDate, ErrorDominio> {
    crate::proyeccion::parse_fecha_iso(fecha).ok_or_else(error_libro)
}

pub fn reconstruir_datos_informes(eventos: &[EventoLibro]) -> Result<DatosInformes, ErrorDominio> {
    let mut libro = crate::proyeccion::proyectar_libro_para_informes(eventos)?;
    let mut cuentas = Vec::with_capacity(libro.cuentas_orden.len());
    let mut gastos = Vec::new();
    let mut ajustes = Vec::new();

    for id in &libro.cuentas_orden {
        let cta = libro.cuentas.remove(id).ok_or_else(error_libro)?;
        let mut movimientos = Vec::with_capacity(cta.movimientos.len());

        for mov in cta.movimientos {
            let fecha = match mov.fecha_naive {
                Some(f) => f,
                None => leer_fecha(&mov.fecha)?,
            };

            // Las transferencias no tienen tipo de ingreso ni de gasto
            let (tipo_original, fecha_original) = if mov.tipo == "transferencia" {
                (None, fecha)
            } else if mov.es_ajuste {
                let id = mov.referencia_id.as_deref().ok_or_else(error_libro)?;
                let original = cta.originales.get(id).ok_or_else(error_libro)?;

                (Some(original.0.clone()), original.2)
            } else {
                let tipo = match mov.tipo.as_str() {
                    "ingreso" => TipoMovimiento::Ingreso,
                    "gasto" => TipoMovimiento::Gasto,
                    _ => TipoMovimiento::desde_str(&mov.tipo).map_err(|_| error_libro())?,
                };

                (Some(tipo), fecha)
            };

            // Reutilizamos los montos exactos ya validados durante la proyección
            let monto = mov.monto_num;
            let monto_vigente = mov.monto_vigente_num;

            if tipo_original == Some(TipoMovimiento::Gasto) {
                if mov.es_ajuste {
                    // El ajuste sigue ligado a la fecha de su gasto
                    let id = mov.referencia_id.clone().ok_or_else(error_libro)?;

                    ajustes.push(AjusteGasto {
                        ajuste_id: mov.id.clone(),
                        movimiento_id: id,
                        fecha,
                        fecha_gasto: fecha_original,
                        diferencia: monto,
                        monto_corregido: monto_vigente,
                        moneda: cta.moneda.clone(),
                    });
                } else {
                    // Tomamos el monto del gasto con las correcciones hechas
                    if monto_vigente < Decimal::ZERO {
                        return Err(error_libro());
                    }

                    let cat = mov.categoria_id.clone().ok_or_else(error_libro)?;

                    gastos.push(GastoVigenteLibro {
                        movimiento_id: mov.id.clone(),
                        cuenta_id: cta.id.clone(),
                        fecha,
                        categoria_id: cat,
                        moneda: cta.moneda.clone(),
                        monto_vigente,
                        es_gasto_de_grupo: mov.es_gasto_de_grupo,
                    });
                }
            }

            movimientos.push(MovimientoInforme {
                id: mov.id,
                fecha,
                fecha_original,
                tipo_original,
                categoria_id: mov.categoria_id,
                // El signo muestra si el saldo aumenta o disminuye
                monto,
                monto_vigente,
                es_ajuste: mov.es_ajuste,
                referencia_id: mov.referencia_id,
                es_gasto_de_grupo: mov.es_gasto_de_grupo,
            });
        }

        // Tambien guardamos las cuentas sin movimientos
        let fecha_creacion = leer_fecha(&cta.fecha_creacion)?;
        cuentas.push(CuentaInforme {
            id: cta.id,
            nombre: cta.nombre,
            tipo: cta.tipo,
            moneda: cta.moneda,
            fecha_creacion,
            saldo_inicial: cta.inicial,
            movimientos,
        });
    }

    let historial = leer_historial_con_categorias(eventos, &libro.arbol_categorias)?;

    // Ya tenemos los gastos y ajustes, no volvemos a leer los movimientos
    let datos_gastos = datos_desde_partes(libro, gastos, ajustes);

    Ok(DatosInformes {
        cuentas,
        datos_gastos,
        historial_presupuestos: historial,
    })
}
