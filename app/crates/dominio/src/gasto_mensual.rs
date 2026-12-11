//! Extractor, filtros y valoración mensual de gastos vigentes del libro por categoría.
use crate::{
    CategoriaJerarquica, DatosGastoDeGrupoAplicado, DatosGastoDeGrupoCuentaResuelta,
    DatosMovimientoCorregido, DatosMovimientoRegistrado, ErrorDominio, EventoLibro, MesPresupuesto,
    Moneda, Monto, PresupuestoMensual, SubtotalMoneda, TasaCambio, TipoMovimiento,
    buscar_moneda_en, convertir_monto_a_base, error_libro, formatear_aviso_tasa_faltante,
    id_categoria_historica, ordenar_eventos_determinista, proyectar_libro, sumar_exacto,
};
use chrono::{Local, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use thiserror::Error;

/// Errores posibles al validar o consultar gastos mensuales por categoría.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorGastoMensual {
    #[error("La categoría es obligatoria.")]
    CategoriaVacia,

    #[error("La categoría seleccionada no existe.")]
    CategoriaInexistente,

    #[error("Solo se pueden consultar gastos mensuales de categorías de gasto.")]
    CategoriaDeIngreso,

    #[error("El mes debe tener el formato YYYY-MM.")]
    MesInvalido,

    #[error("Falta una tasa de cambio de {origen} a {destino} para la fecha {fecha}.")]
    TasaFaltante {
        origen: String,
        destino: String,
        fecha: String,
    },

    #[error("El monto calculado excede el rango decimal permitido.")]
    DesbordamientoDecimal,
}

impl From<ErrorGastoMensual> for ErrorDominio {
    /// Convierte el error de gasto mensual en `ErrorDominio` con su campo.
    fn from(error: ErrorGastoMensual) -> Self {
        let campo = match error {
            ErrorGastoMensual::CategoriaVacia
            | ErrorGastoMensual::CategoriaInexistente
            | ErrorGastoMensual::CategoriaDeIngreso => "categoria",
            ErrorGastoMensual::MesInvalido => "mes",
            ErrorGastoMensual::TasaFaltante { .. } => "tasa",
            ErrorGastoMensual::DesbordamientoDecimal => "monto",
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Resuelve la categoría consultada y los identificadores que incluye, fallando si es inválida o de ingreso.
pub fn ids_categoria_con_subcategorias(
    categoria_id: &str,
    categorias: &[CategoriaJerarquica],
) -> Result<(CategoriaJerarquica, HashSet<String>), ErrorGastoMensual> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Err(ErrorGastoMensual::CategoriaVacia);
    }

    let mut encontrada: Option<&CategoriaJerarquica> = None;
    for cat in categorias {
        if cat.id == id {
            encontrada = Some(cat);
            break;
        }
    }
    let categoria = match encontrada {
        Some(c) => c,
        None => return Err(ErrorGastoMensual::CategoriaInexistente),
    };

    if let Some(padre_id) = &categoria.padre_id {
        let mut padre_encontrado: Option<&CategoriaJerarquica> = None;
        for cat in categorias {
            if cat.id == *padre_id {
                padre_encontrado = Some(cat);
                break;
            }
        }
        let padre = match padre_encontrado {
            Some(p) => p,
            None => return Err(ErrorGastoMensual::CategoriaInexistente),
        };
        // Revisa el tipo del padre para heredar la restricción de ingreso.
        if padre.tipo == TipoMovimiento::Ingreso {
            return Err(ErrorGastoMensual::CategoriaDeIngreso);
        }
    }

    if categoria.tipo == TipoMovimiento::Ingreso {
        return Err(ErrorGastoMensual::CategoriaDeIngreso);
    }

    let mut ids = HashSet::new();
    ids.insert(categoria.id.clone());

    if categoria.padre_id.is_none() {
        // Incluye subcategorías archivadas para conservar los gastos históricos del mes.
        for cat in categorias {
            if cat.padre_id.as_deref() == Some(categoria.id.as_str()) {
                ids.insert(cat.id.clone());
            }
        }
    }

    Ok((categoria.clone(), ids))
}

/// Filtra gastos vigentes positivos del mes calendario para las categorías indicadas.
pub fn filtrar_gastos_de_categoria_en_mes(
    gastos: &[GastoVigenteLibro],
    mes: MesPresupuesto,
    ids_categoria: &HashSet<String>,
) -> Vec<GastoVigenteLibro> {
    let mut filtrados = Vec::new();

    for gasto in gastos {
        if MesPresupuesto::desde_fecha(gasto.fecha) != mes {
            continue;
        }
        if !ids_categoria.contains(&gasto.categoria_id) {
            continue;
        }
        if gasto.monto_vigente <= Decimal::ZERO {
            continue;
        }
        filtrados.push(gasto.clone());
    }

    filtrados
}

pub use crate::valoraciones_gastos::TasaAplicadaGasto;

/// Aviso de tasa de cambio faltante para valorar un gasto del mes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TasaFaltanteGasto {
    pub origen: String,
    pub destino: String,
    pub fecha: String,
    pub mensaje: String,
}

