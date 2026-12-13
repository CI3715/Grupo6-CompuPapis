use super::*;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluacionMovimiento {
    pub deja_saldo_negativo: bool,
    pub saldo_resultante: String,
}

pub fn evaluar_movimiento<R: RepositorioEventos>(
    repo: &R,
    cuenta_id: &str,
    tipo: &str,
    monto: &str,
) -> Result<EvaluacionMovimiento, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let libro = proyectar_libro(&eventos)?;
    let cuenta = libro
        .cuentas
        .get(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta seleccionada no existe."))?;

    let tipo = TipoMovimiento::desde_str(tipo)?;
    // Calcula y formatea el saldo resultante con la escala de la moneda
    let moneda = buscar_moneda_en(&cuenta.moneda, &libro.monedas)?;

    let monto = Monto::desde_str_con_moneda(monto, &moneda, "monto", false)?;
    let efecto = match tipo {
        TipoMovimiento::Ingreso => monto.cantidad(),
        TipoMovimiento::Gasto => -monto.cantidad(),
    };
    let saldo = sumar_exacto(cuenta.saldo_actual()?, efecto)?;
    validar_efecto_subtotal(&libro, &cuenta.moneda, efecto)?;
    Ok(EvaluacionMovimiento {
        deja_saldo_negativo: tipo == TipoMovimiento::Gasto && saldo < Decimal::ZERO,
        saldo_resultante: format!("{:.*}", moneda.decimales as usize, saldo),
    })
}

/// El adaptador obtiene hoy del reloj local del dispositivo; las pruebas inyectan una fecha civil.
pub fn validar_fecha_movimiento(fecha: &str, hoy: NaiveDate) -> Result<NaiveDate, ErrorDominio> {
    let fecha = NaiveDate::parse_from_str(fecha.trim(), "%Y-%m-%d").map_err(|_| {
        ErrorDominio::nuevo("fecha", "La fecha debe tener el formato válido AAAA-MM-DD.")
    })?;
    if fecha > hoy {
        return Err(ErrorDominio::nuevo(
            "fecha",
            "No se permiten movimientos con fecha futura.",
        ));
    }
    Ok(fecha)
}

