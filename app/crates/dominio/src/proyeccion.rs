//! Proyección inmutable del libro local y vistas derivadas (INV-04, INV-05, INV-13).
use super::*;
use std::collections::HashMap;
use std::str::FromStr;

/// Valida que un conjunto completo de eventos proyecta un libro coherente y sin errores.
pub fn validar_proyeccion_eventos(eventos: &[EventoLibro]) -> Result<(), ErrorDominio> {
    proyectar_libro(eventos).map(|_| ())
}

// ==========================================
// PROYECCIÓN DEL LIBRO (INV-04, INV-05, INV-13)
// ==========================================
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovimientoVista {
    pub id: String,
    pub fecha: String,
    pub tipo: String, // "ingreso" | "gasto" | "ajuste"
    pub categoria: String,
    pub categoria_id: Option<String>,
    pub nota: Option<String>,
    pub monto: String, // Con signo de efecto en cuenta, ej: "800.00", "-500.00", "450.00"
    pub monto_vigente: String, // Para mostrar al corregir
    pub corregido: bool,
    pub es_ajuste: bool,
    pub referencia_id: Option<String>,
    pub es_gasto_de_grupo: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposicionSaldo {
    pub inicial: String,
    pub ingresos: String,
    pub gastos: String,
    pub ajustes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetalleCuenta {
    pub saldo_actual: String,
    pub composicion: ComposicionSaldo,
    pub movimientos: Vec<MovimientoVista>,
}

pub(crate) struct EstadoCuentaInterno {
    pub(crate) id: String,
    pub(crate) nombre: String,
    pub(crate) tipo: TipoCuenta,
    pub(crate) moneda: String,
    pub(crate) inicial: Decimal,
    pub(crate) fecha_creacion: String,
    pub(crate) ingresos: Decimal,
    pub(crate) gastos: Decimal,
    pub(crate) ajustes: Decimal,
    pub(crate) movimientos: Vec<MovimientoVista>,
    // Mapa movimiento_original_id -> (TipoMovimiento, monto_vigente_positivo, categoria, fecha)
    pub(crate) originales: HashMap<String, (TipoMovimiento, Decimal, String, String)>,
    pub(crate) gastos_de_grupo: HashSet<String>,
}

impl EstadoCuentaInterno {
    // INV-05: Saldo actual = saldo inicial + ingresos - gastos ± ajustes
    pub(crate) fn saldo_actual(&self) -> Result<Decimal, ErrorDominio> {
        sumar_exacto(
            sumar_exacto(sumar_exacto(self.inicial, self.ingresos)?, -self.gastos)?,
            self.ajustes,
        )
    }

    // Calcula el saldo sumando movimientos y ajustes hasta la fecha indicada
    pub(crate) fn saldo_en_fecha(
        &self,
        fecha_consulta: NaiveDate,
    ) -> Result<Decimal, ErrorDominio> {
        let mut saldo = self.inicial;

        // Filtra cada movimiento registrado cuya fecha no supere la fecha consultada
        for mov in &self.movimientos {
            let dia = match NaiveDate::parse_from_str(&mov.fecha, "%Y-%m-%d") {
                Ok(d) => d,
                Err(_) => return Err(error_libro()),
            };

            if dia <= fecha_consulta {
                let monto = match Decimal::from_str(&mov.monto) {
                    Ok(n) => n,
                    Err(_) => return Err(error_libro()),
                };
                saldo = sumar_exacto(saldo, monto)?;
            }
        }

        Ok(saldo)
    }
}

pub(crate) struct ProyeccionLibro {
    pub(crate) cuentas_orden: Vec<String>,
    pub(crate) cuentas: HashMap<String, EstadoCuentaInterno>,
    pub(crate) categorias: Vec<Categoria>,
    // Almacena el catálogo dinámico de monedas y la moneda base activa
    pub(crate) monedas: Vec<Moneda>,
    pub(crate) tasas: Vec<TasaCambio>,
    pub(crate) moneda_base: String,
    pub(crate) eventos_servidor_aplicados: HashSet<String>,
}

pub(crate) fn error_libro() -> ErrorDominio {
    ErrorDominio::nuevo(
        "almacenamiento",
        "El libro contiene un evento incompatible o inconsistente. Conserva el archivo de almacenamiento local para revisar sus datos; no se ha modificado.",
    )
}

pub(crate) fn sumar_exacto(a: Decimal, b: Decimal) -> Result<Decimal, ErrorDominio> {
    a.checked_add(b)
        .ok_or_else(|| ErrorDominio::nuevo("monto", "El monto excede el rango decimal permitido."))
}

#[derive(Deserialize)]
struct MovimientoHistorico {
    movimiento_id: String,
    cuenta_id: String,
    tipo_movimiento: String,
    monto: Decimal,
    categoria: String,
    nota: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MovimientoAlmacenado {
    Actual(DatosMovimientoRegistrado),
    Historico(MovimientoHistorico),
}

#[derive(Deserialize)]
struct CorreccionHistorica {
    ajuste_id: String,
    movimiento_original_id: String,
    cuenta_id: String,
    monto_ajuste: Decimal,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CorreccionAlmacenada {
    Actual(DatosMovimientoCorregido),
    Historica(CorreccionHistorica),
}

pub fn datos_evento_validos(tipo: &str, datos: &str) -> bool {
    // Vemos si los datos corresponden al evento
    match tipo {
        "CuentaCreada" => serde_json::from_str::<DatosCuentaCreada>(datos).is_ok(),
        "CategoriaCreada" => serde_json::from_str::<DatosCategoriaCreada>(datos).is_ok(),
        "CategoriaJerarquicaCreada" => serde_json::from_str::<CategoriaCreadaV2>(datos).is_ok(),
        "CategoriaRenombrada" => serde_json::from_str::<CategoriaRenombrada>(datos).is_ok(),
        "CategoriaArchivada" | "CategoriaEliminada" => {
            serde_json::from_str::<CategoriaModificada>(datos).is_ok()
        }
        "MovimientoRegistrado" => serde_json::from_str::<MovimientoAlmacenado>(datos).is_ok(),
        "MovimientoCorregido" => serde_json::from_str::<CorreccionAlmacenada>(datos).is_ok(),
        "GastoDeGrupoAplicado" => serde_json::from_str::<DatosGastoDeGrupoAplicado>(datos).is_ok(),
        "GastoDeGrupoCuentaResuelta" => {
            serde_json::from_str::<DatosGastoDeGrupoCuentaResuelta>(datos)
                .map(|d| !d.evento_servidor_id.is_empty() && !d.cuenta_id.is_empty())
                .unwrap_or(false)
        }
        "MonedaCreada" => serde_json::from_str::<Moneda>(datos).is_ok(),
        "TasaRegistrada" => serde_json::from_str::<TasaCambio>(datos).is_ok(),
        "TasaEliminada" => serde_json::from_str::<DatosTasaEliminada>(datos).is_ok(),
        "MonedaBaseCambiada" => serde_json::from_str::<DatosMonedaBaseCambiada>(datos).is_ok(),
        "PresupuestoDefinido" => serde_json::from_str::<DatosPresupuestoDefinido>(datos).is_ok(),
        "PresupuestoCambiado" => serde_json::from_str::<DatosPresupuestoCambiado>(datos).is_ok(),
        "PresupuestoQuitado" => serde_json::from_str::<DatosPresupuestoQuitado>(datos).is_ok(),
        _ => false,
    }
}

pub(crate) fn proyectar_libro(eventos: &[EventoLibro]) -> Result<ProyeccionLibro, ErrorDominio> {
    let arbol_categorias = proyectar_categorias(eventos)?;
    let categorias_por_id: HashMap<&str, &CategoriaJerarquica> = arbol_categorias
        .iter()
        .map(|categoria| (categoria.id.as_str(), categoria))
        .collect();
    let mut categorias_movimiento: HashMap<String, String> = HashMap::new();
    let mut eventos_aplicados = HashMap::new();
    let mut cuentas_orden = Vec::new();
    let mut cuentas: HashMap<String, EstadoCuentaInterno> = HashMap::new();
    let mut categorias = categorias_de_fabrica();
    // Inicializa el catálogo con las monedas de fábrica y USD como base
    let mut monedas = catalogo_monedas();
    let mut tasas = Vec::new();
    let mut moneda_base = "USD".to_string();
    let mut ids_movimientos = HashSet::new();
    let mut eventos_servidor_aplicados = HashSet::new();
    let mut gastos_por_servidor: HashMap<String, DatosGastoDeGrupoAplicado> = HashMap::new();
    // Resoluciones del usuario por gasto del servidor; se aplican al final. BTreeMap para
    // que el orden de aplicación sea siempre el mismo en todos los dispositivos.
    let mut resoluciones: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();

    let ordenados = ordenar_eventos_determinista(eventos);

    for ev in ordenados {
        if let Some(anterior) = eventos_aplicados.insert(ev.id.clone(), ev) {
            if !eventos_equivalentes(anterior, ev) {
                return Err(error_libro());
            }
            continue;
        }
        let fecha_registro = ev
            .momento_registro
            .with_timezone(&Local)
            .date_naive()
            .to_string();
        match ev.tipo.as_str() {
            "MonedaCreada" => {
                let m: Moneda = match serde_json::from_str(&ev.datos_json) {
                    Ok(dato) => dato,
                    Err(_) => return Err(error_libro()),
                };

                // Valida e incorpora una moneda propia al catálogo en memoria
                match validar_moneda(&m.codigo, &m.nombre, &m.simbolo, m.decimales, &monedas) {
                    Ok(nueva) => {
                        if nueva == m {
                            monedas.push(nueva);
                        } else {
                            return Err(error_libro());
                        }
                    }
                    Err(_) => return Err(error_libro()),
                }
            }

            "TasaRegistrada" => {
                let t: TasaCambio = match serde_json::from_str(&ev.datos_json) {
                    Ok(dato) => dato,
                    Err(_) => return Err(error_libro()),
                };

                if t.id != ev.id {
                    return Err(error_libro());
                }

                // Revisamos la tasa antes de añadirla
                match validar_tasa(
                    &t.id,
                    &t.origen,
                    &t.destino,
                    &t.valor.to_string(),
                    &t.fecha,
                    &t.fuente,
                    &monedas,
                    ev.momento_registro.with_timezone(&Local).date_naive(),
                ) {
                    Ok(nueva) => {
                        if nueva == t {
                            tasas.push(nueva);
                        } else {
                            return Err(error_libro());
                        }
                    }
                    Err(_) => return Err(error_libro()),
                }
            }

            "TasaEliminada" => {
                let dato: DatosTasaEliminada = match serde_json::from_str(&ev.datos_json) {
                    Ok(d) => d,
                    Err(_) => return Err(error_libro()),
                };

                // Buscamos la tasa que se eliminó
                let pos = tasas.iter().position(|t| t.id == dato.tasa_id);

                match pos {
                    Some(i) => {
                        tasas.remove(i);
                    }
                    None => return Err(error_libro()),
                }
            }

            "MonedaBaseCambiada" => {
                let dato: DatosMonedaBaseCambiada = match serde_json::from_str(&ev.datos_json) {
                    Ok(d) => d,
                    Err(_) => return Err(error_libro()),
                };

                // Actualiza la moneda base si su código existe en el catálogo
                if buscar_moneda_en(&dato.codigo, &monedas).is_err() {
                    return Err(error_libro());
                }

                moneda_base = dato.codigo;
            }

            "CuentaCreada" => {
                let d: DatosCuentaCreada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Valida la moneda y el saldo inicial usando el catálogo dinámico
                let moneda = buscar_moneda_en(d.saldo_inicial.moneda(), &monedas)
                    .map_err(|_| error_libro())?;

                let inicial = Monto::desde_str_con_moneda(
                    &d.saldo_inicial.cantidad().to_string(),
                    &moneda,
                    "saldo_inicial",
                    true,
                )
                .map_err(|_| error_libro())?;

                if d.cuenta_id.is_empty()
                    || d.nombre.trim().is_empty()
                    || cuentas.contains_key(&d.cuenta_id)
                    || cuentas
                        .values()
                        .any(|c| c.nombre.to_lowercase() == d.nombre.trim().to_lowercase())
                {
                    return Err(error_libro());
                }
                cuentas_orden.push(d.cuenta_id.clone());
                cuentas.insert(
                    d.cuenta_id.clone(),
                    EstadoCuentaInterno {
                        id: d.cuenta_id,
                        nombre: d.nombre,
                        tipo: d.tipo,
                        moneda: inicial.moneda().to_string(),
                        inicial: inicial.cantidad(),
                        fecha_creacion: fecha_registro,
                        ingresos: Decimal::ZERO,
                        gastos: Decimal::ZERO,
                        ajustes: Decimal::ZERO,
                        movimientos: Vec::new(),
                        originales: HashMap::new(),
                        gastos_de_grupo: HashSet::new(),
                    },
                );
            }
            "CategoriaCreada" => {
                let d: DatosCategoriaCreada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                if d.nombre.trim().is_empty() {
                    return Err(error_libro());
                }
                if !categorias
                    .iter()
                    .any(|c| c.tipo == d.tipo && c.nombre.to_lowercase() == d.nombre.to_lowercase())
                {
                    categorias.push(Categoria {
                        nombre: d.nombre,
                        tipo: d.tipo,
                    });
                }
            }
            "CategoriaJerarquicaCreada"
            | "CategoriaRenombrada"
            | "CategoriaArchivada"
            | "CategoriaEliminada" => {}
            "MovimientoRegistrado" => {
                let almacenado: MovimientoAlmacenado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let d = match almacenado {
                    MovimientoAlmacenado::Actual(d) => d,
                    MovimientoAlmacenado::Historico(d) => {
                        let cta = cuentas.get(&d.cuenta_id).ok_or_else(error_libro)?;
                        // obtiene la moneda de la cuenta desde el catálogo dinámico
                        let moneda =
                            buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                        DatosMovimientoRegistrado {
                            movimiento_id: d.movimiento_id,
                            cuenta_id: d.cuenta_id,
                            tipo: TipoMovimiento::desde_str(&d.tipo_movimiento)
                                .map_err(|_| error_libro())?,
                            monto: Monto::desde_str_con_moneda(
                                &d.monto.to_string(),
                                &moneda,
                                "monto",
                                false,
                            )
                            .map_err(|_| error_libro())?,
                            fecha: fecha_registro,
                            categoria: d.categoria,
                            categoria_id: None,
                            nota: d.nota,
                        }
                    }
                };

                if let Some(id) = &d.categoria_id {
                    let categoria = categorias_por_id.get(id.as_str()).ok_or_else(error_libro)?;
                    if categoria.tipo != d.tipo {
                        return Err(error_libro());
                    }
                }
                let categoria_id = d.categoria_id.clone().unwrap_or_else(|| {
                    crate::categorias::id_categoria_historica(&d.categoria, &d.tipo)
                });
                categorias_movimiento.insert(d.movimiento_id.clone(), categoria_id);
                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                // Valida el monto y formatea con los decimales propios de la moneda
                let moneda = buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                if d.movimiento_id.is_empty()
                    || !ids_movimientos.insert(d.movimiento_id.clone())
                    || d.monto.moneda() != cta.moneda
                    || d.categoria.trim().is_empty()
                    || NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").is_err()
                {
                    return Err(error_libro());
                }
                let cant = Monto::desde_str_con_moneda(
                    &d.monto.cantidad().to_string(),
                    &moneda,
                    "monto",
                    false,
                )
                .map_err(|_| error_libro())?
                .cantidad();
                let (tipo, firmado) = match d.tipo {
                    TipoMovimiento::Ingreso => {
                        cta.ingresos = sumar_exacto(cta.ingresos, cant)?;
                        ("ingreso", cant)
                    }
                    TipoMovimiento::Gasto => {
                        cta.gastos = sumar_exacto(cta.gastos, cant)?;
                        ("gasto", -cant)
                    }
                };
                cta.originales.insert(
                    d.movimiento_id.clone(),
                    (d.tipo, cant, d.categoria.clone(), d.fecha.clone()),
                );
                let dec = moneda.decimales as usize;
                cta.movimientos.push(MovimientoVista {
                    id: d.movimiento_id,
                    fecha: d.fecha,
                    tipo: tipo.into(),
                    categoria: d.categoria,
                    categoria_id: None,
                    nota: d.nota,
                    monto: format!("{:.*}", dec, firmado),
                    monto_vigente: format!("{:.*}", dec, cant),
                    corregido: false,
                    es_ajuste: false,
                    referencia_id: None,
                    es_gasto_de_grupo: false,
                });
                cta.saldo_actual()?;
            }
            "MovimientoCorregido" => {
                let almacenada: CorreccionAlmacenada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let d = match almacenada {
                    CorreccionAlmacenada::Actual(d) => d,
                    CorreccionAlmacenada::Historica(d) => {
                        let cta = cuentas.get(&d.cuenta_id).ok_or_else(error_libro)?;
                        // Busca la moneda en el catálogo dinámico para reconstruir el ajuste
                        let moneda =
                            buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                        let (tipo, vigente, _, _) = cta
                            .originales
                            .get(&d.movimiento_original_id)
                            .ok_or_else(error_libro)?;
                        let nuevo = sumar_exacto(
                            *vigente,
                            match tipo {
                                TipoMovimiento::Ingreso => d.monto_ajuste,
                                TipoMovimiento::Gasto => -d.monto_ajuste,
                            },
                        )?;
                        DatosMovimientoCorregido {
                            ajuste_id: d.ajuste_id,
                            movimiento_original_id: d.movimiento_original_id,
                            cuenta_id: d.cuenta_id,
                            monto_correcto: Monto::desde_str_con_moneda(
                                &nuevo.to_string(),
                                &moneda,
                                "monto",
                                true,
                            )
                            .map_err(|_| error_libro())?,
                            diferencia: d.monto_ajuste,
                            fecha: fecha_registro,
                            nota: "Ajuste histórico".into(),
                        }
                    }
                };

                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                // Revalida el monto corregido y formatea el ajuste según sus decimales
                let moneda = buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                let (tipo, vigente, categoria, _) = cta
                    .originales
                    .get_mut(&d.movimiento_original_id)
                    .ok_or_else(error_libro)?;
                let nuevo = Monto::desde_str_con_moneda(
                    &d.monto_correcto.cantidad().to_string(),
                    &moneda,
                    "monto",
                    true,
                )
                .map_err(|_| error_libro())?
                .cantidad();
                let esperado = match tipo {
                    TipoMovimiento::Ingreso => sumar_exacto(nuevo, -*vigente)?,
                    TipoMovimiento::Gasto => sumar_exacto(*vigente, -nuevo)?,
                };
                if d.monto_correcto.moneda() != cta.moneda
                    || d.diferencia != esperado
                    || d.ajuste_id.is_empty()
                    || !ids_movimientos.insert(d.ajuste_id.clone())
                    || NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").is_err()
                {
                    return Err(error_libro());
                }
                let dec = moneda.decimales as usize;
                *vigente = nuevo;
                let categoria = categoria.clone();
                cta.ajustes = sumar_exacto(cta.ajustes, d.diferencia)?;
                for mov in &mut cta.movimientos {
                    if mov.id == d.movimiento_original_id {
                        mov.corregido = true;
                        mov.monto_vigente = format!("{:.*}", dec, nuevo);
                    }
                }
                cta.movimientos.push(MovimientoVista {
                    id: d.ajuste_id,
                    fecha: d.fecha,
                    tipo: "ajuste".into(),
                    categoria,
                    categoria_id: None,
                    nota: Some(d.nota),
                    monto: format!("{:.*}", dec, d.diferencia),
                    monto_vigente: format!("{:.*}", dec, nuevo),
                    corregido: false,
                    es_ajuste: true,
                    referencia_id: Some(d.movimiento_original_id),
                    es_gasto_de_grupo: false,
                });
                cta.saldo_actual()?;
            }
            "GastoDeGrupoAplicado" => {
                let d: DatosGastoDeGrupoAplicado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                let moneda = buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                // Un mismo gasto del servidor se aplica una sola vez. Si otro dispositivo lo
                // registró con otra cuenta, esa variante no suma: gana la primera en el orden
                // determinista. Si difiere en algo más que la cuenta, el libro es inconsistente.
                if let Some(aplicado) = gastos_por_servidor.get(&d.evento_servidor_id) {
                    let mut esperado = aplicado.clone();
                    esperado.cuenta_id = d.cuenta_id.clone();
                    if esperado != d {
                        return Err(error_libro());
                    }
                    continue;
                }
                if d.movimiento_id.is_empty()
                    || !ids_movimientos.insert(d.movimiento_id.clone())
                    || d.monto.moneda() != cta.moneda
                    || d.concepto.trim().is_empty()
                    || NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").is_err()
                {
                    return Err(error_libro());
                }
                let cant = Monto::desde_str_con_moneda(
                    &d.monto.cantidad().to_string(),
                    &moneda,
                    "monto",
                    true,
                )
                .map_err(|_| error_libro())?
                .cantidad();

                cta.gastos = sumar_exacto(cta.gastos, cant)?;
                cta.originales.insert(
                    d.movimiento_id.clone(),
                    (
                        TipoMovimiento::Gasto,
                        cant,
                        d.concepto.clone(),
                        d.fecha.clone(),
                    ),
                );
                cta.gastos_de_grupo.insert(d.movimiento_id.clone());
                eventos_servidor_aplicados.insert(d.evento_servidor_id.clone());
                gastos_por_servidor.insert(d.evento_servidor_id.clone(), d.clone());

                let dec = moneda.decimales as usize;
                cta.movimientos.push(MovimientoVista {
                    id: d.movimiento_id,
                    fecha: d.fecha,
                    tipo: "gasto".into(),
                    categoria: d.concepto.clone(),
                    categoria_id: None,
                    nota: Some(d.concepto),
                    monto: format!("{:.*}", dec, -cant),
                    monto_vigente: format!("{:.*}", dec, cant),
                    corregido: false,
                    es_ajuste: false,
                    referencia_id: None,
                    es_gasto_de_grupo: true,
                });
                cta.saldo_actual()?;
            }
            "GastoDeGrupoCuentaResuelta" => {
                let r: DatosGastoDeGrupoCuentaResuelta =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Los eventos llegan en orden determinista: la última resolución gana.
                resoluciones.insert(r.evento_servidor_id, r.cuenta_id);
            }
            "PresupuestoDefinido" => {
                let d: DatosPresupuestoDefinido =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                validar_evento_presupuesto_activo(
                    &d.categoria_id,
                    &d.mes_vigencia,
                    d.umbral_aviso,
                    &d.monto,
                    &arbol_categorias,
                    &moneda_base,
                    &monedas,
                )?;
            }
            "PresupuestoCambiado" => {
                let d: DatosPresupuestoCambiado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                validar_evento_presupuesto_activo(
                    &d.categoria_id,
                    &d.mes_vigencia,
                    d.umbral_aviso,
                    &d.monto,
                    &arbol_categorias,
                    &moneda_base,
                    &monedas,
                )?;
            }
            "PresupuestoQuitado" => {
                let d: DatosPresupuestoQuitado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                validar_categoria_gasto_historica(&d.categoria_id, &arbol_categorias)
                    .map_err(|_| error_libro())?;
                MesPresupuesto::desde_str(&d.mes_vigencia).map_err(|_| error_libro())?;
            }
            _ => return Err(error_libro()),
        }
    }
    // Las resoluciones mueven un gasto ya aplicado a la cuenta elegida. Se ignoran, sin
    // romper el libro, si el gasto no existe, si la cuenta destino no existe o si su
    // moneda no coincide. El gasto original no se borra: solo cambia dónde se proyecta.
    for (servidor_id, destino_id) in &resoluciones {
        let Some(d) = gastos_por_servidor.get(servidor_id) else {
            continue;
        };
        if d.cuenta_id == *destino_id {
            continue;
        }
        let destino_valido = match cuentas.get(destino_id) {
            Some(c) => d.monto.moneda() == c.moneda,
            None => false,
        };
        if !destino_valido {
            continue;
        }
        let origen = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
        let Some(pos) = origen
            .movimientos
            .iter()
            .position(|m| m.id == d.movimiento_id)
        else {
            return Err(error_libro());
        };
        let Some((tipo, cant, concepto, fecha)) = origen.originales.remove(&d.movimiento_id) else {
            return Err(error_libro());
        };
        let vista = origen.movimientos.remove(pos);
        origen.gastos = sumar_exacto(origen.gastos, -cant)?;
        origen.gastos_de_grupo.remove(&d.movimiento_id);
        origen.saldo_actual()?;

        let destino = cuentas.get_mut(destino_id).ok_or_else(error_libro)?;
        destino.gastos = sumar_exacto(destino.gastos, cant)?;
        destino
            .originales
            .insert(d.movimiento_id.clone(), (tipo, cant, concepto, fecha));
        destino.gastos_de_grupo.insert(d.movimiento_id.clone());
        destino.movimientos.push(vista);
        destino.saldo_actual()?;
    }
    for cuenta in cuentas.values_mut() {
        for movimiento in &mut cuenta.movimientos {
            let origen = movimiento
                .referencia_id
                .as_deref()
                .unwrap_or(&movimiento.id);
            if let Some(id) = categorias_movimiento.get(origen)
                && let Some(categoria) = categorias_por_id.get(id.as_str())
            {
                movimiento.categoria = categoria.nombre.clone();
                movimiento.categoria_id = Some(categoria.id.clone());
            }
        }
    }
    categorias = arbol_categorias
        .iter()
        .filter(|c| !c.archivada && !c.eliminada && c.padre_id.is_none())
        .map(categoria_plana)
        .collect();
    Ok(ProyeccionLibro {
        cuentas_orden,
        cuentas,
        categorias,
        monedas,
        tasas,
        moneda_base,
        eventos_servidor_aplicados,
    })
}

pub(crate) fn validar_efecto_subtotal(
    libro: &ProyeccionLibro,
    moneda: &str,
    efecto: Decimal,
) -> Result<(), ErrorDominio> {
    let subtotal = libro
        .cuentas_orden
        .iter()
        .try_fold(Decimal::ZERO, |total, id| {
            let cuenta = &libro.cuentas[id];
            if cuenta.moneda == moneda {
                sumar_exacto(total, cuenta.saldo_actual()?)
            } else {
                Ok(total)
            }
        })?;
    sumar_exacto(subtotal, efecto)?;
    Ok(())
}

/// Valida categoría, mes, umbral y moneda base activa de un evento de presupuesto.
fn validar_evento_presupuesto_activo(
    categoria_id: &str,
    mes_vigencia: &str,
    umbral_aviso: u8,
    monto: &Monto,
    categorias: &[CategoriaJerarquica],
    moneda_base: &str,
    monedas: &[Moneda],
) -> Result<(), ErrorDominio> {
    validar_categoria_gasto_historica(categoria_id, categorias).map_err(|_| error_libro())?;
    MesPresupuesto::desde_str(mes_vigencia).map_err(|_| error_libro())?;
    validar_umbral_aviso(Some(umbral_aviso)).map_err(|_| error_libro())?;
    validar_monto_presupuesto(
        &monto.cantidad().to_string(),
        monto.moneda(),
        moneda_base,
        monedas,
    )
    .map_err(|_| error_libro())?;
    Ok(())
}