/// Detalle de un gasto vigente valorado en la moneda base del libro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoValorado {
    pub movimiento_id: String,
    pub fecha: String,
    pub categoria_id: String,
    pub monto_original: Monto,
    pub monto_en_base: Decimal,
    pub tasa_aplicada: Option<TasaAplicadaGasto>,
    pub es_gasto_de_grupo: bool,
}

/// Resumen mensual de gastos con total en base, subtotales por moneda y tasas faltantes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenGastoMensual {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub mes: String,
    pub moneda_base: String,
    pub total_en_base: Option<Monto>,
    #[serde(skip)]
    pub total_exacto_en_base: Option<Decimal>,
    pub subtotales_por_moneda: Vec<SubtotalMoneda>,
    pub cantidad_gastos: usize,
    pub tasas_faltantes: Vec<TasaFaltanteGasto>,
    pub detalle: Vec<GastoValorado>,
}

/// Estado del consumo de un presupuesto mensual frente a su umbral y límite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoPresupuesto {
    EnOrden,
    CercaDelLimite,
    Excedido,
}

/// Resultado excluyente del avance presupuestario: calculado o pendiente por tasas faltantes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ResultadoAvancePresupuesto {
    Calculado {
        #[serde(rename = "gastadoEnBase")]
        gastado_en_base: Monto,
        #[serde(rename = "porcentajeMostrado")]
        porcentaje_mostrado: u32,
        estado: EstadoPresupuesto,
        #[serde(rename = "montoExcedido")]
        monto_excedido: Option<Monto>,
    },
    PendientePorTasasFaltantes {
        #[serde(rename = "tasasFaltantes")]
        tasas_faltantes: Vec<TasaFaltanteGasto>,
        #[serde(rename = "subtotalesPorMoneda")]
        subtotales_por_moneda: Vec<SubtotalMoneda>,
    },
}

/// Valora un gasto vigente en la moneda base usando tasa conservada o histórica.
pub fn valorar_gasto_en_fecha(
    gasto: &GastoVigenteLibro,
    moneda_base: &str,
    tasas: &[TasaCambio],
    tasa_conservada: Option<&TasaAplicadaGasto>,
) -> Result<GastoValorado, ErrorGastoMensual> {
    let origen = gasto.moneda.trim().to_uppercase();
    let base = moneda_base.trim().to_uppercase();
    let fecha_texto = gasto.fecha.format("%Y-%m-%d").to_string();

    let (monto_en_base, tasa_aplicada) = if origen == base {
        (gasto.monto_vigente, None)
    } else if let Some(tasa) = tasa_conservada {
        // Reutiliza la tasa ya fijada para evitar recalcular con tasas posteriores.
        if tasa.valor <= Decimal::ZERO {
            return Err(ErrorGastoMensual::DesbordamientoDecimal);
        }
        let convertido = if tasa.inversa {
            gasto.monto_vigente.checked_div(tasa.valor)
        } else {
            gasto.monto_vigente.checked_mul(tasa.valor)
        };
        let monto = match convertido {
            Some(valor) => valor,
            None => return Err(ErrorGastoMensual::DesbordamientoDecimal),
        };
        (monto, Some(tasa.clone()))
    } else {
        match convertir_monto_a_base(
            gasto.monto_vigente,
            &gasto.moneda,
            moneda_base,
            gasto.fecha,
            tasas,
        ) {
            Ok((convertido, tasa_opt, inversa)) => {
                let aplicada = match tasa_opt {
                    Some(t) => Some(TasaAplicadaGasto {
                        tasa_id: t.id,
                        origen: t.origen,
                        destino: t.destino,
                        valor: t.valor,
                        fecha: t.fecha,
                        inversa,
                    }),
                    None => None,
                };
                (convertido, aplicada)
            }
            Err(err) => {
                if err.campo == "tasa" {
                    return Err(ErrorGastoMensual::TasaFaltante {
                        origen,
                        destino: base,
                        fecha: fecha_texto,
                    });
                }
                return Err(ErrorGastoMensual::DesbordamientoDecimal);
            }
        }
    };

    let monto_original = Monto {
        cantidad: gasto.monto_vigente,
        moneda: gasto.moneda.clone(),
    };

    Ok(GastoValorado {
        movimiento_id: gasto.movimiento_id.clone(),
        fecha: fecha_texto,
        categoria_id: gasto.categoria_id.clone(),
        monto_original,
        monto_en_base,
        tasa_aplicada,
        es_gasto_de_grupo: gasto.es_gasto_de_grupo,
    })
}

