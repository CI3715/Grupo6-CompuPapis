//! Modelos, validaciones y cálculo puro del informe jerárquico de gastos por categoría.

use crate::patrimonio::convertir_con_tasa_aplicada;
use crate::{
    CategoriaJerarquica, DatosConsultaGastos, ErrorDominio, ErrorGastoMensual, GastoVigenteLibro,
    MesPresupuesto, Moneda, Monto, PresupuestoMensual, ResultadoAvancePresupuesto,
    ResumenGastoMensual, SubtotalMoneda, TasaAplicadaGasto, TasaCambio, TasaFaltanteGasto,
    TipoMovimiento, buscar_moneda_en, evaluar_avance_presupuesto, formatear_aviso_tasa_faltante,
    tasa_para_gasto, valorar_gasto_en_fecha,
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use thiserror::Error;

/// Errores posibles al validar parámetros o calcular el informe de gastos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorInformeGastos {
    #[error("La fecha inicial debe tener el formato YYYY-MM-DD.")]
    FechaDesdeInvalida,

    #[error("La fecha final debe tener el formato YYYY-MM-DD.")]
    FechaHastaInvalida,

    #[error("Debes indicar tanto la fecha inicial como la fecha final.")]
    RangoIncompleto,

    #[error("La fecha inicial no puede ser posterior a la fecha final.")]
    RangoInvertido,

    #[error("La cuenta seleccionada no existe.")]
    CuentaInexistente,

    #[error("El monto calculado excede el rango decimal permitido.")]
    DesbordamientoDecimal,

    #[error("El libro contiene datos inconsistentes para valorar los gastos.")]
    LibroInconsistente,
}

impl From<ErrorInformeGastos> for ErrorDominio {
    /// Convierte el error del informe en `ErrorDominio` asignando su campo correspondiente.
    fn from(error: ErrorInformeGastos) -> Self {
        let campo = match error {
            ErrorInformeGastos::FechaDesdeInvalida
            | ErrorInformeGastos::RangoIncompleto
            | ErrorInformeGastos::RangoInvertido => "desde",
            ErrorInformeGastos::FechaHastaInvalida => "hasta",
            ErrorInformeGastos::CuentaInexistente => "cuenta",
            ErrorInformeGastos::DesbordamientoDecimal => "monto",
            ErrorInformeGastos::LibroInconsistente => "almacenamiento",
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Rango cerrado de fechas válido para filtrar movimientos del informe de gastos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangoFechasInforme {
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
}

/// Calcula el último día calendario del mes y año indicados.
fn ultimo_dia_del_mes(anio: i32, mes: u32) -> NaiveDate {
    let (siguiente_anio, siguiente_mes) = if mes == 12 {
        (anio + 1, 1)
    } else {
        (anio, mes + 1)
    };
    let primer_dia_siguiente = NaiveDate::from_ymd_opt(siguiente_anio, siguiente_mes, 1)
        .expect("fecha válida para el primer día del mes siguiente");
    primer_dia_siguiente
        .pred_opt()
        .expect("fecha válida para el último día del mes")
}

/// Parsea una fecha estricta con formato `YYYY-MM-DD`.
fn parsear_fecha_iso(texto: &str) -> Option<NaiveDate> {
    let limpio = texto.trim();
    let bytes = limpio.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }

    for (indice, byte) in bytes.iter().enumerate() {
        if indice == 4 || indice == 7 {
            continue;
        }
        if !byte.is_ascii_digit() {
            return None;
        }
    }

    NaiveDate::parse_from_str(limpio, "%Y-%m-%d").ok()
}

impl RangoFechasInforme {
    /// Devuelve el rango del mes en curso según la fecha actual.
    pub fn mes_en_curso(hoy: NaiveDate) -> Self {
        let desde =
            NaiveDate::from_ymd_opt(hoy.year(), hoy.month(), 1).expect("primer día de mes válido");
        let hasta = ultimo_dia_del_mes(hoy.year(), hoy.month());
        Self { desde, hasta }
    }

    /// Construye y valida el rango de fechas desde entradas opcionales o usa el mes actual.
    pub fn desde_opciones(
        desde_opt: Option<&str>,
        hasta_opt: Option<&str>,
        hoy: NaiveDate,
    ) -> Result<Self, ErrorInformeGastos> {
        let (desde_texto, hasta_texto) = match (desde_opt, hasta_opt) {
            (None, None) => return Ok(Self::mes_en_curso(hoy)),
            (Some(_), None) | (None, Some(_)) => {
                return Err(ErrorInformeGastos::RangoIncompleto);
            }
            (Some(desde_str), Some(hasta_str)) => (desde_str, hasta_str),
        };

        let desde = parsear_fecha_iso(desde_texto).ok_or(ErrorInformeGastos::FechaDesdeInvalida)?;
        let hasta = parsear_fecha_iso(hasta_texto).ok_or(ErrorInformeGastos::FechaHastaInvalida)?;

        if desde > hasta {
            return Err(ErrorInformeGastos::RangoInvertido);
        }

        Ok(Self { desde, hasta })
    }

    /// Devuelve el mes del presupuesto solo si el rango cubre ese mes completo.
    pub fn mes_calendario_completo(&self) -> Option<MesPresupuesto> {
        if self.desde.day() != 1 {
            return None;
        }
        if self.desde.year() != self.hasta.year() || self.desde.month() != self.hasta.month() {
            return None;
        }
        let ultimo = ultimo_dia_del_mes(self.desde.year(), self.desde.month());
        if self.hasta == ultimo {
            Some(MesPresupuesto::desde_fecha(self.desde))
        } else {
            None
        }
    }
}

/// Presupuesto activo y resultado de avance adjunto a una fila del informe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresupuestoEnInforme {
    pub limite: Monto,
    pub umbral_aviso: u8,
    pub resultado: ResultadoAvancePresupuesto,
}

/// Desglose de gastos de una subcategoría dentro del informe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaSubcategoriaInforme {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub archivada: bool,
    pub total_en_base: Option<Monto>,
    pub subtotales_por_moneda: Vec<SubtotalMoneda>,
    pub cantidad_gastos: usize,
    pub tasas_faltantes: Vec<TasaFaltanteGasto>,
    pub presupuesto: Option<PresupuestoEnInforme>,
}