// Dependencia mínima de aplicación para consultar_patrimonio. Reutiliza el libro,
// catálogo y moneda base existentes; no guarda conversiones ni saldos derivados.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaPatrimonio {
    pub cuenta_id: String,
    pub nombre: String,
    pub moneda: String,
    pub saldo: String,
    pub tasa: Option<TasaCambio>,
    pub inversa: bool,
    pub en_base: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtotalPatrimonio {
    pub codigo: String,
    pub simbolo: String,
    pub subtotal: String,
    pub tasa: Option<TasaCambio>,
    pub inversa: bool,
    pub en_base: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ParFaltante {
    pub origen: String,
    pub destino: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patrimonio {
    pub moneda_base: String,
    pub fecha: String,
    pub filas: Vec<FilaPatrimonio>,
    pub subtotales: Vec<SubtotalPatrimonio>,
    pub total: Option<String>,
    pub faltantes: Vec<ParFaltante>,
}

pub fn ejecutar_consultar_patrimonio<R: RepositorioEventos>(
    repo: &R,
    fecha: Option<&str>,
    hoy: NaiveDate,
) -> Result<Patrimonio, ErrorDominio> {
    let dia = match fecha {
        Some(f) => validar_fecha_movimiento(f, hoy)?,
        None => hoy,
    };
    let fecha = dia.to_string();
    let eventos = repo.obtener_eventos().map_err(|_| error_libro())?;
    let libro = proyectar_libro(&eventos)?;
    let base = buscar_moneda_en(&libro.moneda_base, &libro.monedas)?;
    let resumen = calcular_saldos_en_fecha(&libro, dia)?;
    let convertir = |cantidad: Decimal,
                     moneda: &str|
     -> Result<(Option<Decimal>, Option<TasaCambio>, bool), ErrorDominio> {
        match convertir_monto_a_base(cantidad, moneda, &base.codigo, dia, &libro.tasas) {
            Ok((valor, tasa, inversa)) => Ok((Some(valor), tasa, inversa)),
            Err(e) if e.campo == "tasa" => Ok((None, None, false)),
            Err(e) => Err(e),
        }
    };
    let mut filas = Vec::new();
    for cuenta in resumen.cuentas {
        let moneda = buscar_moneda_en(cuenta.moneda(), &libro.monedas)?;
        let (en_base, tasa, inversa) = convertir(cuenta.saldo().cantidad(), cuenta.moneda())?;
        filas.push(FilaPatrimonio {
            cuenta_id: cuenta.id().to_string(),
            nombre: cuenta.nombre().to_string(),
            moneda: cuenta.moneda().to_string(),
            saldo: format!(
                "{:.*}",
                moneda.decimales as usize,
                cuenta.saldo().cantidad()
            ),
            tasa,
            inversa,
            en_base: en_base.map(|v| v.to_string()),
        });
    }
    let mut subtotales = Vec::new();
    let mut faltantes = Vec::new();
    let mut total = Decimal::ZERO;
    for subtotal in resumen.subtotales {
        let cantidad = Decimal::from_str_exact(&subtotal.subtotal).map_err(|_| error_libro())?;
        let (en_base, tasa, inversa) = convertir(cantidad, &subtotal.codigo)?;
        if let Some(valor) = en_base {
            total = sumar_exacto(total, valor)?;
        } else {
            faltantes.push(ParFaltante {
                origen: subtotal.codigo.clone(),
                destino: base.codigo.clone(),
            });
        }
        subtotales.push(SubtotalPatrimonio {
            codigo: subtotal.codigo,
            simbolo: subtotal.simbolo,
            subtotal: subtotal.subtotal,
            tasa,
            inversa,
            en_base: en_base.map(|v| v.to_string()),
        });
    }
    Ok(Patrimonio {
        moneda_base: base.codigo,
        fecha,
        filas,
        subtotales,
        total: if faltantes.is_empty() {
            Some(format!(
                "{:.*}",
                base.decimales as usize,
                total.round_dp(base.decimales)
            ))
        } else {
            None
        },
        faltantes,
    })
}

// Calcula saldos por cuenta y subtotales por moneda hasta una fecha dada
pub(crate) fn calcular_saldos_en_fecha(
    libro: &ProyeccionLibro,
    fecha_consulta: NaiveDate,
) -> Result<ResumenCuentas, ErrorDominio> {
    let mut cuentas = Vec::new();
    let mut mapa_subtotales: BTreeMap<String, Decimal> = BTreeMap::new();

    // Recorre las cuentas respectando el orden en que fueron creadas
    for id in &libro.cuentas_orden {
        if let Some(c) = libro.cuentas.get(id) {
            if c.fecha_creacion > fecha_consulta.to_string() {
                continue;
            }
            let saldo_fecha = c.saldo_en_fecha(fecha_consulta)?;
            let moneda = buscar_moneda_en(&c.moneda, &libro.monedas)?;

            // Acumula el subtotal exacto correspondiente a la moneda de la cuenta
            let subtotal = mapa_subtotales
                .entry(c.moneda.clone())
                .or_insert(Decimal::ZERO);
            *subtotal = sumar_exacto(*subtotal, saldo_fecha)?;

            cuentas.push(Cuenta::nueva(
                c.id.clone(),
                c.nombre.clone(),
                c.tipo.clone(),
                c.moneda.clone(),
                Monto {
                    cantidad: saldo_fecha.round_dp(moneda.decimales),
                    moneda: c.moneda.clone(),
                },
            ));
        }
    }

    let mut subtotales = Vec::new();

    // Formatea cada subtotal respetando la escala decimal de su moneda
    for (codigo, total_dec) in mapa_subtotales {
        let info_moneda = buscar_moneda_en(&codigo, &libro.monedas)?;
        subtotales.push(SubtotalMoneda {
            codigo,
            simbolo: info_moneda.simbolo,
            subtotal: format!(
                "{:.*}",
                info_moneda.decimales as usize,
                total_dec.round_dp(info_moneda.decimales)
            ),
        });
    }

    Ok(ResumenCuentas {
        cuentas,
        subtotales,
    })
}

/// Tasa original seleccionada y sentido de aplicación. Las tasas se reciben
/// en orden de inserción del libro, con las anuladas ya excluidas.
#[derive(Debug, Clone, PartialEq)]
pub struct TasaAplicable {
    pub tasa: Option<TasaCambio>,
    pub inversa: bool,
}

pub fn formatear_aviso_tasa_faltante(origen: &str, base: &str, fecha: NaiveDate) -> String {
    format!(
        "Falta una tasa de {} a {} con fecha igual o anterior al {}",
        origen.trim().to_uppercase(),
        base.trim().to_uppercase(),
        fecha.format("%d/%m/%Y")
    )
}

pub fn buscar_tasa_aplicable(
    origen: &str,
    moneda_base: &str,
    fecha: NaiveDate,
    tasas: &[TasaCambio],
) -> Result<TasaAplicable, ErrorDominio> {
    let origen = origen.trim().to_uppercase();
    let base = moneda_base.trim().to_uppercase();
    if origen == base {
        return Ok(TasaAplicable {
            tasa: None,
            inversa: false,
        });
    }
    // Prioridad a la directa vigente; la inversa solo se usa si no hay directa.
    for inversa in [false, true] {
        let (desde, hasta) = if inversa {
            (&base, &origen)
        } else {
            (&origen, &base)
        };
        let mut mejor: Option<(NaiveDate, &TasaCambio)> = None;
        for tasa in tasas
            .iter()
            .filter(|t| &t.origen == desde && &t.destino == hasta)
        {
            let (dia, fin) = tasa.periodo().map_err(|_| error_libro())?;

            if tasa.valor <= Decimal::ZERO || tasa.valor.scale() > 8 {
                return Err(error_libro());
            }

            // No usamos tasas que aun no empiezan o que ya vencieron
            if fecha < dia || fin.is_some_and(|f| fecha > f) {
                continue;
            }

            if mejor.as_ref().is_none_or(|(anterior, _)| dia >= *anterior) {
                mejor = Some((dia, tasa));
            }
        }
        if let Some((_, tasa)) = mejor {
            return Ok(TasaAplicable {
                tasa: Some(tasa.clone()),
                inversa,
            });
        }
    }
    Err(ErrorDominio::nuevo(
        "tasa",
        &formatear_aviso_tasa_faltante(&origen, &base, fecha),
    ))
}

/// Convierte sin redondeo de presentación ni multiplicar por una inversa
/// previamente aproximada: en sentido inverso divide directamente por la tasa.
pub fn convertir_monto_a_base(
    cantidad: Decimal,
    origen: &str,
    base: &str,
    fecha: NaiveDate,
    tasas: &[TasaCambio],
) -> Result<(Decimal, Option<TasaCambio>, bool), ErrorDominio> {
    let aplicable = buscar_tasa_aplicable(origen, base, fecha, tasas)?;
    let convertido = convertir_con_tasa_aplicada(cantidad, &aplicable)?;
    Ok((convertido, aplicable.tasa, aplicable.inversa))
}

// Usamos una tasa que ya encontramos sin buscarla de nuevo
pub(crate) fn convertir_con_tasa_aplicada(
    cantidad: Decimal,
    aplicable: &TasaAplicable,
) -> Result<Decimal, ErrorDominio> {
    let convertido = match &aplicable.tasa {
        None => Some(cantidad),
        Some(t) if aplicable.inversa => cantidad.checked_div(t.valor),
        Some(t) => cantidad.checked_mul(t.valor),
    }
    .ok_or_else(|| {
        ErrorDominio::nuevo("valor", "La conversión excede el rango decimal permitido.")
    })?;

    Ok(convertido)
}
