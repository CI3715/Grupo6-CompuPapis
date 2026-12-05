//! Extractor, filtros y valoración mensual de gastos vigentes del libro por categoría.
use crate::{
    CategoriaJerarquica, DatosGastoDeGrupoAplicado, DatosGastoDeGrupoCuentaResuelta,
    DatosMovimientoCorregido, DatosMovimientoRegistrado, ErrorDominio, EventoLibro,
    MesPresupuesto, Moneda, Monto, PresupuestoMensual, SubtotalMoneda, TasaCambio,
    TipoMovimiento, buscar_moneda_en, convertir_monto_a_base, error_libro,
    formatear_aviso_tasa_faltante, id_categoria_historica, ordenar_eventos_determinista,
    proyectar_libro, sumar_exacto,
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

/// Tasa de cambio aplicada para valorar un gasto en la moneda base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TasaAplicadaGasto {
    pub tasa_id: String,
    pub origen: String,
    pub destino: String,
    pub valor: Decimal,
    pub fecha: String,
    pub inversa: bool,
}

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
    let redondeado =
        porcentaje.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);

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

/// Registro de un gasto vigente del libro con cuenta, fecha, categoría, moneda y monto actual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoVigenteLibro {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub fecha: NaiveDate,
    pub categoria_id: String,
    pub moneda: String,
    pub monto_vigente: Decimal,
    pub es_gasto_de_grupo: bool,
}

#[derive(Deserialize)]
struct MovimientoHistorico {
    movimiento_id: String,
    cuenta_id: String,
    tipo_movimiento: String,
    monto: Decimal,
    categoria: String,
}

#[derive(Deserialize)]
struct CorreccionHistorica {
    movimiento_original_id: String,
    monto_ajuste: Decimal,
}