/// Fila de categoría padre con su acumulado total y desglose de subcategorías.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaCategoriaInforme {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub archivada: bool,
    pub total_en_base: Option<Monto>,
    pub subtotales_por_moneda: Vec<SubtotalMoneda>,
    pub cantidad_gastos: usize,
    pub tasas_faltantes: Vec<TasaFaltanteGasto>,
    pub presupuesto: Option<PresupuestoEnInforme>,
    pub subcategorias: Vec<FilaSubcategoriaInforme>,
}

/// Informe jerárquico completo de gastos agrupados por categoría para un rango.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InformeGastosPorCategoria {
    pub desde: String,
    pub hasta: String,
    pub cuenta_id: Option<String>,
    pub cuenta_nombre: Option<String>,
    pub moneda_base: String,
    pub presupuestos_aplicables: bool,
    pub total_general_en_base: Option<Monto>,
    pub subtotales_generales_por_moneda: Vec<SubtotalMoneda>,
    pub cantidad_gastos: usize,
    pub tasas_faltantes: Vec<TasaFaltanteGasto>,
    pub categorias: Vec<FilaCategoriaInforme>,
}

/// Acumulado interno de totales exactos, subtotales y tasas faltantes.
#[derive(Default)]
struct AcumuladoGastos {
    total_exacto_en_base: Decimal,
    subtotales_por_moneda: BTreeMap<String, Decimal>,
    cantidad_gastos: usize,
    tasas_faltantes: BTreeMap<(String, String, String), TasaFaltanteGasto>,
}

/// Suma dos decimales verificando desbordamiento.
fn sumar_decimal(a: Decimal, b: Decimal) -> Result<Decimal, ErrorInformeGastos> {
    a.checked_add(b)
        .ok_or(ErrorInformeGastos::DesbordamientoDecimal)
}

