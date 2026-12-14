//! Proyección inmutable del libro local y vistas derivadas (INV-04, INV-05, INV-13).
use super::*;
use crate::categorias_historicas::{clave_categoria, resolver_categoria};
use std::collections::HashMap;
use std::str::FromStr;

/// Valida que un conjunto completo de eventos proyecta un libro coherente y sin errores.
pub fn validar_proyeccion_eventos(eventos: &[EventoLibro]) -> Result<(), ErrorDominio> {
    proyectar_libro(eventos).map(|_| ())
}

// Revisamos si la ultima decision se pudo aplicar
pub fn estado_resoluciones_gastos(
    eventos: &[EventoLibro],
) -> Result<HashMap<String, Result<(), String>>, ErrorDominio> {
    let mut gastos = HashMap::new();
    let mut decisiones = HashMap::new();
    let mut estados = HashMap::new();

    // Buscamos los gastos y sus resoluciones
    for ev in ordenar_eventos_determinista(eventos) {
        if ev.tipo == "GastoDeGrupoAplicado" {
            let d: DatosGastoDeGrupoAplicado =
                serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;

            let id = d.evento_servidor_id.clone();

            gastos.entry(id).or_insert(d);
        } else if ev.tipo == "GastoDeGrupoCuentaResuelta" {
            let d: DatosGastoDeGrupoCuentaResuelta =
                serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;

            decisiones.insert(d.evento_servidor_id, d.cuenta_id);
        }
    }

    if decisiones.is_empty() {
        return Ok(estados);
    }

    let libro = proyectar_libro(eventos)?;

    for (id, cuenta) in decisiones {
        let gasto = match gastos.get(&id) {
            Some(g) => g,
            None => {
                estados.insert(
                    id,
                    Err("El gasto de grupo no existe en el libro.".to_string()),
                );
                continue;
            }
        };

        let cta = match libro.cuentas.get(&cuenta) {
            Some(c) => c,
            None => {
                estados.insert(id, Err("La cuenta destino no existe.".to_string()));
                continue;
            }
        };

        // Revisamos la moneda y donde quedo el gasto
        if gasto.monto.moneda() != cta.moneda {
            estados.insert(
                id,
                Err("La moneda de la cuenta no coincide con la del gasto.".to_string()),
            );
        } else if !cta.gastos_de_grupo.contains(&gasto.movimiento_id) {
            estados.insert(
                id,
                Err("El gasto no quedo aplicado en la cuenta elegida.".to_string()),
            );
        } else {
            estados.insert(id, Ok(()));
        }
    }

    Ok(estados)
}