/// Calcula el resumen mensual con total exacto, subtotales por moneda y tasas faltantes ordenadas.
pub fn calcular_resumen_gasto_mensual(
    categoria: &CategoriaJerarquica,
    mes: MesPresupuesto,
    moneda_base: &Moneda,
    monedas: &[Moneda],
    gastos_mes: &[GastoVigenteLibro],
    tasas: &[TasaCambio],
    tasas_conservadas: &HashMap<String, TasaAplicadaGasto>,
) -> Result<ResumenGastoMensual, ErrorGastoMensual> {
    let mut total = Decimal::ZERO;
    let mut detalle = Vec::new();
    let mut tasas_faltantes = Vec::new();
    let mut faltantes_vistos: HashSet<(String, String, String)> = HashSet::new();
    let mut mapa_subtotales: BTreeMap<String, Decimal> = BTreeMap::new();

    for gasto in gastos_mes {
        // Acumula el subtotal exacto por moneda antes de convertir a base.
        let codigo_moneda = gasto.moneda.trim().to_uppercase();
        let acumulado = mapa_subtotales
            .entry(codigo_moneda)
            .or_insert(Decimal::ZERO);
        *acumulado = sumar_exacto(*acumulado, gasto.monto_vigente)
            .map_err(|_| ErrorGastoMensual::DesbordamientoDecimal)?;

        let conservada = tasas_conservadas.get(&gasto.movimiento_id);
        match valorar_gasto_en_fecha(gasto, &moneda_base.codigo, tasas, conservada) {
            Ok(valorado) => {
                total = sumar_exacto(total, valorado.monto_en_base)
                    .map_err(|_| ErrorGastoMensual::DesbordamientoDecimal)?;
                detalle.push(valorado);
            }
            Err(ErrorGastoMensual::TasaFaltante {
                origen,
                destino,
                fecha,
            }) => {
                // Evita avisos repetidos cuando varios gastos comparten moneda y fecha sin tasa.
                let clave = (origen.clone(), destino.clone(), fecha.clone());
                if faltantes_vistos.insert(clave) {
                    let mensaje = formatear_aviso_tasa_faltante(&origen, &destino, gasto.fecha);
                    tasas_faltantes.push(TasaFaltanteGasto {
                        origen,
                        destino,
                        fecha,
                        mensaje,
                    });
                }
            }
            Err(err) => return Err(err),
        }
    }

    // Ordena las tasas faltantes para garantizar respuestas siempre reproducibles.
    tasas_faltantes.sort_by(|a, b| {
        a.fecha
            .cmp(&b.fecha)
            .then_with(|| a.origen.cmp(&b.origen))
            .then_with(|| a.destino.cmp(&b.destino))
    });

    // Formatea cada subtotal respetando el símbolo y los decimales de su moneda.
    let mut subtotales_por_moneda = Vec::new();
    for (codigo, total_moneda) in mapa_subtotales {
        let (simbolo, decimales) = match buscar_moneda_en(&codigo, monedas) {
            Ok(info) => (info.simbolo, info.decimales),
            Err(_) => {
                if codigo == moneda_base.codigo.trim().to_uppercase() {
                    (moneda_base.simbolo.clone(), moneda_base.decimales)
                } else {
                    (codigo.clone(), 2)
                }
            }
        };
        let monto_redondeado = total_moneda.round_dp(decimales);
        subtotales_por_moneda.push(SubtotalMoneda {
            codigo,
            simbolo,
            subtotal: format!("{:.*}", decimales as usize, monto_redondeado),
        });
    }

    let (total_en_base, total_exacto_en_base) = if tasas_faltantes.is_empty() {
        // Redondea solo para mostrar y conserva la suma exacta decimal.
        let monto_base = Monto {
            cantidad: total.round_dp(moneda_base.decimales),
            moneda: moneda_base.codigo.clone(),
        };
        (Some(monto_base), Some(total))
    } else {
        (None, None)
    };

    Ok(ResumenGastoMensual {
        categoria_id: categoria.id.clone(),
        categoria_nombre: categoria.nombre.clone(),
        mes: mes.como_texto(),
        moneda_base: moneda_base.codigo.clone(),
        total_en_base,
        total_exacto_en_base,
        subtotales_por_moneda,
        cantidad_gastos: gastos_mes.len(),
        tasas_faltantes,
        detalle,
    })
}