/// Valora una lista de gastos en la moneda objetivo acumulando subtotales y faltantes.
fn valorar_gastos(
    gastos: &[&GastoVigenteLibro],
    moneda_objetivo: &str,
    tasas: &[TasaCambio],
    tasas_conservadas: &HashMap<String, TasaAplicadaGasto>,
    historial: Option<&DatosConsultaGastos>,
) -> Result<AcumuladoGastos, ErrorInformeGastos> {
    let mut acumulado = AcumuladoGastos::default();

    for gasto in gastos {
        let codigo_moneda = gasto.moneda.trim().to_uppercase();
        let actual = acumulado
            .subtotales_por_moneda
            .get(&codigo_moneda)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let nuevo_subtotal = sumar_decimal(actual, gasto.monto_vigente)?;
        acumulado
            .subtotales_por_moneda
            .insert(codigo_moneda, nuevo_subtotal);
        acumulado.cantidad_gastos += 1;

        let valorado = if let Some(datos) = historial {
            // Ya tenemos la tasa del gasto, no hace falta buscarla de nuevo
            match tasa_para_gasto(gasto, moneda_objetivo, datos) {
                Ok(tasa) => convertir_con_tasa_aplicada(gasto.monto_vigente, &tasa)
                    .map_err(|_| ErrorGastoMensual::DesbordamientoDecimal),
                Err(e) if e.campo == "tasa" => Err(ErrorGastoMensual::TasaFaltante {
                    origen: gasto.moneda.trim().to_uppercase(),
                    destino: moneda_objetivo.trim().to_uppercase(),
                    fecha: gasto.fecha.to_string(),
                }),
                Err(_) => return Err(ErrorInformeGastos::LibroInconsistente),
            }
        } else {
            // Una tasa guardada para USD no tiene por que servir para EUR
            let conservada = tasas_conservadas.get(&gasto.movimiento_id).filter(|t| {
                if t.inversa {
                    t.destino == gasto.moneda && t.origen == moneda_objetivo
                } else {
                    t.origen == gasto.moneda && t.destino == moneda_objetivo
                }
            });

            valorar_gasto_en_fecha(gasto, moneda_objetivo, tasas, conservada)
                .map(|g| g.monto_en_base)
        };

        match valorado {
            Ok(monto) => {
                acumulado.total_exacto_en_base =
                    sumar_decimal(acumulado.total_exacto_en_base, monto)?;
            }

            Err(ErrorGastoMensual::TasaFaltante {
                origen,
                destino,
                fecha,
            }) => {
                let clave = (fecha.clone(), origen.clone(), destino.clone());
                acumulado.tasas_faltantes.entry(clave).or_insert_with(|| {
                    let mensaje = formatear_aviso_tasa_faltante(&origen, &destino, gasto.fecha);
                    TasaFaltanteGasto {
                        origen,
                        destino,
                        fecha,
                        mensaje,
                    }
                });
            }
            Err(_) => return Err(ErrorInformeGastos::DesbordamientoDecimal),
        }
    }

    Ok(acumulado)
}

/// Fusiona un acumulado hijo dentro del acumulado padre.
fn fusionar_acumulado(
    destino: &mut AcumuladoGastos,
    origen: &AcumuladoGastos,
) -> Result<(), ErrorInformeGastos> {
    destino.total_exacto_en_base =
        sumar_decimal(destino.total_exacto_en_base, origen.total_exacto_en_base)?;
    destino.cantidad_gastos += origen.cantidad_gastos;

    for (codigo, monto) in &origen.subtotales_por_moneda {
        let actual = destino
            .subtotales_por_moneda
            .get(codigo)
            .copied()
            .unwrap_or(Decimal::ZERO);
        let suma = sumar_decimal(actual, *monto)?;
        destino.subtotales_por_moneda.insert(codigo.clone(), suma);
    }

    for (clave, faltante) in &origen.tasas_faltantes {
        destino
            .tasas_faltantes
            .entry(clave.clone())
            .or_insert_with(|| faltante.clone());
    }

    Ok(())
}