// ==========================================
// PROYECCIÓN DEL LIBRO (INV-04, INV-05, INV-13)
// ==========================================
/// Parsea rápidamente fechas ISO exactas `YYYY-MM-DD` sin sobrecarga de formato.
pub(crate) fn parse_fecha_iso(s: &str) -> Option<NaiveDate> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let d = |i: usize| -> Option<u32> {
        let c = b[i];
        if c.is_ascii_digit() {
            Some((c - b'0') as u32)
        } else {
            None
        }
    };
    let year = (d(0)? * 1000 + d(1)? * 100 + d(2)? * 10 + d(3)?) as i32;
    let month = d(5)? * 10 + d(6)?;
    let day = d(8)? * 10 + d(9)?;
    NaiveDate::from_ymd_opt(year, month, day)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovimientoVista {
    pub id: String,
    pub fecha: String,
    pub tipo: String, // "ingreso" | "gasto" | "ajuste" | "transferencia"
    pub categoria: String,
    pub categoria_id: Option<String>,
    pub nota: Option<String>,
    pub monto: String, // Con signo de efecto en cuenta, ej: "800.00", "-500.00", "450.00"
    pub monto_vigente: String, // Para mostrar al corregir
    pub corregido: bool,
    pub es_ajuste: bool,
    pub referencia_id: Option<String>,
    pub es_gasto_de_grupo: bool,
    #[serde(skip)]
    pub(crate) fecha_naive: Option<NaiveDate>,
    #[serde(skip)]
    pub(crate) monto_num: Decimal,
    #[serde(skip)]
    pub(crate) monto_vigente_num: Decimal,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposicionSaldo {
    pub inicial: String,
    pub ingresos: String,
    pub gastos: String,
    pub ajustes: String,
    pub transferencias: String,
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
    pub(crate) fecha_minima_transferencia: String,
    pub(crate) ingresos: Decimal,
    pub(crate) gastos: Decimal,
    pub(crate) ajustes: Decimal,
    pub(crate) transferencias: Decimal,
    pub(crate) movimientos: Vec<MovimientoVista>,
    // Mapa movimiento_original_id -> (TipoMovimiento, monto_vigente_positivo, fecha)
    pub(crate) originales: HashMap<String, (TipoMovimiento, Decimal, NaiveDate)>,
    pub(crate) gastos_de_grupo: HashSet<String>,
}

impl EstadoCuentaInterno {
    // Al saldo tambien se le suma lo que entra o sale por transferencias
    pub(crate) fn saldo_actual(&self) -> Result<Decimal, ErrorDominio> {
        let saldo = sumar_exacto(
            sumar_exacto(sumar_exacto(self.inicial, self.ingresos)?, -self.gastos)?,
            self.ajustes,
        )?;

        sumar_exacto(saldo, self.transferencias)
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
    pub(crate) arbol_categorias: Vec<CategoriaJerarquica>,
    // Almacena el catálogo dinámico de monedas y la moneda base activa
    pub(crate) monedas: Vec<Moneda>,
    pub(crate) tasas: Vec<TasaCambio>,
    pub(crate) moneda_base: String,
    pub(crate) historial_valoraciones: HistorialValoraciones,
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

enum MovimientoAlmacenado {
    Actual(DatosMovimientoRegistrado),
    Historico(MovimientoHistorico),
}

impl MovimientoAlmacenado {
    fn leer(datos: &str) -> serde_json::Result<Self> {
        // El formato actual es el habitual. Deserialízalo directamente para evitar
        // el búfer intermedio que necesita un enum sin etiqueta.
        serde_json::from_str(datos)
            .map(Self::Actual)
            .or_else(|_| serde_json::from_str(datos).map(Self::Historico))
    }
}

#[derive(Deserialize)]
struct CategoriaMovRapida<'a> {
    #[serde(default)]
    categoria_id: Option<std::borrow::Cow<'a, str>>,
    #[serde(default)]
    categoria: Option<std::borrow::Cow<'a, str>>,
    #[serde(default)]
    tipo: Option<TipoMovimiento>,
    #[serde(default)]
    tipo_movimiento: Option<std::borrow::Cow<'a, str>>,
}

pub(crate) fn categoria_movimiento_historico(
    datos: &str,
) -> Result<Option<Categoria>, ErrorDominio> {
    if let Ok(rapida) = serde_json::from_str::<CategoriaMovRapida<'_>>(datos) {
        if rapida.categoria_id.is_some() {
            return Ok(None);
        }
        if let Some(nombre) = rapida.categoria {
            if let Some(tipo) = rapida.tipo {
                return Ok(Some(Categoria {
                    nombre: nombre.into_owned(),
                    tipo,
                }));
            }
            if let Some(tipo_mov) = rapida.tipo_movimiento {
                return Ok(Some(Categoria {
                    nombre: nombre.into_owned(),
                    tipo: TipoMovimiento::desde_str(&tipo_mov)?,
                }));
            }
        }
    }

    if let Ok(d) = serde_json::from_str::<DatosMovimientoRegistrado>(datos) {
        return Ok(d.categoria_id.is_none().then_some(Categoria {
            nombre: d.categoria,
            tipo: d.tipo,
        }));
    }

    let d = serde_json::from_str::<MovimientoHistorico>(datos).map_err(|_| error_libro())?;
    Ok(Some(Categoria {
        nombre: d.categoria,
        tipo: TipoMovimiento::desde_str(&d.tipo_movimiento)?,
    }))
}
pub fn id_categoria_movimiento(datos: &str) -> Result<String, ErrorDominio> {
    let mov = MovimientoAlmacenado::leer(datos).map_err(|_| error_libro())?;

    match mov {
        MovimientoAlmacenado::Actual(d) => Ok(clave_categoria(
            d.categoria_id.as_deref(),
            &d.categoria,
            &d.tipo,
        )),

        MovimientoAlmacenado::Historico(d) => {
            let tipo = TipoMovimiento::desde_str(&d.tipo_movimiento)?;

            Ok(clave_categoria(None, &d.categoria, &tipo))
        }
    }
}

#[derive(Deserialize)]
struct CorreccionHistorica {
    ajuste_id: String,
    movimiento_original_id: String,
    cuenta_id: String,
    monto_ajuste: Decimal,
}

enum CorreccionAlmacenada {
    Actual(DatosMovimientoCorregido),
    Historica(CorreccionHistorica),
}

impl CorreccionAlmacenada {
    fn leer(datos: &str) -> serde_json::Result<Self> {
        serde_json::from_str(datos)
            .map(Self::Actual)
            .or_else(|_| serde_json::from_str(datos).map(Self::Historica))
    }
}

pub fn datos_evento_validos(tipo: &str, datos: &str) -> bool {
    // Vemos si los datos corresponden al evento
    match tipo {
        "CuentaCreada" => serde_json::from_str::<DatosCuentaCreada>(datos).is_ok(),
        "CategoriaCreada" => serde_json::from_str::<DatosCategoriaCreada>(datos).is_ok(),
        "MovimientoRegistrado" => MovimientoAlmacenado::leer(datos).is_ok(),
        "MovimientoCorregido" => CorreccionAlmacenada::leer(datos).is_ok(),
        "TransferenciaRegistrada" => {
            serde_json::from_str::<DatosTransferenciaRegistrada>(datos).is_ok()
        }
        "GastoDeGrupoAplicado" => serde_json::from_str::<DatosGastoDeGrupoAplicado>(datos).is_ok(),
        "GastoDeGrupoCuentaResuelta" => {
            serde_json::from_str::<DatosGastoDeGrupoCuentaResuelta>(datos)
                .map(|d| !d.evento_servidor_id.is_empty() && !d.cuenta_id.is_empty())
                .unwrap_or(false)
        }
        "MonedaCreada" => serde_json::from_str::<Moneda>(datos).is_ok(),
        "TasaRegistrada" => {
            serde_json::from_str::<TasaCambio>(datos).is_ok_and(|t| t.periodo().is_ok())
        }
        "TasaEliminada" => serde_json::from_str::<DatosTasaEliminada>(datos).is_ok(),
        "MonedaBaseCambiada" => serde_json::from_str::<DatosMonedaBaseCambiada>(datos).is_ok(),
        _ => crate::eventos_e9::leer_cambio(tipo, datos).is_ok_and(|c| c.is_some()),
    }
}

pub(crate) fn proyectar_libro(eventos: &[EventoLibro]) -> Result<ProyeccionLibro, ErrorDominio> {
    proyectar_libro_interno(eventos, true)
}

pub(crate) fn proyectar_libro_para_informes(
    eventos: &[EventoLibro],
) -> Result<ProyeccionLibro, ErrorDominio> {
    proyectar_libro_interno(eventos, false)
}

fn proyectar_libro_interno(
    eventos: &[EventoLibro],
    formatear_vista: bool,
) -> Result<ProyeccionLibro, ErrorDominio> {
    // Ordenamos y deduplicamos el libro una sola vez para categorías y proyección
    let ordenados = ordenar_eventos_determinista(eventos);
    let mut eventos_aplicados = HashMap::with_capacity(ordenados.len());
    let mut unicos: Vec<&EventoLibro> = Vec::with_capacity(ordenados.len());
    let mut movimientos_leidos: Vec<MovimientoAlmacenado> = Vec::new();
    let mut categorias_historicas: Vec<Categoria> = Vec::new();
    let mut conteo_por_cuenta: HashMap<String, usize> = HashMap::new();
    let mut hay_ajustes = false;

    for ev in ordenados {
        if let Some(anterior) = eventos_aplicados.insert(ev.id.as_str(), ev) {
            if !eventos_equivalentes(anterior, ev) {
                return Err(error_libro());
            }
            continue;
        }
        match ev.tipo.as_str() {
            "MovimientoRegistrado" => {
                let mov = MovimientoAlmacenado::leer(&ev.datos_json).map_err(|_| error_libro())?;
                match &mov {
                    MovimientoAlmacenado::Actual(d) => {
                        if let Some(c) = conteo_por_cuenta.get_mut(&d.cuenta_id) {
                            *c += 1;
                        } else {
                            conteo_por_cuenta.insert(d.cuenta_id.clone(), 1);
                        }
                        if d.categoria_id.is_none() {
                            categorias_historicas.push(Categoria {
                                nombre: d.categoria.clone(),
                                tipo: d.tipo.clone(),
                            });
                        }
                    }
                    MovimientoAlmacenado::Historico(d) => {
                        if let Some(c) = conteo_por_cuenta.get_mut(&d.cuenta_id) {
                            *c += 1;
                        } else {
                            conteo_por_cuenta.insert(d.cuenta_id.clone(), 1);
                        }
                        categorias_historicas.push(Categoria {
                            nombre: d.categoria.clone(),
                            tipo: TipoMovimiento::desde_str(&d.tipo_movimiento)?,
                        });
                    }
                }
                movimientos_leidos.push(mov);
            }
            "CategoriaCreada" => {
                let d: DatosCategoriaCreada =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                categorias_historicas.push(Categoria {
                    nombre: d.nombre,
                    tipo: d.tipo,
                });
            }
            "MovimientoCorregido" => {
                hay_ajustes = true;
            }
            _ => {}
        }
        unicos.push(ev);
    }

    let base_categorias =
        crate::categorias_historicas::catalogo_historico_desde_categorias(categorias_historicas)?;
    let arbol_categorias =
        crate::categorias::proyectar_categorias_con_base(&unicos, base_categorias)?;
    let mut catalogo = HashMap::with_capacity(arbol_categorias.len());

    for cat in &arbol_categorias {
        catalogo.insert(cat.id.as_str(), cat);
    }
    let mut cuentas_orden = Vec::new();
    let mut cuentas: HashMap<String, EstadoCuentaInterno> = HashMap::new();
    // Inicializa el catálogo con las monedas de fábrica y USD como base
    let mut monedas = catalogo_monedas();
    let mut tasas = Vec::new();
    let mut moneda_base = "USD".to_string();
    let mut historial_valoraciones = HistorialValoraciones::default();
    historial_valoraciones.reservar_movimientos(movimientos_leidos.len());
    let mut ids_movimientos = HashSet::with_capacity(unicos.len());
    let mut eventos_servidor_aplicados = HashSet::new();
    let mut gastos_por_servidor: HashMap<String, DatosGastoDeGrupoAplicado> = HashMap::new();
    // Resoluciones del usuario por gasto del servidor; se aplican al final. BTreeMap para
    // que el orden de aplicación sea siempre el mismo en todos los dispositivos.
    let mut resoluciones: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();

    // Solo hay que buscar por posicion si hay correcciones
    let mut posiciones = if hay_ajustes {
        HashMap::with_capacity(movimientos_leidos.len())
    } else {
        HashMap::new()
    };
    let mut movimientos_iter = movimientos_leidos.into_iter();

    for (orden, ev) in unicos.into_iter().enumerate() {
        // Si el evento viejo no tiene fecha usamos el dia UTC
        let fecha_registro = || ev.momento_registro.date_naive().to_string();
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
                    ev.momento_registro
                        .checked_add_signed(chrono::Duration::hours(14))
                        .unwrap_or(ev.momento_registro)
                        .date_naive(),
                )
                .and_then(|nueva| nueva.con_fin_vigencia(t.vigente_hasta.as_deref()))
                {
                    Ok(nueva) => {
                        if nueva == t {
                            historial_valoraciones.registrar_tasa(&nueva, orden)?;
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
                        historial_valoraciones.retirar_tasa(&dato.tasa_id, orden)?;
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
                let cap_movs = conteo_por_cuenta.get(&d.cuenta_id).copied().unwrap_or(0);
                cuentas_orden.push(d.cuenta_id.clone());
                cuentas.insert(
                    d.cuenta_id.clone(),
                    EstadoCuentaInterno {
                        id: d.cuenta_id,
                        nombre: d.nombre,
                        tipo: d.tipo,
                        moneda: inicial.moneda().to_string(),
                        inicial: inicial.cantidad(),
                        fecha_creacion: d
                            .fecha_creacion
                            .unwrap_or_else(|| ev.momento_registro.date_naive())
                            .to_string(),
                        fecha_minima_transferencia: d
                            .fecha_creacion
                            .unwrap_or_else(|| {
                                let fecha = ev.momento_registro.date_naive();
                                fecha.pred_opt().unwrap_or(fecha)
                            })
                            .to_string(),
                        ingresos: Decimal::ZERO,
                        gastos: Decimal::ZERO,
                        ajustes: Decimal::ZERO,
                        transferencias: Decimal::ZERO,
                        movimientos: Vec::with_capacity(cap_movs),
                        originales: HashMap::with_capacity(cap_movs),
                        gastos_de_grupo: HashSet::new(),
                    },
                );
            }
            "CategoriaCreada" => {}
            "MovimientoRegistrado" => {
                let almacenado = movimientos_iter.next().ok_or_else(error_libro)?;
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
                            fecha: fecha_registro(),
                            categoria: d.categoria,
                            categoria_id: None,
                            nota: d.nota,
                        }
                    }
                };

                let id = clave_categoria(d.categoria_id.as_deref(), &d.categoria, &d.tipo);

                let cat = resolver_categoria(&catalogo, &id, &d.tipo)?;
                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                // Valida el monto y formatea con los decimales propios de la moneda
                let moneda = monedas
                    .iter()
                    .find(|m| m.codigo == cta.moneda)
                    .ok_or_else(error_libro)?;
                let fecha_mov = parse_fecha_iso(&d.fecha).ok_or_else(error_libro)?;
                if d.movimiento_id.is_empty()
                    || !ids_movimientos.insert(d.movimiento_id.clone())
                    || d.monto.moneda() != cta.moneda
                    || d.categoria.trim().is_empty()
                {
                    return Err(error_libro());
                }
                let cant = d.monto.cantidad();

                if cant <= Decimal::ZERO || cant.scale() > moneda.decimales {
                    return Err(error_libro());
                }

                let cant = cant.round_dp(moneda.decimales);
                historial_valoraciones.registrar_movimiento(&d.movimiento_id, orden);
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
                cta.originales
                    .insert(d.movimiento_id.clone(), (d.tipo, cant, fecha_mov));
                let dec = moneda.decimales as usize;
                if hay_ajustes {
                    posiciones.insert(d.movimiento_id.clone(), cta.movimientos.len());
                }
                let (fecha_str, categoria_str, nota_opt, monto_str, monto_vigente_str) =
                    if formatear_vista {
                        (
                            d.fecha,
                            cat.nombre.clone(),
                            d.nota,
                            format!("{:.*}", dec, firmado),
                            format!("{:.*}", dec, cant),
                        )
                    } else {
                        (
                            String::new(),
                            String::new(),
                            None,
                            String::new(),
                            String::new(),
                        )
                    };
                cta.movimientos.push(MovimientoVista {
                    id: d.movimiento_id,
                    fecha: fecha_str,
                    tipo: tipo.into(),
                    categoria: categoria_str,
                    categoria_id: Some(id),
                    nota: nota_opt,
                    monto: monto_str,
                    monto_vigente: monto_vigente_str,
                    corregido: false,
                    es_ajuste: false,
                    referencia_id: None,
                    es_gasto_de_grupo: false,
                    fecha_naive: Some(fecha_mov),
                    monto_num: firmado,
                    monto_vigente_num: cant,
                });
                cta.saldo_actual()?;
            }
            "TransferenciaRegistrada" => {
                crate::transferencias::aplicar_transferencia(
                    ev,
                    &mut cuentas,
                    &monedas,
                    &mut ids_movimientos,
                )?;
            }
            "MovimientoCorregido" => {
                let almacenada =
                    CorreccionAlmacenada::leer(&ev.datos_json).map_err(|_| error_libro())?;
                let d = match almacenada {
                    CorreccionAlmacenada::Actual(d) => d,
                    CorreccionAlmacenada::Historica(d) => {
                        let cta = cuentas.get(&d.cuenta_id).ok_or_else(error_libro)?;
                        // Busca la moneda en el catálogo dinámico para reconstruir el ajuste
                        let moneda =
                            buscar_moneda_en(&cta.moneda, &monedas).map_err(|_| error_libro())?;
                        let (tipo, vigente, _) = cta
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
                            fecha: fecha_registro(),
                            nota: "Ajuste histórico".into(),
                        }
                    }
                };

                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                // Revalida el monto corregido y formatea el ajuste según sus decimales
                let moneda = monedas
                    .iter()
                    .find(|m| m.codigo == cta.moneda)
                    .ok_or_else(error_libro)?;
                let (tipo, vigente, _) = cta
                    .originales
                    .get_mut(&d.movimiento_original_id)
                    .ok_or_else(error_libro)?;
                let nuevo = Monto::desde_str_con_moneda(
                    &d.monto_correcto.cantidad().to_string(),
                    moneda,
                    "monto",
                    true,
                )
                .map_err(|_| error_libro())?
                .cantidad();
                let esperado = match tipo {
                    TipoMovimiento::Ingreso => sumar_exacto(nuevo, -*vigente)?,
                    TipoMovimiento::Gasto => sumar_exacto(*vigente, -nuevo)?,
                };
                let fecha_ajuste = parse_fecha_iso(&d.fecha).ok_or_else(error_libro)?;
                if d.monto_correcto.moneda() != cta.moneda
                    || d.diferencia != esperado
                    || d.ajuste_id.is_empty()
                    || !ids_movimientos.insert(d.ajuste_id.clone())
                {
                    return Err(error_libro());
                }
                let dec = moneda.decimales as usize;
                *vigente = nuevo;
                cta.ajustes = sumar_exacto(cta.ajustes, d.diferencia)?;

                // Buscamos el original sin recorrer todos los movimientos
                let pos = posiciones
                    .get(&d.movimiento_original_id)
                    .ok_or_else(error_libro)?;
                let mov = cta.movimientos.get_mut(*pos).ok_or_else(error_libro)?;

                if mov.id != d.movimiento_original_id {
                    return Err(error_libro());
                }

                mov.corregido = true;
                mov.monto_vigente = format!("{:.*}", dec, nuevo);
                mov.monto_vigente_num = nuevo;

                // Tomamos la categoria del movimiento
                let categoria = mov.categoria.clone();
                let cat_id = mov.categoria_id.clone();
                cta.movimientos.push(MovimientoVista {
                    id: d.ajuste_id,
                    fecha: d.fecha,
                    tipo: "ajuste".into(),
                    categoria,
                    categoria_id: cat_id,
                    nota: Some(d.nota),
                    monto: format!("{:.*}", dec, d.diferencia),
                    monto_vigente: format!("{:.*}", dec, nuevo),
                    corregido: false,
                    es_ajuste: true,
                    referencia_id: Some(d.movimiento_original_id),
                    es_gasto_de_grupo: false,
                    fecha_naive: Some(fecha_ajuste),
                    monto_num: d.diferencia,
                    monto_vigente_num: nuevo,
                });
                cta.saldo_actual()?;
            }
            "GastoDeGrupoAplicado" => {
                let d: DatosGastoDeGrupoAplicado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let cta = cuentas.get_mut(&d.cuenta_id).ok_or_else(error_libro)?;
                let moneda = monedas
                    .iter()
                    .find(|m| m.codigo == cta.moneda)
                    .ok_or_else(error_libro)?;
                // Un mismo gasto del servidor se aplica una sola vez. Si otro dispositivo lo
                // registró con otra cuenta, esa variante no suma: gana la primera en el orden
                // determinista. Si difiere en algo más que la cuenta, el libro es inconsistente.
                if let Some(aplicado) = gastos_por_servidor.get(&d.evento_servidor_id) {
                    let mut esperado = aplicado.clone();
                    esperado.cuenta_id = d.cuenta_id.clone();
                    esperado.categoria = d.categoria.clone();
                    esperado.categoria_id = d.categoria_id.clone();
                    if esperado != d {
                        return Err(error_libro());
                    }
                    continue;
                }
                let fecha_grupo = parse_fecha_iso(&d.fecha).ok_or_else(error_libro)?;
                if d.movimiento_id.is_empty()
                    || !ids_movimientos.insert(d.movimiento_id.clone())
                    || d.monto.moneda() != cta.moneda
                    || d.concepto.trim().is_empty()
                {
                    return Err(error_libro());
                }
                let cant = Monto::desde_str_con_moneda(
                    &d.monto.cantidad().to_string(),
                    moneda,
                    "monto",
                    true,
                )
                .map_err(|_| error_libro())?
                .cantidad();

                cta.gastos = sumar_exacto(cta.gastos, cant)?;
                historial_valoraciones.registrar_movimiento(&d.movimiento_id, orden);
                cta.originales.insert(
                    d.movimiento_id.clone(),
                    (TipoMovimiento::Gasto, cant, fecha_grupo),
                );
                cta.gastos_de_grupo.insert(d.movimiento_id.clone());
                eventos_servidor_aplicados.insert(d.evento_servidor_id.clone());
                gastos_por_servidor.insert(d.evento_servidor_id.clone(), d.clone());

                let dec = moneda.decimales as usize;
                let (id, asignada) =
                    crate::categorias_historicas::referencia_gasto_grupo(&ev.datos_json)?;

                let cat = resolver_categoria(&catalogo, &id, &TipoMovimiento::Gasto)?;

                let nombre = if asignada {
                    cat.nombre.clone()
                } else {
                    d.concepto.clone()
                };
                // Las partes de grupo tambien pueden estar entre los originales
                if hay_ajustes {
                    posiciones.insert(d.movimiento_id.clone(), cta.movimientos.len());
                }
                cta.movimientos.push(MovimientoVista {
                    id: d.movimiento_id,
                    fecha: d.fecha,
                    tipo: "gasto".into(),
                    categoria: nombre,
                    categoria_id: Some(id),
                    nota: Some(d.concepto),
                    monto: format!("{:.*}", dec, -cant),
                    monto_vigente: format!("{:.*}", dec, cant),
                    corregido: false,
                    es_ajuste: false,
                    referencia_id: None,
                    es_gasto_de_grupo: true,
                    fecha_naive: Some(fecha_grupo),
                    monto_num: -cant,
                    monto_vigente_num: cant,
                });
                cta.saldo_actual()?;
            }
            "GastoDeGrupoCuentaResuelta" => {
                let r: DatosGastoDeGrupoCuentaResuelta =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Los eventos llegan en orden determinista: la última resolución gana.
                resoluciones.insert(r.evento_servidor_id, r.cuenta_id);
            }
            _ => crate::eventos_e9::validar_cambio_en_libro(
                ev,
                &arbol_categorias,
                &moneda_base,
                &monedas,
            )?,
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
        let Some((tipo, cant, fecha)) = origen.originales.remove(&d.movimiento_id) else {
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
            .insert(d.movimiento_id.clone(), (tipo, cant, fecha));
        destino.gastos_de_grupo.insert(d.movimiento_id.clone());
        destino.movimientos.push(vista);
        destino.saldo_actual()?;
    }
    historial_valoraciones.cargar_fijaciones(eventos, &cuentas)?;
    let categorias = crate::categorias_historicas::categorias_planas(&arbol_categorias);
    Ok(ProyeccionLibro {
        cuentas_orden,
        cuentas,
        categorias,
        arbol_categorias,
        monedas,
        tasas,
        moneda_base,
        historial_valoraciones,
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