/// Calcula el porcentaje exacto consumido respecto al límite presupuestado en decimal.
pub fn calcular_porcentaje_consumido(
    gastado: Decimal,
    limite: Decimal,
) -> Result<Decimal, ErrorGastoMensual> {
    if limite == Decimal::ZERO {
        return Err(ErrorGastoMensual::DesbordamientoDecimal);
    }

    let numerador = match gastado.checked_mul(Decimal::from(100)) {
        Some(valor) => valor,
        None => return Err(ErrorGastoMensual::DesbordamientoDecimal),
    };

    match numerador.checked_div(limite) {
        Some(porcentaje) => Ok(porcentaje),
        None => Err(ErrorGastoMensual::DesbordamientoDecimal),
    }
}

/// Indica si el porcentaje exacto alcanza o supera el umbral indicado.
pub fn supera_umbral(porcentaje_exacto: Decimal, umbral: u8) -> bool {
    porcentaje_exacto >= Decimal::from(umbral)
}

/// Clasifica el estado exacto del presupuesto comparando en decimal sin dividir ni redondear.
pub fn clasificar_estado_presupuesto(
    gastado_exacto: Decimal,
    limite: Decimal,
    umbral: u8,
) -> Result<EstadoPresupuesto, ErrorGastoMensual> {
    if limite <= Decimal::ZERO {
        return Err(ErrorGastoMensual::DesbordamientoDecimal);
    }

    if gastado_exacto > limite {
        return Ok(EstadoPresupuesto::Excedido);
    }

    // Multiplica en cruz para comparar el umbral sin introducir divisiones.
    let gastado_por_100 = match gastado_exacto.checked_mul(Decimal::from(100)) {
        Some(valor) => valor,
        None => return Err(ErrorGastoMensual::DesbordamientoDecimal),
    };
    let limite_por_umbral = match limite.checked_mul(Decimal::from(umbral)) {
        Some(valor) => valor,
        None => return Err(ErrorGastoMensual::DesbordamientoDecimal),
    };

    if gastado_por_100 < limite_por_umbral {
        Ok(EstadoPresupuesto::EnOrden)
    } else {
        Ok(EstadoPresupuesto::CercaDelLimite)
    }
}

/// Calcula y redondea el porcentaje consumido a un entero sin usar flotantes.
pub fn redondear_porcentaje_para_mostrar(
    gastado_exacto: Decimal,
    limite: Decimal,
) -> Result<u32, ErrorGastoMensual> {
    let porcentaje = calcular_porcentaje_consumido(gastado_exacto, limite)?;
    // Redondea únicamente para mostrar en pantalla usando estrategia estándar.
    let redondeado = porcentaje.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);

    match u32::try_from(redondeado) {
        Ok(valor) => Ok(valor),
        Err(_) => Err(ErrorGastoMensual::DesbordamientoDecimal),
    }
}

/// Evalúa el avance mensual de un presupuesto devolviendo cálculo exacto o tasas faltantes.
pub fn evaluar_avance_presupuesto(
    presupuesto: &PresupuestoMensual,
    resumen: &ResumenGastoMensual,
    moneda_presupuesto: &Moneda,
) -> Result<ResultadoAvancePresupuesto, ErrorGastoMensual> {
    // Impide devolver porcentaje o estado cuando falte alguna tasa.
    let gastado_exacto = match resumen.total_exacto_en_base {
        Some(valor) if resumen.tasas_faltantes.is_empty() => valor,
        _ => {
            return Ok(ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
                tasas_faltantes: resumen.tasas_faltantes.clone(),
                subtotales_por_moneda: resumen.subtotales_por_moneda.clone(),
            });
        }
    };

    let limite = presupuesto.monto.cantidad();
    let estado = clasificar_estado_presupuesto(gastado_exacto, limite, presupuesto.umbral_aviso)?;
    let porcentaje_mostrado = redondear_porcentaje_para_mostrar(gastado_exacto, limite)?;

    let gastado_en_base = Monto {
        cantidad: gastado_exacto.round_dp(moneda_presupuesto.decimales),
        moneda: moneda_presupuesto.codigo.clone(),
    };

    let monto_excedido = if estado == EstadoPresupuesto::Excedido {
        let excedente = match gastado_exacto.checked_sub(limite) {
            Some(valor) => valor,
            None => return Err(ErrorGastoMensual::DesbordamientoDecimal),
        };
        Some(Monto {
            cantidad: excedente.round_dp(moneda_presupuesto.decimales),
            moneda: moneda_presupuesto.codigo.clone(),
        })
    } else {
        None
    };

    Ok(ResultadoAvancePresupuesto::Calculado {
        gastado_en_base,
        porcentaje_mostrado,
        estado,
        monto_excedido,
    })
}

#[path = "gasto_mensual/historial.rs"]
mod historial;
pub use historial::{GastoVigenteLibro, extraer_gastos_vigentes_desde_eventos};

#[cfg(test)]
#[path = "gasto_mensual/pruebas.rs"]
mod tests;