/// Formatea los subtotales exactos respetando símbolo y decimales de cada moneda.
fn formatear_subtotales_por_moneda(
    mapa: &BTreeMap<String, Decimal>,
    moneda_base: &Moneda,
    monedas: &[Moneda],
) -> Vec<SubtotalMoneda> {
    let base_codigo = moneda_base.codigo.trim().to_uppercase();
    let mut subtotales = Vec::new();

    for (codigo, total_moneda) in mapa {
        let (simbolo, decimales) = match buscar_moneda_en(codigo, monedas) {
            Ok(info) => (info.simbolo, info.decimales),
            Err(_) => {
                if *codigo == base_codigo {
                    (moneda_base.simbolo.clone(), moneda_base.decimales)
                } else {
                    (codigo.clone(), 2)
                }
            }
        };
        let monto_redondeado = total_moneda.round_dp(decimales);
        subtotales.push(SubtotalMoneda {
            codigo: codigo.clone(),
            simbolo,
            subtotal: format!("{:.*}", decimales as usize, monto_redondeado),
        });
    }

    subtotales
}

/// Construye el monto mostrado en base solo cuando no faltan tasas.
fn construir_monto_en_base(acumulado: &AcumuladoGastos, moneda_base: &Moneda) -> Option<Monto> {
    if !acumulado.tasas_faltantes.is_empty() {
        return None;
    }

    Some(Monto {
        cantidad: acumulado
            .total_exacto_en_base
            .round_dp(moneda_base.decimales),
        moneda: moneda_base.codigo.clone(),
    })
}

/// Evalúa el avance de un presupuesto reutilizando la lógica exacta del dominio.
#[allow(clippy::too_many_arguments)]
fn evaluar_presupuesto_categoria(
    mes: MesPresupuesto,
    presupuesto: &PresupuestoMensual,
    acumulado_base: &AcumuladoGastos,
    moneda_base: &Moneda,
    monedas: &[Moneda],
    gastos_categoria: &[&GastoVigenteLibro],
    tasas: &[TasaCambio],
    tasas_conservadas: &HashMap<String, TasaAplicadaGasto>,
    historial: Option<&DatosConsultaGastos>,
) -> Result<PresupuestoEnInforme, ErrorInformeGastos> {
    let (moneda_presupuesto, acumulado_usado) = if presupuesto.monto.moneda() == moneda_base.codigo
    {
        (moneda_base.clone(), None)
    } else {
        let moneda_p = buscar_moneda_en(presupuesto.monto.moneda(), monedas)
            .map_err(|_| ErrorInformeGastos::DesbordamientoDecimal)?;
        let recalculo = valorar_gastos(
            gastos_categoria,
            &moneda_p.codigo,
            tasas,
            tasas_conservadas,
            historial,
        )?;
        (moneda_p, Some(recalculo))
    };

    let acumulado = match &acumulado_usado {
        Some(valor) => valor,
        None => acumulado_base,
    };

    let tasas_faltantes: Vec<TasaFaltanteGasto> =
        acumulado.tasas_faltantes.values().cloned().collect();
    let subtotales_por_moneda = formatear_subtotales_por_moneda(
        &acumulado.subtotales_por_moneda,
        &moneda_presupuesto,
        monedas,
    );
    let total_exacto_en_base = if tasas_faltantes.is_empty() {
        Some(acumulado.total_exacto_en_base)
    } else {
        None
    };

    let resumen = ResumenGastoMensual {
        categoria_id: presupuesto.categoria_id.clone(),
        categoria_nombre: presupuesto.categoria_nombre.clone(),
        mes: mes.como_texto(),
        moneda_base: moneda_presupuesto.codigo.clone(),
        total_en_base: construir_monto_en_base(acumulado, &moneda_presupuesto),
        total_exacto_en_base,
        subtotales_por_moneda,
        cantidad_gastos: acumulado.cantidad_gastos,
        tasas_faltantes,
        detalle: Vec::new(),
    };

    let resultado = evaluar_avance_presupuesto(presupuesto, &resumen, &moneda_presupuesto)
        .map_err(|_| ErrorInformeGastos::DesbordamientoDecimal)?;

    Ok(PresupuestoEnInforme {
        limite: presupuesto.monto.clone(),
        umbral_aviso: presupuesto.umbral_aviso,
        resultado,
    })
}