/// Extrae los gastos vigentes del libro desde eventos inmutables y falla si el libro es inconsistente.
pub fn extraer_gastos_vigentes_del_libro(
    eventos: &[EventoLibro],
) -> Result<Vec<GastoVigenteLibro>, ErrorDominio> {
    // Valida la consistencia completa del libro antes de extraer gastos.
    let libro = proyectar_libro(eventos)?;

    let mut eventos_vistos: HashSet<String> = HashSet::new();
    let mut eventos_servidor_vistos: HashSet<String> = HashSet::new();
    let mut gastos: Vec<GastoVigenteLibro> = Vec::new();
    let mut indices_grupo_por_servidor: HashMap<String, usize> = HashMap::new();
    let mut resoluciones: HashMap<String, String> = HashMap::new();

    for ev in ordenar_eventos_determinista(eventos) {
        if !eventos_vistos.insert(ev.id.clone()) {
            continue;
        }

        match ev.tipo.as_str() {
            "MovimientoRegistrado" => {
                if let Ok(d) = serde_json::from_str::<DatosMovimientoRegistrado>(&ev.datos_json) {
                    if d.tipo != TipoMovimiento::Gasto {
                        continue;
                    }
                    let fecha = NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d")
                        .map_err(|_| error_libro())?;
                    let categoria_id = match d.categoria_id {
                        Some(id) => id,
                        None => id_categoria_historica(&d.categoria, &TipoMovimiento::Gasto),
                    };
                    gastos.push(GastoVigenteLibro {
                        movimiento_id: d.movimiento_id,
                        cuenta_id: d.cuenta_id,
                        fecha,
                        categoria_id,
                        moneda: d.monto.moneda().to_string(),
                        monto_vigente: d.monto.cantidad(),
                        es_gasto_de_grupo: false,
                    });
                } else {
                    let h: MovimientoHistorico =
                        serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                    let tipo =
                        TipoMovimiento::desde_str(&h.tipo_movimiento).map_err(|_| error_libro())?;
                    if tipo != TipoMovimiento::Gasto {
                        continue;
                    }
                    let cuenta = libro.cuentas.get(&h.cuenta_id).ok_or_else(error_libro)?;
                    let fecha = ev.momento_registro.with_timezone(&Local).date_naive();
                    let categoria_id = id_categoria_historica(&h.categoria, &TipoMovimiento::Gasto);
                    gastos.push(GastoVigenteLibro {
                        movimiento_id: h.movimiento_id,
                        cuenta_id: h.cuenta_id,
                        fecha,
                        categoria_id,
                        moneda: cuenta.moneda.clone(),
                        monto_vigente: h.monto,
                        es_gasto_de_grupo: false,
                    });
                }
            }
            "MovimientoCorregido" => {
                if let Ok(d) = serde_json::from_str::<DatosMovimientoCorregido>(&ev.datos_json) {
                    // Conserva la fecha original del gasto aunque la corrección ocurra en otro mes.
                    for gasto in &mut gastos {
                        if gasto.movimiento_id == d.movimiento_original_id {
                            gasto.monto_vigente = d.monto_correcto.cantidad();
                            break;
                        }
                    }
                } else {
                    let h: CorreccionHistorica =
                        serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                    for gasto in &mut gastos {
                        if gasto.movimiento_id == h.movimiento_original_id {
                            gasto.monto_vigente =
                                sumar_exacto(gasto.monto_vigente, -h.monto_ajuste)?;
                            break;
                        }
                    }
                }
            }
            "GastoDeGrupoAplicado" => {
                let d: DatosGastoDeGrupoAplicado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Solo entra la primera copia en orden determinista por evento del servidor.
                if !eventos_servidor_vistos.insert(d.evento_servidor_id.clone()) {
                    continue;
                }
                let fecha =
                    NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").map_err(|_| error_libro())?;
                let categoria_id = match d.categoria_id {
                    Some(id) => id,
                    None => id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto),
                };
                indices_grupo_por_servidor.insert(d.evento_servidor_id, gastos.len());
                gastos.push(GastoVigenteLibro {
                    movimiento_id: d.movimiento_id,
                    cuenta_id: d.cuenta_id,
                    fecha,
                    categoria_id,
                    moneda: d.monto.moneda().to_string(),
                    monto_vigente: d.monto.cantidad(),
                    es_gasto_de_grupo: true,
                });
            }
            "GastoDeGrupoCuentaResuelta" => {
                let r: DatosGastoDeGrupoCuentaResuelta =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Los eventos vienen en orden determinista: la última resolución prevalece.
                resoluciones.insert(r.evento_servidor_id, r.cuenta_id);
            }
            _ => {}
        }
    }

    // Aplica cada resolución solo si la cuenta destino existe y comparte moneda.
    for (servidor_id, destino_id) in resoluciones {
        let idx = match indices_grupo_por_servidor.get(&servidor_id) {
            Some(i) => *i,
            None => continue,
        };
        let gasto = &mut gastos[idx];
        if gasto.cuenta_id == destino_id {
            continue;
        }
        let destino_valido = match libro.cuentas.get(&destino_id) {
            Some(cuenta) => gasto.moneda == cuenta.moneda,
            None => false,
        };
        if destino_valido {
            gasto.cuenta_id = destino_id;
        }
    }

    Ok(gastos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DatosCuentaCreada, Monto, TipoCuenta};
    use chrono::{DateTime, Duration, Utc};
    use serde::Serialize;

    fn momento(segundos: i64) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-03-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
            + Duration::seconds(segundos)
    }

    fn monto_usd(texto: &str) -> Monto {
        Monto::nuevo(texto.parse::<Decimal>().unwrap(), "USD").unwrap()
    }

    fn crear_evento<T: Serialize>(id: &str, tipo: &str, seg: i64, datos: &T) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            tipo: tipo.to_string(),
            momento_registro: momento(seg),
            dispositivo_origen: "dev-1".to_string(),
            datos_json: serde_json::to_string(datos).unwrap(),
        }
    }

    fn evento_cuenta(id: &str, cuenta_id: &str, nombre: &str, seg: i64) -> EventoLibro {
        crear_evento(
            id,
            "CuentaCreada",
            seg,
            &DatosCuentaCreada {
                cuenta_id: cuenta_id.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoCuenta::Efectivo,
                saldo_inicial: monto_usd("1000.00"),
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn evento_movimiento(
        ev_id: &str,
        mov_id: &str,
        cuenta_id: &str,
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
        categoria: &str,
        categoria_id: Option<String>,
        seg: i64,
    ) -> EventoLibro {
        crear_evento(
            ev_id,
            "MovimientoRegistrado",
            seg,
            &DatosMovimientoRegistrado {
                movimiento_id: mov_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                tipo,
                monto: monto_usd(monto),
                fecha: fecha.to_string(),
                categoria: categoria.to_string(),
                categoria_id,
                nota: None,
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn evento_correccion_gasto(
        ev_id: &str,
        ajuste_id: &str,
        mov_id: &str,
        cuenta_id: &str,
        monto_anterior: &str,
        monto_correcto: &str,
        fecha_correccion: &str,
        seg: i64,
    ) -> EventoLibro {
        let anterior = monto_anterior.parse::<Decimal>().unwrap();
        let nuevo = monto_correcto.parse::<Decimal>().unwrap();
        crear_evento(
            ev_id,
            "MovimientoCorregido",
            seg,
            &DatosMovimientoCorregido {
                ajuste_id: ajuste_id.to_string(),
                movimiento_original_id: mov_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                monto_correcto: monto_usd(monto_correcto),
                diferencia: anterior - nuevo,
                fecha: fecha_correccion.to_string(),
                nota: "Corrección".to_string(),
            },
        )
    }

    #[test]
    fn extrae_gastos_normales_con_y_sin_categoria_id() {
        let cat_comida = id_categoria_historica("Alimentación", &TipoMovimiento::Gasto);
        let cat_transporte = id_categoria_historica("Transporte", &TipoMovimiento::Gasto);
        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-1",
                "cta-1",
                TipoMovimiento::Gasto,
                "45.50",
                "2026-03-10",
                "Alimentación",
                Some(cat_comida.clone()),
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-2",
                "cta-1",
                TipoMovimiento::Gasto,
                "12.00",
                "2026-03-11",
                "Transporte",
                None,
                3,
            ),
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 2);
        assert_eq!(
            gastos[0],
            GastoVigenteLibro {
                movimiento_id: "mov-1".to_string(),
                cuenta_id: "cta-1".to_string(),
                fecha: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
                categoria_id: cat_comida,
                moneda: "USD".to_string(),
                monto_vigente: "45.50".parse().unwrap(),
                es_gasto_de_grupo: false,
            }
        );
        assert_eq!(
            gastos[1],
            GastoVigenteLibro {
                movimiento_id: "mov-2".to_string(),
                cuenta_id: "cta-1".to_string(),
                fecha: NaiveDate::from_ymd_opt(2026, 3, 11).unwrap(),
                categoria_id: cat_transporte,
                moneda: "USD".to_string(),
                monto_vigente: "12.00".parse().unwrap(),
                es_gasto_de_grupo: false,
            }
        );
    }

    #[test]
    fn aplica_correcciones_subir_bajar_anular_y_conserva_fecha_original() {
        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-sube",
                "cta-1",
                TipoMovimiento::Gasto,
                "50.00",
                "2026-03-05",
                "Salud",
                None,
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-baja",
                "cta-1",
                TipoMovimiento::Gasto,
                "80.00",
                "2026-03-15",
                "Servicios",
                None,
                3,
            ),
            evento_movimiento(
                "ev-4",
                "mov-anula",
                "cta-1",
                TipoMovimiento::Gasto,
                "30.00",
                "2026-03-20",
                "Entretenimiento",
                None,
                4,
            ),
            evento_correccion_gasto(
                "ev-5",
                "aj-1",
                "mov-sube",
                "cta-1",
                "50.00",
                "75.00",
                "2026-03-06",
                5,
            ),
            evento_correccion_gasto(
                "ev-6",
                "aj-2",
                "mov-baja",
                "cta-1",
                "80.00",
                "35.00",
                "2026-04-02",
                6,
            ),
            evento_correccion_gasto(
                "ev-7",
                "aj-3",
                "mov-anula",
                "cta-1",
                "30.00",
                "0.00",
                "2026-04-03",
                7,
            ),
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 3);

        assert_eq!(gastos[0].movimiento_id, "mov-sube");
        assert_eq!(gastos[0].monto_vigente, "75.00".parse::<Decimal>().unwrap());
        assert_eq!(
            gastos[0].fecha,
            NaiveDate::from_ymd_opt(2026, 3, 5).unwrap()
        );

        assert_eq!(gastos[1].movimiento_id, "mov-baja");
        assert_eq!(gastos[1].monto_vigente, "35.00".parse::<Decimal>().unwrap());
        assert_eq!(
            gastos[1].fecha,
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap()
        );

        assert_eq!(gastos[2].movimiento_id, "mov-anula");
        assert_eq!(gastos[2].monto_vigente, "0.00".parse::<Decimal>().unwrap());
        assert_eq!(
            gastos[2].fecha,
            NaiveDate::from_ymd_opt(2026, 3, 20).unwrap()
        );
    }

    #[test]
    fn extrae_gastos_de_grupo_con_y_sin_categoria_id_y_deserializa_json_legado() {
        let cat_salud = id_categoria_historica("Salud", &TipoMovimiento::Gasto);
        let cat_otros = id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto);

        let json_legado = r#"{
            "movimiento_id": "mov-grp-legado",
            "cuenta_id": "cta-1",
            "evento_servidor_id": "srv-legado",
            "grupo_id": "grp-1",
            "gasto_id": "g-1",
            "concepto": "Viaje · Taxi",
            "fecha": "2026-03-18",
            "monto": { "cantidad": "20.00", "moneda": "USD" },
            "incluye_centimos_redondeo": false
        }"#;

        let ev_grupo_con_cat = crear_evento(
            "ev-2",
            "GastoDeGrupoAplicado",
            2,
            &DatosGastoDeGrupoAplicado {
                movimiento_id: "mov-grp-cat".to_string(),
                cuenta_id: "cta-1".to_string(),
                evento_servidor_id: "srv-cat".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-2".to_string(),
                concepto: "Casa · Farmacia".to_string(),
                fecha: "2026-03-19".to_string(),
                monto: monto_usd("40.00"),
                incluye_centimos_redondeo: false,
                categoria_id: Some(cat_salud.clone()),
            },
        );
        let ev_grupo_sin_cat = EventoLibro {
            id: "ev-3".to_string(),
            tipo: "GastoDeGrupoAplicado".to_string(),
            momento_registro: momento(3),
            dispositivo_origen: "servidor".to_string(),
            datos_json: json_legado.to_string(),
        };

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            ev_grupo_con_cat,
            ev_grupo_sin_cat,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 2);

        assert_eq!(gastos[0].movimiento_id, "mov-grp-cat");
        assert_eq!(gastos[0].categoria_id, cat_salud);
        assert!(gastos[0].es_gasto_de_grupo);

        assert_eq!(gastos[1].movimiento_id, "mov-grp-legado");
        assert_eq!(gastos[1].categoria_id, cat_otros);
        assert!(gastos[1].es_gasto_de_grupo);
    }

    #[test]
    fn deduplica_gastos_de_grupo_por_evento_servidor_id_y_ev_id_repetido() {
        let datos_cta1 = DatosGastoDeGrupoAplicado {
            movimiento_id: "mov-grp-1".to_string(),
            cuenta_id: "cta-1".to_string(),
            evento_servidor_id: "srv-1".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Cena · Pizza".to_string(),
            fecha: "2026-03-21".to_string(),
            monto: monto_usd("25.00"),
            incluye_centimos_redondeo: false,
            categoria_id: None,
        };
        let mut datos_cta2 = datos_cta1.clone();
        datos_cta2.cuenta_id = "cta-2".to_string();

        let ev_primero = crear_evento("ev-grp-a", "GastoDeGrupoAplicado", 3, &datos_cta1);
        let ev_repetido_por_id = ev_primero.clone();
        let ev_repetido_servidor = crear_evento("ev-grp-b", "GastoDeGrupoAplicado", 4, &datos_cta2);

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_cuenta("ev-2", "cta-2", "Banco", 2),
            ev_primero,
            ev_repetido_por_id,
            ev_repetido_servidor,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].movimiento_id, "mov-grp-1");
        assert_eq!(gastos[0].cuenta_id, "cta-1");
        assert_eq!(gastos[0].monto_vigente, "25.00".parse::<Decimal>().unwrap());
    }

    fn evento_cuenta_moneda(
        id: &str,
        cuenta_id: &str,
        nombre: &str,
        moneda: &str,
        seg: i64,
    ) -> EventoLibro {
        crear_evento(
            id,
            "CuentaCreada",
            seg,
            &DatosCuentaCreada {
                cuenta_id: cuenta_id.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoCuenta::Efectivo,
                saldo_inicial: Monto::nuevo("1000.00".parse::<Decimal>().unwrap(), moneda).unwrap(),
            },
        )
    }

    #[test]
    fn aplica_cuenta_efectiva_tras_resolucion_de_gasto_de_grupo() {
        let datos = DatosGastoDeGrupoAplicado {
            movimiento_id: "mov-grp-res".to_string(),
            cuenta_id: "cta-1".to_string(),
            evento_servidor_id: "srv-res".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Cena · Tacos".to_string(),
            fecha: "2026-03-21".to_string(),
            monto: monto_usd("30.00"),
            incluye_centimos_redondeo: false,
            categoria_id: None,
        };
        let ev_grupo = crear_evento("ev-4", "GastoDeGrupoAplicado", 4, &datos);
        let ev_res_1 = crear_evento(
            "ev-5",
            "GastoDeGrupoCuentaResuelta",
            5,
            &DatosGastoDeGrupoCuentaResuelta {
                evento_servidor_id: "srv-res".to_string(),
                cuenta_id: "cta-2".to_string(),
            },
        );
        let ev_res_2 = crear_evento(
            "ev-6",
            "GastoDeGrupoCuentaResuelta",
            6,
            &DatosGastoDeGrupoCuentaResuelta {
                evento_servidor_id: "srv-res".to_string(),
                cuenta_id: "cta-3".to_string(),
            },
        );

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_cuenta("ev-2", "cta-2", "Banco", 2),
            evento_cuenta("ev-3", "cta-3", "Ahorros", 3),
            ev_grupo,
            ev_res_1,
            ev_res_2,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].cuenta_id, "cta-3");
    }

    #[test]
    fn ignora_resolucion_de_gasto_de_grupo_con_cuenta_inexistente_o_distinta_moneda() {
        let ev_grupo_inex = crear_evento(
            "ev-3",
            "GastoDeGrupoAplicado",
            3,
            &DatosGastoDeGrupoAplicado {
                movimiento_id: "mov-grp-inex".to_string(),
                cuenta_id: "cta-usd".to_string(),
                evento_servidor_id: "srv-inex".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-1".to_string(),
                concepto: "Viaje · Bus".to_string(),
                fecha: "2026-03-22".to_string(),
                monto: monto_usd("15.00"),
                incluye_centimos_redondeo: false,
                categoria_id: None,
            },
        );
        let ev_grupo_moneda = crear_evento(
            "ev-4",
            "GastoDeGrupoAplicado",
            4,
            &DatosGastoDeGrupoAplicado {
                movimiento_id: "mov-grp-moneda".to_string(),
                cuenta_id: "cta-usd".to_string(),
                evento_servidor_id: "srv-moneda".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-2".to_string(),
                concepto: "Viaje · Tren".to_string(),
                fecha: "2026-03-23".to_string(),
                monto: monto_usd("20.00"),
                incluye_centimos_redondeo: false,
                categoria_id: None,
            },
        );
        let ev_res_inex = crear_evento(
            "ev-5",
            "GastoDeGrupoCuentaResuelta",
            5,
            &DatosGastoDeGrupoCuentaResuelta {
                evento_servidor_id: "srv-inex".to_string(),
                cuenta_id: "cta-no-existe".to_string(),
            },
        );
        let ev_res_moneda = crear_evento(
            "ev-6",
            "GastoDeGrupoCuentaResuelta",
            6,
            &DatosGastoDeGrupoCuentaResuelta {
                evento_servidor_id: "srv-moneda".to_string(),
                cuenta_id: "cta-eur".to_string(),
            },
        );

        let eventos = vec![
            evento_cuenta_moneda("ev-1", "cta-usd", "Dólares", "USD", 1),
            evento_cuenta_moneda("ev-2", "cta-eur", "Euros", "EUR", 2),
            ev_grupo_inex,
            ev_grupo_moneda,
            ev_res_inex,
            ev_res_moneda,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 2);
        assert_eq!(gastos[0].cuenta_id, "cta-usd");
        assert_eq!(gastos[1].cuenta_id, "cta-usd");
    }

    #[test]
    fn excluye_ingresos_y_sus_correcciones() {
        let mut ev_corregir_ingreso = crear_evento(
            "ev-4",
            "MovimientoCorregido",
            4,
            &DatosMovimientoCorregido {
                ajuste_id: "aj-ing".to_string(),
                movimiento_original_id: "mov-ing".to_string(),
                cuenta_id: "cta-1".to_string(),
                monto_correcto: monto_usd("600.00"),
                diferencia: "100.00".parse().unwrap(),
                fecha: "2026-03-04".to_string(),
                nota: "Ajuste ingreso".to_string(),
            },
        );
        ev_corregir_ingreso.momento_registro = momento(4);

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-ing",
                "cta-1",
                TipoMovimiento::Ingreso,
                "500.00",
                "2026-03-01",
                "Salario",
                None,
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-gasto",
                "cta-1",
                TipoMovimiento::Gasto,
                "18.00",
                "2026-03-02",
                "Alimentación",
                None,
                3,
            ),
            ev_corregir_ingreso,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].movimiento_id, "mov-gasto");
    }

    fn categoria_prueba(
        id: &str,
        nombre: &str,
        tipo: TipoMovimiento,
        padre_id: Option<&str>,
        archivada: bool,
    ) -> CategoriaJerarquica {
        CategoriaJerarquica {
            id: id.to_string(),
            nombre: nombre.to_string(),
            tipo,
            padre_id: padre_id.map(str::to_string),
            archivada,
            eliminada: false,
            duplicada: false,
        }
    }

    fn gasto_prueba(
        mov_id: &str,
        fecha: (i32, u32, u32),
        categoria_id: &str,
        monto: &str,
    ) -> GastoVigenteLibro {
        GastoVigenteLibro {
            movimiento_id: mov_id.to_string(),
            cuenta_id: "cta-1".to_string(),
            fecha: NaiveDate::from_ymd_opt(fecha.0, fecha.1, fecha.2).unwrap(),
            categoria_id: categoria_id.to_string(),
            moneda: "USD".to_string(),
            monto_vigente: monto.parse().unwrap(),
            es_gasto_de_grupo: false,
        }
    }

    fn catalogo_categorias_prueba() -> Vec<CategoriaJerarquica> {
        vec![
            categoria_prueba(
                "cat-comida",
                "Alimentación",
                TipoMovimiento::Gasto,
                None,
                false,
            ),
            categoria_prueba(
                "sub-super",
                "Supermercado",
                TipoMovimiento::Gasto,
                Some("cat-comida"),
                false,
            ),
            categoria_prueba(
                "sub-rest",
                "Restaurantes",
                TipoMovimiento::Gasto,
                Some("cat-comida"),
                true,
            ),
            categoria_prueba(
                "cat-transporte",
                "Transporte",
                TipoMovimiento::Gasto,
                None,
                false,
            ),
            categoria_prueba("cat-ing", "Salario", TipoMovimiento::Ingreso, None, false),
            categoria_prueba(
                "sub-ing",
                "Bono",
                TipoMovimiento::Ingreso,
                Some("cat-ing"),
                false,
            ),
        ]
    }

    #[test]
    fn padre_suma_gastos_propios_y_de_subcategorias_incluso_archivadas() {
        let categorias = catalogo_categorias_prueba();
        let (cat, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();
        assert_eq!(cat.id, "cat-comida");
        assert!(ids.contains("cat-comida"));
        assert!(ids.contains("sub-super"));
        assert!(ids.contains("sub-rest"));
        assert!(!ids.contains("cat-transporte"));

        let gastos = vec![
            gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
            gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
            gasto_prueba("m-arch", (2026, 3, 12), "sub-rest", "15.00"),
            gasto_prueba("m-otra", (2026, 3, 14), "cat-transporte", "99.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 3);
        assert_eq!(filtrados[0].movimiento_id, "m-padre");
        assert_eq!(filtrados[1].movimiento_id, "m-sub");
        assert_eq!(filtrados[2].movimiento_id, "m-arch");
    }

    #[test]
    fn subcategoria_suma_unicamente_sus_propios_gastos() {
        let categorias = catalogo_categorias_prueba();
        let (cat, ids) = ids_categoria_con_subcategorias("sub-super", &categorias).unwrap();
        assert_eq!(cat.id, "sub-super");
        assert_eq!(ids.len(), 1);
        assert!(ids.contains("sub-super"));

        let gastos = vec![
            gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
            gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
            gasto_prueba("m-hermana", (2026, 3, 12), "sub-rest", "15.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 1);
        assert_eq!(filtrados[0].movimiento_id, "m-sub");
    }

    #[test]
    fn filtra_bordes_del_mes_calendario_y_excluye_monto_cero() {
        let categorias = catalogo_categorias_prueba();
        let (_, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();

        let gastos = vec![
            gasto_prueba("m-mes-ant", (2026, 2, 28), "cat-comida", "10.00"),
            gasto_prueba("m-dia-1", (2026, 3, 1), "cat-comida", "25.00"),
            gasto_prueba("m-anulado", (2026, 3, 15), "sub-super", "0.00"),
            gasto_prueba("m-ultimo", (2026, 3, 31), "sub-super", "40.00"),
            gasto_prueba("m-mes-sig", (2026, 4, 1), "cat-comida", "50.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 2);
        assert_eq!(filtrados[0].movimiento_id, "m-dia-1");
        assert_eq!(filtrados[1].movimiento_id, "m-ultimo");
    }

    #[test]
    fn rechaza_categorias_vacias_inexistentes_y_de_ingreso_y_convierte_a_error_dominio() {
        let categorias = catalogo_categorias_prueba();

        assert_eq!(
            ids_categoria_con_subcategorias("   ", &categorias),
            Err(ErrorGastoMensual::CategoriaVacia)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("no-existe", &categorias),
            Err(ErrorGastoMensual::CategoriaInexistente)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("cat-ing", &categorias),
            Err(ErrorGastoMensual::CategoriaDeIngreso)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("sub-ing", &categorias),
            Err(ErrorGastoMensual::CategoriaDeIngreso)
        );

        let err_cat: ErrorDominio = ErrorGastoMensual::CategoriaDeIngreso.into();
        assert_eq!(err_cat.campo, "categoria");

        let err_mes: ErrorDominio = ErrorGastoMensual::MesInvalido.into();
        assert_eq!(err_mes.campo, "mes");

        let err_tasa: ErrorDominio = ErrorGastoMensual::TasaFaltante {
            origen: "EUR".to_string(),
            destino: "USD".to_string(),
            fecha: "2026-03-10".to_string(),
        }
        .into();
        assert_eq!(err_tasa.campo, "tasa");

        let err_monto: ErrorDominio = ErrorGastoMensual::DesbordamientoDecimal.into();
        assert_eq!(err_monto.campo, "monto");
    }

    fn moneda_prueba(codigo: &str, nombre: &str, simbolo: &str, decimales: u32) -> Moneda {
        Moneda {
            codigo: codigo.to_string(),
            nombre: nombre.to_string(),
            simbolo: simbolo.to_string(),
            decimales,
        }
    }

    fn tasa_prueba(id: &str, origen: &str, destino: &str, valor: &str, fecha: &str) -> TasaCambio {
        TasaCambio {
            id: id.to_string(),
            origen: origen.to_string(),
            destino: destino.to_string(),
            valor: valor.parse().unwrap(),
            fecha: fecha.to_string(),
            fuente: "BCV".to_string(),
        }
    }

    fn gasto_moneda_prueba(
        mov_id: &str,
        fecha: (i32, u32, u32),
        categoria_id: &str,
        moneda: &str,
        monto: &str,
    ) -> GastoVigenteLibro {
        GastoVigenteLibro {
            movimiento_id: mov_id.to_string(),
            cuenta_id: "cta-1".to_string(),
            fecha: NaiveDate::from_ymd_opt(fecha.0, fecha.1, fecha.2).unwrap(),
            categoria_id: categoria_id.to_string(),
            moneda: moneda.to_string(),
            monto_vigente: monto.parse().unwrap(),
            es_gasto_de_grupo: false,
        }
    }

    #[test]
    fn caso_referencia_gasto_usa_tasa_en_su_fecha_y_no_cambia_con_tasa_posterior() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let ves = moneda_prueba("VES", "Bolívar", "Bs", 2);
        let monedas = vec![ves.clone(), usd];
        let mes = MesPresupuesto::desde_str("2026-11").unwrap();
        let gasto = gasto_moneda_prueba("m-ref", (2026, 11, 10), "cat-comida", "USD", "30.00");

        let tasas_iniciales = vec![tasa_prueba("t-1", "USD", "VES", "887.00", "2026-11-01")];
        let valorado_1 = valorar_gasto_en_fecha(&gasto, "VES", &tasas_iniciales, None).unwrap();
        assert_eq!(
            valorado_1.monto_en_base,
            "26610.00".parse::<Decimal>().unwrap()
        );

        let tasas_con_posterior = vec![
            tasa_prueba("t-1", "USD", "VES", "887.00", "2026-11-01"),
            tasa_prueba("t-2", "USD", "VES", "900.00", "2026-11-20"),
        ];
        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &ves,
            &monedas,
            &[gasto],
            &tasas_con_posterior,
            &HashMap::new(),
        )
        .unwrap();

        assert_eq!(resumen.cantidad_gastos, 1);
        assert!(resumen.tasas_faltantes.is_empty());
        assert_eq!(
            resumen.total_en_base.unwrap().cantidad(),
            "26610.00".parse::<Decimal>().unwrap()
        );
        assert_eq!(
            resumen.detalle[0].monto_en_base,
            "26610.00".parse::<Decimal>().unwrap()
        );
    }

    #[test]
    fn valora_gasto_con_tasa_inversa_y_con_tasa_conservada() {
        let gasto_eur = gasto_moneda_prueba("m-eur", (2026, 3, 10), "cat-1", "EUR", "50.00");
        let tasas = vec![tasa_prueba("t-inv", "USD", "EUR", "0.80", "2026-03-01")];

        let valorado_inv = valorar_gasto_en_fecha(&gasto_eur, "USD", &tasas, None).unwrap();
        assert_eq!(
            valorado_inv.monto_en_base,
            "62.50".parse::<Decimal>().unwrap()
        );
        assert!(valorado_inv.tasa_aplicada.as_ref().unwrap().inversa);

        let tasa_fija = TasaAplicadaGasto {
            tasa_id: "t-fija".to_string(),
            origen: "EUR".to_string(),
            destino: "USD".to_string(),
            valor: "1.15".parse().unwrap(),
            fecha: "2026-03-05".to_string(),
            inversa: false,
        };
        let valorado_fijo =
            valorar_gasto_en_fecha(&gasto_eur, "USD", &[], Some(&tasa_fija)).unwrap();
        assert_eq!(
            valorado_fijo.monto_en_base,
            "57.50".parse::<Decimal>().unwrap()
        );
        assert_eq!(valorado_fijo.tasa_aplicada, Some(tasa_fija));
    }

    #[test]
    fn acumula_multiples_monedas_y_redondea_solo_al_final() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);
        let monedas = vec![usd.clone(), eur];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let tasas = vec![tasa_prueba("t-1", "USD", "EUR", "3.00", "2026-03-01")];

        let gastos = vec![
            gasto_moneda_prueba("m-1", (2026, 3, 2), "cat-comida", "EUR", "1.00"),
            gasto_moneda_prueba("m-2", (2026, 3, 3), "cat-comida", "EUR", "1.00"),
            gasto_moneda_prueba("m-3", (2026, 3, 4), "cat-comida", "EUR", "1.00"),
            gasto_moneda_prueba("m-4", (2026, 3, 5), "cat-comida", "USD", "10.00"),
        ];

        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &usd,
            &monedas,
            &gastos,
            &tasas,
            &HashMap::new(),
        )
        .unwrap();

        assert_eq!(resumen.cantidad_gastos, 4);
        assert_eq!(
            resumen.total_en_base.unwrap().cantidad(),
            "11.00".parse::<Decimal>().unwrap()
        );
    }

    #[test]
    fn reporta_tasas_faltantes_deduplicadas_sin_inventar_total() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);
        let monedas = vec![usd.clone(), eur];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let fecha_sin_tasa = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();

        let gastos = vec![
            gasto_moneda_prueba("m-usd", (2026, 3, 5), "cat-comida", "USD", "15.00"),
            gasto_moneda_prueba("m-eur-1", (2026, 3, 10), "cat-comida", "EUR", "20.00"),
            gasto_moneda_prueba("m-eur-2", (2026, 3, 10), "cat-comida", "EUR", "30.00"),
        ];

        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &usd,
            &monedas,
            &gastos,
            &[],
            &HashMap::new(),
        )
        .unwrap();

        assert_eq!(resumen.total_en_base, None);
        assert_eq!(resumen.cantidad_gastos, 3);
        assert_eq!(resumen.detalle.len(), 1);
        assert_eq!(resumen.tasas_faltantes.len(), 1);
        assert_eq!(
            resumen.tasas_faltantes[0],
            TasaFaltanteGasto {
                origen: "EUR".to_string(),
                destino: "USD".to_string(),
                fecha: "2026-03-10".to_string(),
                mensaje: formatear_aviso_tasa_faltante("EUR", "USD", fecha_sin_tasa),
            }
        );
    }

    #[test]
    fn calcula_porcentaje_exacto_y_evalua_umbrales() {
        let p_casi = calcular_porcentaje_consumido(
            "79.999".parse::<Decimal>().unwrap(),
            "100.00".parse::<Decimal>().unwrap(),
        )
        .unwrap();
        assert_eq!(p_casi, "79.999".parse::<Decimal>().unwrap());
        assert!(!supera_umbral(p_casi, 80));

        let p_exacto = calcular_porcentaje_consumido(
            "80.00".parse::<Decimal>().unwrap(),
            "100.00".parse::<Decimal>().unwrap(),
        )
        .unwrap();
        assert_eq!(p_exacto, "80".parse::<Decimal>().unwrap());
        assert!(supera_umbral(p_exacto, 80));

        let p_exceso = calcular_porcentaje_consumido(
            "125.00".parse::<Decimal>().unwrap(),
            "100.00".parse::<Decimal>().unwrap(),
        )
        .unwrap();
        assert!(supera_umbral(p_exceso, 100));

        assert_eq!(
            calcular_porcentaje_consumido("10.00".parse::<Decimal>().unwrap(), Decimal::ZERO,),
            Err(ErrorGastoMensual::DesbordamientoDecimal)
        );
    }

    #[test]
    fn multiples_tasas_faltantes_sin_duplicados_ordenadas_y_subtotales_sin_consolidar() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);
        let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
        let monedas = vec![usd.clone(), eur, ves];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();

        let gastos = vec![
            gasto_moneda_prueba("m-1", (2026, 3, 15), "cat-comida", "VES", "500.00"),
            gasto_moneda_prueba("m-2", (2026, 3, 10), "cat-comida", "EUR", "20.00"),
            gasto_moneda_prueba("m-3", (2026, 3, 10), "cat-comida", "VES", "300.50"),
            gasto_moneda_prueba("m-4", (2026, 3, 10), "cat-comida", "EUR", "15.25"),
            gasto_moneda_prueba("m-5", (2026, 3, 15), "cat-comida", "VES", "250.00"),
            gasto_moneda_prueba("m-6", (2026, 3, 12), "cat-comida", "USD", "40.00"),
        ];

        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &usd,
            &monedas,
            &gastos,
            &[],
            &HashMap::new(),
        )
        .unwrap();

        assert_eq!(resumen.total_en_base, None);
        assert_eq!(resumen.total_exacto_en_base, None);
        assert_eq!(resumen.tasas_faltantes.len(), 3);

        let claves_faltantes: Vec<(&str, &str, &str)> = resumen
            .tasas_faltantes
            .iter()
            .map(|t| (t.fecha.as_str(), t.origen.as_str(), t.destino.as_str()))
            .collect();
        assert_eq!(
            claves_faltantes,
            vec![
                ("2026-03-10", "EUR", "USD"),
                ("2026-03-10", "VES", "USD"),
                ("2026-03-15", "VES", "USD"),
            ]
        );

        assert_eq!(
            resumen.subtotales_por_moneda,
            vec![
                SubtotalMoneda {
                    codigo: "EUR".to_string(),
                    simbolo: "€".to_string(),
                    subtotal: "35.25".to_string(),
                },
                SubtotalMoneda {
                    codigo: "USD".to_string(),
                    simbolo: "$".to_string(),
                    subtotal: "40.00".to_string(),
                },
                SubtotalMoneda {
                    codigo: "VES".to_string(),
                    simbolo: "Bs.".to_string(),
                    subtotal: "1050.50".to_string(),
                },
            ]
        );
    }

    #[test]
    fn conversion_inversa_conserva_total_exacto_y_redondea_total_en_base() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);
        let monedas = vec![usd.clone(), eur];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let tasas = vec![tasa_prueba("t-1", "USD", "EUR", "3.00", "2026-03-01")];
        let gastos = vec![gasto_moneda_prueba(
            "m-1",
            (2026, 3, 5),
            "cat-comida",
            "EUR",
            "2.00",
        )];

        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &usd,
            &monedas,
            &gastos,
            &tasas,
            &HashMap::new(),
        )
        .unwrap();

        assert!(resumen.tasas_faltantes.is_empty());
        let esperado_exacto = "2.00"
            .parse::<Decimal>()
            .unwrap()
            .checked_div("3.00".parse::<Decimal>().unwrap())
            .unwrap();
        assert_eq!(resumen.total_exacto_en_base, Some(esperado_exacto));
        assert_eq!(
            resumen.total_en_base.as_ref().unwrap().cantidad(),
            "0.67".parse::<Decimal>().unwrap()
        );
        assert_ne!(
            resumen.total_exacto_en_base.unwrap(),
            resumen.total_en_base.as_ref().unwrap().cantidad()
        );
        assert_eq!(
            resumen.subtotales_por_moneda,
            vec![SubtotalMoneda {
                codigo: "EUR".to_string(),
                simbolo: "€".to_string(),
                subtotal: "2.00".to_string(),
            }]
        );
    }

    fn presupuesto_prueba(
        categoria_id: &str,
        monto: &str,
        moneda: &str,
        umbral_aviso: u8,
    ) -> PresupuestoMensual {
        PresupuestoMensual {
            categoria_id: categoria_id.to_string(),
            categoria_nombre: "Alimentación".to_string(),
            monto: Monto::nuevo(monto.parse::<Decimal>().unwrap(), moneda).unwrap(),
            umbral_aviso,
            vigente_desde: "2026-03".to_string(),
        }
    }

    fn resumen_con_total_exacto(
        categoria_id: &str,
        moneda: &Moneda,
        total_exacto: Decimal,
    ) -> ResumenGastoMensual {
        ResumenGastoMensual {
            categoria_id: categoria_id.to_string(),
            categoria_nombre: "Alimentación".to_string(),
            mes: "2026-03".to_string(),
            moneda_base: moneda.codigo.clone(),
            total_en_base: Some(Monto {
                cantidad: total_exacto.round_dp(moneda.decimales),
                moneda: moneda.codigo.clone(),
            }),
            total_exacto_en_base: Some(total_exacto),
            subtotales_por_moneda: Vec::new(),
            cantidad_gastos: 1,
            tasas_faltantes: Vec::new(),
            detalle: Vec::new(),
        }
    }

    #[test]
    fn evalua_cuatro_casos_especificacion_presupuesto() {
        let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
        let presupuesto = presupuesto_prueba("cat-comida", "60000.00", "VES", 80);

        let caso_33 = resumen_con_total_exacto("cat-comida", &ves, "20000.00".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&presupuesto, &caso_33, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("20000.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 33,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        let caso_78 = resumen_con_total_exacto("cat-comida", &ves, "46610.00".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&presupuesto, &caso_78, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("46610.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 78,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        let caso_86 = resumen_con_total_exacto("cat-comida", &ves, "51610.00".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&presupuesto, &caso_86, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("51610.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 86,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        let caso_101 = resumen_con_total_exacto("cat-comida", &ves, "60610.00".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&presupuesto, &caso_101, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("60610.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 101,
                estado: EstadoPresupuesto::Excedido,
                monto_excedido: Some(Monto::nuevo("610.00".parse().unwrap(), "VES").unwrap()),
            }
        );
    }

    #[test]
    fn casos_borde_clasificacion_exacta_y_redondeo_presupuesto() {
        let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);

        // Borde 1: 799.60 / 1000.00 -> porcentaje mostrado 80, pero estado exacto EnOrden.
        let p_1000 = presupuesto_prueba("cat-comida", "1000.00", "VES", 80);
        let r_borde_1 = resumen_con_total_exacto("cat-comida", &ves, "799.60".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&p_1000, &r_borde_1, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("799.60".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        // Borde 2: 60000.01 / 60000.00 -> porcentaje mostrado 100, pero estado Excedido.
        let p_60000 = presupuesto_prueba("cat-comida", "60000.00", "VES", 80);
        let r_borde_2 = resumen_con_total_exacto("cat-comida", &ves, "60000.01".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&p_60000, &r_borde_2, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("60000.01".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 100,
                estado: EstadoPresupuesto::Excedido,
                monto_excedido: Some(Monto::nuevo("0.01".parse().unwrap(), "VES").unwrap()),
            }
        );

        // Borde 3: 100.00 / 100.00 -> igual al límite sigue siendo CercaDelLimite.
        let p_100 = presupuesto_prueba("cat-comida", "100.00", "VES", 80);
        let r_borde_3 = resumen_con_total_exacto("cat-comida", &ves, "100.00".parse().unwrap());
        assert_eq!(
            evaluar_avance_presupuesto(&p_100, &r_borde_3, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("100.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 100,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        // Borde 4: total exacto 60000.004 por tasa inversa sigue siendo Excedido antes de redondear.
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let monedas = vec![ves.clone(), eur];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let tasas = vec![tasa_prueba("t-inv", "VES", "EUR", "3.00", "2026-03-01")];
        let gastos = vec![gasto_moneda_prueba(
            "m-inv",
            (2026, 3, 5),
            "cat-comida",
            "EUR",
            "180000.012",
        )];
        let resumen_inv = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &ves,
            &monedas,
            &gastos,
            &tasas,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            resumen_inv.total_exacto_en_base,
            Some("60000.004".parse::<Decimal>().unwrap())
        );
        assert_eq!(
            evaluar_avance_presupuesto(&p_60000, &resumen_inv, &ves).unwrap(),
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: Monto::nuevo("60000.00".parse().unwrap(), "VES").unwrap(),
                porcentaje_mostrado: 100,
                estado: EstadoPresupuesto::Excedido,
                monto_excedido: Some(Monto::nuevo("0.00".parse().unwrap(), "VES").unwrap()),
            }
        );
    }

    #[test]
    fn evalua_presupuesto_pendiente_cuando_faltan_tasas() {
        let cat = categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        );
        let usd = moneda_prueba("USD", "Dólar", "$", 2);
        let eur = moneda_prueba("EUR", "Euro", "€", 2);
        let monedas = vec![usd.clone(), eur];
        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let gastos = vec![
            gasto_moneda_prueba("m-1", (2026, 3, 5), "cat-comida", "USD", "15.00"),
            gasto_moneda_prueba("m-2", (2026, 3, 10), "cat-comida", "EUR", "25.00"),
        ];
        let resumen = calcular_resumen_gasto_mensual(
            &cat,
            mes,
            &usd,
            &monedas,
            &gastos,
            &[],
            &HashMap::new(),
        )
        .unwrap();
        let presupuesto = presupuesto_prueba("cat-comida", "100.00", "USD", 80);

        let resultado = evaluar_avance_presupuesto(&presupuesto, &resumen, &usd).unwrap();
        assert_eq!(
            resultado,
            ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
                tasas_faltantes: resumen.tasas_faltantes,
                subtotales_por_moneda: resumen.subtotales_por_moneda,
            }
        );
    }
}
