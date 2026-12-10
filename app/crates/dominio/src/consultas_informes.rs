use crate::consultas_gastos::datos_desde_libro;
use crate::consultas_presupuestos::leer_historial_con_categorias;
use crate::{
    CambioPresupuesto, DatosConsultaGastos, ErrorDominio, EventoLibro, TipoCuenta,
    TipoMovimiento, error_libro, proyectar_libro,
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
    NaiveDate::parse_from_str(fecha, "%Y-%m-%d").map_err(|_| error_libro())
}

fn leer_monto(monto: &str) -> Result<Decimal, ErrorDominio> {
    Decimal::from_str_exact(monto).map_err(|_| error_libro())
}

pub fn reconstruir_datos_informes(
    eventos: &[EventoLibro],
) -> Result<DatosInformes, ErrorDominio> {
    let libro = proyectar_libro(eventos)?;
    let mut cuentas = Vec::new();

    for id in &libro.cuentas_orden {
        let cta = libro.cuentas.get(id).ok_or_else(error_libro)?;
        let mut movimientos = Vec::new();

        for mov in &cta.movimientos {
            let fecha = leer_fecha(&mov.fecha)?;

            // Las transferencias no tienen tipo de ingreso ni de gasto
            let (tipo_original, fecha_original) = if mov.tipo == "transferencia" {
                (None, fecha)
            } else if mov.es_ajuste {
                let id = mov.referencia_id.as_deref().ok_or_else(error_libro)?;
                let original = cta.originales.get(id).ok_or_else(error_libro)?;

                (Some(original.0.clone()), leer_fecha(&original.3)?)
            } else {
                let tipo = TipoMovimiento::desde_str(&mov.tipo).map_err(|_| error_libro())?;

                (Some(tipo), fecha)
            };

            movimientos.push(MovimientoInforme {
                id: mov.id.clone(),
                fecha,
                fecha_original,
                tipo_original,
                categoria_id: mov.categoria_id.clone(),
                // El signo muestra si el saldo aumenta o disminuye
                monto: leer_monto(&mov.monto)?,
                monto_vigente: leer_monto(&mov.monto_vigente)?,
                es_ajuste: mov.es_ajuste,
                referencia_id: mov.referencia_id.clone(),
                es_gasto_de_grupo: mov.es_gasto_de_grupo,
            });
        }

        // Tambien guardamos las cuentas sin movimientos
        cuentas.push(CuentaInforme {
            id: cta.id.clone(),
            nombre: cta.nombre.clone(),
            tipo: cta.tipo.clone(),
            moneda: cta.moneda.clone(),
            fecha_creacion: leer_fecha(&cta.fecha_creacion)?,
            saldo_inicial: cta.inicial,
            movimientos,
        });
    }

    let historial = leer_historial_con_categorias(eventos, &libro.arbol_categorias)?;
    // Reusamos los gastos y sus valoraciones 
    let datos_gastos = datos_desde_libro(libro)?;

    Ok(DatosInformes {
        cuentas,
        datos_gastos,
        historial_presupuestos: historial,
    })
}