/// Ordena filas de mayor a menor gasto y desempata alfabéticamente.
fn comparar_filas_por_gasto(
    total_a: Option<Decimal>,
    nombre_a: &str,
    id_a: &str,
    total_b: Option<Decimal>,
    nombre_b: &str,
    id_b: &str,
) -> Ordering {
    let orden_monto = match (total_a, total_b) {
        (Some(a), Some(b)) => b.cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };

    orden_monto
        .then_with(|| nombre_a.to_lowercase().cmp(&nombre_b.to_lowercase()))
        .then_with(|| id_a.cmp(id_b))
}

/// Construye el informe jerárquico de gastos filtrando en una pasada y reutilizando valoración.
#[allow(clippy::too_many_arguments)]
pub fn construir_informe_gastos_por_categoria(
    rango: RangoFechasInforme,
    cuenta_id: Option<&str>,
    cuenta_nombre: Option<&str>,
    moneda_base: &Moneda,
    monedas: &[Moneda],
    categorias: &[CategoriaJerarquica],
    gastos_libro: &[GastoVigenteLibro],
    tasas: &[TasaCambio],
    tasas_conservadas: &HashMap<String, TasaAplicadaGasto>,
    presupuestos_mes: &[PresupuestoMensual],
) -> Result<InformeGastosPorCategoria, ErrorInformeGastos> {
    construir_informe_gastos(
        rango,
        cuenta_id,
        cuenta_nombre,
        moneda_base,
        monedas,
        categorias,
        gastos_libro,
        tasas,
        tasas_conservadas,
        None,
        presupuestos_mes,
        rango.mes_calendario_completo(),
    )
}

pub(crate) fn construir_informe_gastos_historico(
    rango: RangoFechasInforme,
    cuenta_id: Option<&str>,
    cuenta_nombre: Option<&str>,
    datos: &DatosConsultaGastos,
    presupuestos_mes: &[PresupuestoMensual],
    mes_presupuesto: Option<MesPresupuesto>,
) -> Result<InformeGastosPorCategoria, ErrorDominio> {
    let base = buscar_moneda_en(&datos.moneda_base, &datos.monedas)?;
    let conservadas = HashMap::new();

    // Usamos el mismo informe que ya teniamos en la entrega anterior
    Ok(construir_informe_gastos(
        rango,
        cuenta_id,
        cuenta_nombre,
        &base,
        &datos.monedas,
        &datos.categorias,
        &datos.gastos,
        &datos.tasas,
        &conservadas,
        Some(datos),
        presupuestos_mes,
        mes_presupuesto,
    )?)
}

#[allow(clippy::too_many_arguments)]
fn construir_informe_gastos(
    rango: RangoFechasInforme,
    cuenta_id: Option<&str>,
    cuenta_nombre: Option<&str>,
    moneda_base: &Moneda,
    monedas: &[Moneda],
    categorias: &[CategoriaJerarquica],
    gastos_libro: &[GastoVigenteLibro],
    tasas: &[TasaCambio],
    tasas_conservadas: &HashMap<String, TasaAplicadaGasto>,
    historial: Option<&DatosConsultaGastos>,
    presupuestos_mes: &[PresupuestoMensual],
    mes_presupuesto: Option<MesPresupuesto>,
) -> Result<InformeGastosPorCategoria, ErrorInformeGastos> {
    let cuenta_id_limpio = cuenta_id
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_string);
    let cuenta_nombre_limpio = if cuenta_id_limpio.is_some() {
        cuenta_nombre
            .map(str::trim)
            .filter(|texto| !texto.is_empty())
            .map(str::to_string)
    } else {
        None
    };

    let presupuestos_aplicables = cuenta_id_limpio.is_none() && mes_presupuesto.is_some();

    let mut presupuestos_por_cat: HashMap<String, &PresupuestoMensual> = HashMap::new();
    if presupuestos_aplicables {
        for presupuesto in presupuestos_mes {
            presupuestos_por_cat.insert(presupuesto.categoria_id.clone(), presupuesto);
        }
    }

    // Filtra gastos vigentes del rango y cuenta en una sola pasada lineal.
    let mut gastos_por_categoria: HashMap<String, Vec<&GastoVigenteLibro>> = HashMap::new();
    for gasto in gastos_libro {
        if gasto.fecha < rango.desde || gasto.fecha > rango.hasta {
            continue;
        }
        if gasto.monto_vigente <= Decimal::ZERO {
            continue;
        }
        if let Some(filtro_cuenta) = &cuenta_id_limpio
            && gasto.cuenta_id != *filtro_cuenta
        {
            continue;
        }
        gastos_por_categoria
            .entry(gasto.categoria_id.clone())
            .or_default()
            .push(gasto);
    }

    let mut padres: Vec<&CategoriaJerarquica> = Vec::new();
    let mut hijas_por_padre: HashMap<String, Vec<&CategoriaJerarquica>> = HashMap::new();
    for cat in categorias {
        if cat.tipo != TipoMovimiento::Gasto {
            continue;
        }
        match &cat.padre_id {
            None => padres.push(cat),
            Some(padre_id) => {
                hijas_por_padre
                    .entry(padre_id.clone())
                    .or_default()
                    .push(cat);
            }
        }
    }

    let mut acum_general = AcumuladoGastos::default();
    let mut filas_con_orden: Vec<(FilaCategoriaInforme, Option<Decimal>)> = Vec::new();

    for padre in padres {
        let gastos_directos = gastos_por_categoria
            .get(&padre.id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut acum_padre = valorar_gastos(
            gastos_directos,
            &moneda_base.codigo,
            tasas,
            tasas_conservadas,
            historial,
        )?;
        let mut todos_gastos_padre: Vec<&GastoVigenteLibro> = gastos_directos.to_vec();

        let mut subfilas_con_orden: Vec<(FilaSubcategoriaInforme, Option<Decimal>)> = Vec::new();
        if let Some(hijas) = hijas_por_padre.get(&padre.id) {
            for sub in hijas {
                let gastos_sub = gastos_por_categoria
                    .get(&sub.id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let acum_sub = valorar_gastos(
                    gastos_sub,
                    &moneda_base.codigo,
                    tasas,
                    tasas_conservadas,
                    historial,
                )?;
                fusionar_acumulado(&mut acum_padre, &acum_sub)?;
                todos_gastos_padre.extend_from_slice(gastos_sub);

                let sub_inactiva = sub.archivada || sub.eliminada;
                let presupuesto_sub = if let Some(mes) = mes_presupuesto
                    && let Some(presupuesto) = presupuestos_por_cat.get(&sub.id)
                    && (!sub_inactiva || acum_sub.cantidad_gastos > 0)
                {
                    Some(evaluar_presupuesto_categoria(
                        mes,
                        presupuesto,
                        &acum_sub,
                        moneda_base,
                        monedas,
                        gastos_sub,
                        tasas,
                        tasas_conservadas,
                        historial,
                    )?)
                } else {
                    None
                };

                let incluir_sub = if sub_inactiva {
                    acum_sub.cantidad_gastos > 0
                } else {
                    acum_sub.cantidad_gastos > 0 || presupuesto_sub.is_some()
                };

                if incluir_sub {
                    let orden_sub = if acum_sub.tasas_faltantes.is_empty() {
                        Some(acum_sub.total_exacto_en_base)
                    } else {
                        None
                    };
                    let fila_sub = FilaSubcategoriaInforme {
                        categoria_id: sub.id.clone(),
                        categoria_nombre: sub.nombre.clone(),
                        archivada: sub.archivada,
                        total_en_base: construir_monto_en_base(&acum_sub, moneda_base),
                        subtotales_por_moneda: formatear_subtotales_por_moneda(
                            &acum_sub.subtotales_por_moneda,
                            moneda_base,
                            monedas,
                        ),
                        cantidad_gastos: acum_sub.cantidad_gastos,
                        tasas_faltantes: acum_sub.tasas_faltantes.values().cloned().collect(),
                        presupuesto: presupuesto_sub,
                    };
                    subfilas_con_orden.push((fila_sub, orden_sub));
                }
            }
        }

        subfilas_con_orden.sort_by(|a, b| {
            comparar_filas_por_gasto(
                a.1,
                &a.0.categoria_nombre,
                &a.0.categoria_id,
                b.1,
                &b.0.categoria_nombre,
                &b.0.categoria_id,
            )
        });
        let subcategorias: Vec<FilaSubcategoriaInforme> =
            subfilas_con_orden.into_iter().map(|par| par.0).collect();

        let padre_inactiva = padre.archivada || padre.eliminada;
        let presupuesto_padre = if let Some(mes) = mes_presupuesto
            && let Some(presupuesto) = presupuestos_por_cat.get(&padre.id)
            && (!padre_inactiva || acum_padre.cantidad_gastos > 0)
        {
            Some(evaluar_presupuesto_categoria(
                mes,
                presupuesto,
                &acum_padre,
                moneda_base,
                monedas,
                &todos_gastos_padre,
                tasas,
                tasas_conservadas,
                historial,
            )?)
        } else {
            None
        };

        let incluir_padre = if padre_inactiva {
            acum_padre.cantidad_gastos > 0
        } else {
            acum_padre.cantidad_gastos > 0
                || presupuesto_padre.is_some()
                || !subcategorias.is_empty()
        };

        if acum_padre.cantidad_gastos > 0 {
            fusionar_acumulado(&mut acum_general, &acum_padre)?;
        }

        if incluir_padre {
            let orden_padre = if acum_padre.tasas_faltantes.is_empty() {
                Some(acum_padre.total_exacto_en_base)
            } else {
                None
            };
            let fila_padre = FilaCategoriaInforme {
                categoria_id: padre.id.clone(),
                categoria_nombre: padre.nombre.clone(),
                archivada: padre.archivada,
                total_en_base: construir_monto_en_base(&acum_padre, moneda_base),
                subtotales_por_moneda: formatear_subtotales_por_moneda(
                    &acum_padre.subtotales_por_moneda,
                    moneda_base,
                    monedas,
                ),
                cantidad_gastos: acum_padre.cantidad_gastos,
                tasas_faltantes: acum_padre.tasas_faltantes.values().cloned().collect(),
                presupuesto: presupuesto_padre,
                subcategorias,
            };
            filas_con_orden.push((fila_padre, orden_padre));
        }
    }

    filas_con_orden.sort_by(|a, b| {
        comparar_filas_por_gasto(
            a.1,
            &a.0.categoria_nombre,
            &a.0.categoria_id,
            b.1,
            &b.0.categoria_nombre,
            &b.0.categoria_id,
        )
    });
    let categorias_ordenadas: Vec<FilaCategoriaInforme> =
        filas_con_orden.into_iter().map(|par| par.0).collect();

    Ok(InformeGastosPorCategoria {
        desde: rango.desde.format("%Y-%m-%d").to_string(),
        hasta: rango.hasta.format("%Y-%m-%d").to_string(),
        cuenta_id: cuenta_id_limpio,
        cuenta_nombre: cuenta_nombre_limpio,
        moneda_base: moneda_base.codigo.clone(),
        presupuestos_aplicables,
        total_general_en_base: construir_monto_en_base(&acum_general, moneda_base),
        subtotales_generales_por_moneda: formatear_subtotales_por_moneda(
            &acum_general.subtotales_por_moneda,
            moneda_base,
            monedas,
        ),
        cantidad_gastos: acum_general.cantidad_gastos,
        tasas_faltantes: acum_general.tasas_faltantes.values().cloned().collect(),
        categorias: categorias_ordenadas,
    })
}

#[cfg(test)]
#[path = "informe_gastos/pruebas.rs"]
mod tests;
