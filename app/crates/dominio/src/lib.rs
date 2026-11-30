use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;

mod valores;
pub use valores::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoCuenta {
    #[serde(rename = "efectivo")]
    Efectivo,
    #[serde(rename = "banco")]
    Banco,
    #[serde(rename = "billetera digital")]
    BilleteraDigital,
}

impl TipoCuenta {
    pub fn desde_str(s: &str) -> Result<Self, ErrorDominio> {
        match s.trim().to_lowercase().as_str() {
            "efectivo" => Ok(TipoCuenta::Efectivo),
            "banco" => Ok(TipoCuenta::Banco),
            "billetera digital" | "billetera" => Ok(TipoCuenta::BilleteraDigital),
            _ => Err(ErrorDominio::nuevo(
                "tipo",
                "El tipo de cuenta debe ser efectivo, banco o billetera digital.",
            )),
        }
    }
}

/// La moneda es privada y no hay una operación para cambiarla (INV-18).
/// ```compile_fail
/// use cuentas_claras_dominio::Cuenta;
/// fn cambiar_moneda(cuenta: &mut Cuenta) {
///     cuenta.moneda = "EUR".to_string();
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cuenta {
    id: String,
    nombre: String,
    tipo: TipoCuenta,
    moneda: String,
    saldo: Monto,
}

impl Cuenta {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn nombre(&self) -> &str {
        &self.nombre
    }
    pub fn tipo(&self) -> &TipoCuenta {
        &self.tipo
    }
    pub fn moneda(&self) -> &str {
        &self.moneda
    }
    pub fn saldo(&self) -> &Monto {
        &self.saldo
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoMovimiento {
    #[serde(rename = "ingreso")]
    Ingreso,
    #[serde(rename = "gasto")]
    Gasto,
}

impl TipoMovimiento {
    pub fn desde_str(s: &str) -> Result<Self, ErrorDominio> {
        match s.trim().to_lowercase().as_str() {
            "ingreso" => Ok(TipoMovimiento::Ingreso),
            "gasto" => Ok(TipoMovimiento::Gasto),
            _ => Err(ErrorDominio::nuevo(
                "tipo",
                "El tipo de movimiento debe ser ingreso o gasto.",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Categoria {
    pub nombre: String,
    pub tipo: TipoMovimiento,
}

pub fn categorias_de_fabrica() -> Vec<Categoria> {
    let gastos = [
        "Alimentación",
        "Transporte",
        "Servicios",
        "Salud",
        "Educación",
        "Entretenimiento",
        "Otros gastos",
    ];
    let ingresos = ["Salario", "Ventas", "Regalos", "Otros ingresos"];

    let mut lista = Vec::new();
    for g in gastos {
        lista.push(Categoria {
            nombre: g.to_string(),
            tipo: TipoMovimiento::Gasto,
        });
    }
    for i in ingresos {
        lista.push(Categoria {
            nombre: i.to_string(),
            tipo: TipoMovimiento::Ingreso,
        });
    }
    lista
}

// ==========================================
// EVENTOS INMUTABLES DEL LIBRO (Sección 2.4, INV-04, INV-13)
// ==========================================
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosCuentaCreada {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub saldo_inicial: Monto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosCategoriaCreada {
    pub nombre: String,
    pub tipo: TipoMovimiento,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosMovimientoRegistrado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub tipo: TipoMovimiento,
    pub monto: Monto,
    pub fecha: String, // YYYY-MM-DD
    pub categoria: String,
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosMovimientoCorregido {
    pub ajuste_id: String,
    pub movimiento_original_id: String,
    pub cuenta_id: String,
    pub monto_correcto: Monto,
    pub diferencia: Decimal, // Con signo sobre el saldo (+ sube el saldo, - baja el saldo)
    pub fecha: String,
    pub nota: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosGastoDeGrupoAplicado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub evento_servidor_id: String,
    pub grupo_id: String,
    pub gasto_id: String,
    pub concepto: String,
    pub fecha: String,
    pub monto: Monto,
    pub incluye_centimos_redondeo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoLibro {
    pub id: String,
    pub tipo: String,
    pub momento_registro: DateTime<Utc>,
    pub dispositivo_origen: String,
    pub datos_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventoRechazado {
    pub evento_id: String,
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoFusion {
    pub nuevos: usize,
    pub ya_existian: usize,
    pub rechazados: Vec<EventoRechazado>,
}

/// Ordena los eventos de forma determinista según la Sección 2.1:
/// momento de registro, luego dispositivo de origen, luego identificador.
pub fn ordenar_eventos_determinista(eventos: &[EventoLibro]) -> Vec<&EventoLibro> {
    let mut ordenados: Vec<&EventoLibro> = eventos.iter().collect();
    ordenados.sort_by(|a, b| {
        a.momento_registro
            .cmp(&b.momento_registro)
            .then_with(|| a.dispositivo_origen.cmp(&b.dispositivo_origen))
            .then_with(|| a.id.cmp(&b.id))
    });
    ordenados
}

/// Compara si dos eventos con el mismo identificador tienen el mismo contenido lógico.
pub fn eventos_equivalentes(a: &EventoLibro, b: &EventoLibro) -> bool {
    if a.id != b.id
        || a.tipo != b.tipo
        || a.momento_registro != b.momento_registro
        || a.dispositivo_origen != b.dispositivo_origen
    {
        return false;
    }
    if a.datos_json == b.datos_json {
        return true;
    }
    match (
        serde_json::from_str::<serde_json::Value>(&a.datos_json),
        serde_json::from_str::<serde_json::Value>(&b.datos_json),
    ) {
        (Ok(va), Ok(vb)) => va == vb,
        _ => false,
    }
}

/// Deriva un UUID determinista a partir del identificador de un evento del servidor (Sección 2.1),
/// de modo que dos dispositivos que descargan la misma parte generen el mismo evento.
pub fn id_derivado_evento_servidor(prefijo: &str, evento_servidor_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(prefijo.as_bytes());
    hasher.update(b":");
    hasher.update(evento_servidor_id.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    // Versión 5 (determinista) y variante RFC 4122
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(bytes).to_string()
}

/// Valida que un conjunto completo de eventos proyecta un libro coherente y sin errores.
pub fn validar_proyeccion_eventos(eventos: &[EventoLibro]) -> Result<(), ErrorDominio> {
    proyectar_libro(eventos).map(|_| ())
}

pub trait Reloj {
    fn ahora(&self) -> DateTime<Utc>;
}

pub trait GeneradorId {
    fn nuevo_id(&self) -> String;
}

pub use GeneradorId as GeneradorIdDominio;
pub use Reloj as RelojDominio;

pub trait RepositorioEventos {
    fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String>;
    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String>;

    /// Solo para eventos recién creados: conserva el orden causal si el reloj retrocede.
    fn guardar_evento_local(&mut self, evento: &EventoLibro) -> Result<(), String> {
        let mut nuevo = evento.clone();
        nuevo.momento_registro = momento_causal(evento.momento_registro, &self.obtener_eventos()?)?;
        self.guardar_evento(&nuevo)
    }
}

struct RelojFijo(DateTime<Utc>);
impl Reloj for RelojFijo {
    fn ahora(&self) -> DateTime<Utc> {
        self.0
    }
}

struct IdsFijos(std::cell::RefCell<std::collections::VecDeque<String>>);
impl IdsFijos {
    fn desde_iter(ids: impl IntoIterator<Item = String>) -> Self {
        Self(std::cell::RefCell::new(ids.into_iter().collect()))
    }
}
impl GeneradorId for IdsFijos {
    fn nuevo_id(&self) -> String {
        self.0
            .borrow_mut()
            .pop_front()
            .expect("generador de compatibilidad sin ids suficientes")
    }
}

pub fn momento_causal(
    ahora: DateTime<Utc>,
    eventos: &[EventoLibro],
) -> Result<DateTime<Utc>, String> {
    match eventos.iter().map(|e| e.momento_registro).max() {
        Some(ultimo) if ahora <= ultimo => ultimo
            .checked_add_signed(chrono::Duration::nanoseconds(1))
            .ok_or_else(|| {
                "No se puede asignar un momento posterior al último evento.".to_string()
            }),
        _ => Ok(ahora),
    }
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

struct EstadoCuentaInterno {
    id: String,
    nombre: String,
    tipo: TipoCuenta,
    moneda: String,
    inicial: Decimal,
    fecha_creacion: String,
    ingresos: Decimal,
    gastos: Decimal,
    ajustes: Decimal,
    movimientos: Vec<MovimientoVista>,
    // Mapa movimiento_original_id -> (TipoMovimiento, monto_vigente_positivo, categoria, fecha)
    originales: HashMap<String, (TipoMovimiento, Decimal, String, String)>,
    gastos_de_grupo: HashSet<String>,
}

impl EstadoCuentaInterno {
    // INV-05: Saldo actual = saldo inicial + ingresos - gastos ± ajustes
    fn saldo_actual(&self) -> Result<Decimal, ErrorDominio> {
        sumar_exacto(
            sumar_exacto(sumar_exacto(self.inicial, self.ingresos)?, -self.gastos)?,
            self.ajustes,
        )
    }

    // Calcula el saldo sumando movimientos y ajustes hasta la fecha indicada
    fn saldo_en_fecha(&self, fecha_consulta: NaiveDate) -> Result<Decimal, ErrorDominio> {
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

struct ProyeccionLibro {
    cuentas_orden: Vec<String>,
    cuentas: HashMap<String, EstadoCuentaInterno>,
    categorias: Vec<Categoria>,
    // Almacena el catálogo dinámico de monedas y la moneda base activa
    monedas: Vec<Moneda>,
    tasas: Vec<TasaCambio>,
    moneda_base: String,
    eventos_servidor_aplicados: HashSet<String>,
}

fn error_libro() -> ErrorDominio {
    ErrorDominio::nuevo(
        "almacenamiento",
        "El libro contiene un evento incompatible o inconsistente. Conserva el archivo SQLite para revisar sus datos; no se ha modificado.",
    )
}

fn sumar_exacto(a: Decimal, b: Decimal) -> Result<Decimal, ErrorDominio> {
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
        "MovimientoRegistrado" => serde_json::from_str::<MovimientoAlmacenado>(datos).is_ok(),
        "MovimientoCorregido" => serde_json::from_str::<CorreccionAlmacenada>(datos).is_ok(),
        "GastoDeGrupoAplicado" => serde_json::from_str::<DatosGastoDeGrupoAplicado>(datos).is_ok(),
        "MonedaCreada" => serde_json::from_str::<Moneda>(datos).is_ok(),
        "TasaRegistrada" => serde_json::from_str::<TasaCambio>(datos).is_ok(),
        "TasaEliminada" => serde_json::from_str::<DatosTasaEliminada>(datos).is_ok(),
        "MonedaBaseCambiada" => serde_json::from_str::<DatosMonedaBaseCambiada>(datos).is_ok(),
        _ => false,
    }
}

fn proyectar_libro(eventos: &[EventoLibro]) -> Result<ProyeccionLibro, ErrorDominio> {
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
                            nota: d.nota,
                        }
                    }
                };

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

                let dec = moneda.decimales as usize;
                cta.movimientos.push(MovimientoVista {
                    id: d.movimiento_id,
                    fecha: d.fecha,
                    tipo: "gasto".into(),
                    categoria: d.concepto.clone(),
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
            _ => return Err(error_libro()),
        }
    }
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

fn validar_efecto_subtotal(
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

// ==========================================
// CASOS DE USO
// ==========================================
#[allow(clippy::too_many_arguments)]
pub fn ejecutar_crear_cuenta_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    moneda_str: &str,
    saldo_inicial_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<Cuenta, ErrorDominio> {
    let nombre_limpio = nombre.trim();
    if nombre_limpio.is_empty() {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "El nombre de la cuenta no puede estar vacío.",
        ));
    }

    let tipo = TipoCuenta::desde_str(tipo_str)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el almacenamiento local."))?;

    let proyeccion = proyectar_libro(&eventos)?;

    // Busca en el catálogo proyectado para permitir cuentas con monedas propias
    let moneda = buscar_moneda_en(moneda_str, &proyeccion.monedas)?;

    let monto_inicial =
        Monto::desde_str_con_moneda(saldo_inicial_str, &moneda, "saldo_inicial", true)?;

    if proyeccion
        .cuentas
        .values()
        .any(|c| c.nombre.to_lowercase() == nombre_limpio.to_lowercase())
    {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "Ya existe una cuenta con ese nombre.",
        ));
    }

    validar_efecto_subtotal(
        &proyeccion,
        monto_inicial.moneda(),
        monto_inicial.cantidad(),
    )?;
    let cuenta_id = ids.nuevo_id();
    let datos = DatosCuentaCreada {
        cuenta_id: cuenta_id.clone(),
        nombre: nombre_limpio.to_string(),
        tipo: tipo.clone(),
        saldo_inicial: monto_inicial.clone(),
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "CuentaCreada".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento).map_err(|_| {
        ErrorDominio::nuevo("general", "No se pudo guardar la cuenta en el dispositivo.")
    })?;

    Ok(Cuenta {
        id: cuenta_id,
        nombre: nombre_limpio.to_string(),
        tipo,
        moneda: monto_inicial.moneda().to_string(),
        saldo: monto_inicial,
    })
}

pub fn ejecutar_crear_cuenta<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    moneda_str: &str,
    saldo_inicial_str: &str,
    dispositivo_id: &str,
) -> Result<Cuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_crear_cuenta_con_puertos(
        repo,
        nombre,
        tipo_str,
        moneda_str,
        saldo_inicial_str,
        dispositivo_id,
        &reloj,
        &ids,
    )
}
// Devuelve el catálogo completo de monedas de fábrica y propias
pub fn ejecutar_listar_monedas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<Moneda>, ErrorDominio> {
    // Convierte fallos de lectura del repositorio en un error de dominio
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las monedas.",
            ));
        }
    };

    // Reconstruye el estado del libro aplicando la secuencia histórica de eventos
    let libro = proyectar_libro(&eventos)?;

    Ok(libro.monedas)
}

// Devuelve el código de la moneda base activa del libro
pub fn ejecutar_obtener_moneda_base<R: RepositorioEventos>(
    repo: &R,
) -> Result<String, ErrorDominio> {
    let lista = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    // Obtiene la moneda base tras aplicar los eventos registrados
    let resp = proyectar_libro(&lista)?;

    Ok(resp.moneda_base)
}

pub fn ejecutar_listar_tasas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las tasas.",
            ));
        }
    };

    let libro = proyectar_libro(&eventos)?;

    let mut tasas = libro.tasas;
    tasas.reverse();
    tasas.sort_by(|a, b| b.fecha.cmp(&a.fecha));
    Ok(tasas)
}

pub fn ejecutar_listar_categorias<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<Categoria>, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar las categorías."))?;
    Ok(proyectar_libro(&eventos)?.categorias)
}

pub fn ejecutar_crear_categoria_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<Categoria, ErrorDominio> {
    let nombre_limpio = nombre.trim();
    if nombre_limpio.is_empty() {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "El nombre de la categoría no puede estar vacío.",
        ));
    }
    let tipo = TipoMovimiento::desde_str(tipo_str)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el almacenamiento local."))?;
    let proyeccion = proyectar_libro(&eventos)?;

    if proyeccion
        .categorias
        .iter()
        .any(|c| c.tipo == tipo && c.nombre.to_lowercase() == nombre_limpio.to_lowercase())
    {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "Ya existe una categoría con ese nombre para este tipo de movimiento.",
        ));
    }

    let datos = DatosCategoriaCreada {
        nombre: nombre_limpio.to_string(),
        tipo: tipo.clone(),
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "CategoriaCreada".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo guardar la categoría."))?;

    Ok(Categoria {
        nombre: nombre_limpio.to_string(),
        tipo,
    })
}

pub fn ejecutar_crear_categoria<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    dispositivo_id: &str,
) -> Result<Categoria, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id()]);
    ejecutar_crear_categoria_con_puertos(repo, nombre, tipo_str, dispositivo_id, &reloj, &ids)
}

pub struct RegistrarMovimiento<'a> {
    pub cuenta_id: &'a str,
    pub tipo_str: &'a str,
    pub monto_str: &'a str,
    pub fecha_str: &'a str,
    pub categoria_str: &'a str,
    pub nota_opt: Option<String>,
    pub dispositivo_id: &'a str,
}

pub fn ejecutar_registrar_movimiento_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    entrada: RegistrarMovimiento<'_>,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<DetalleCuenta, ErrorDominio> {
    let RegistrarMovimiento {
        cuenta_id,
        tipo_str,
        monto_str,
        fecha_str,
        categoria_str,
        nota_opt,
        dispositivo_id,
    } = entrada;
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let proyeccion = proyectar_libro(&eventos)?;

    let cta = proyeccion
        .cuentas
        .get(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta seleccionada no existe."))?;

    // Valida el tipo
    let tipo = TipoMovimiento::desde_str(tipo_str)?;

    // Valida los decimales de la moneda de la cuenta
    let moneda = buscar_moneda_en(&cta.moneda, &proyeccion.monedas)?;
    let monto = Monto::desde_str_con_moneda(monto_str, &moneda, "monto", false)?;

    // Valida la fecha (formato YYYY-MM-DD y no futura)
    let fecha_limpia =
        validar_fecha_movimiento(fecha_str, reloj.ahora().with_timezone(&Local).date_naive())?
            .to_string();

    // Valida la categoría (no vacía, existente y del mismo tipo)
    let cat_limpia = categoria_str.trim();
    if cat_limpia.is_empty() {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "La categoría es obligatoria.",
        ));
    }
    // Buscamos la categoria que tenga el mismo nombre y tipo.
    let cat_encontrada = proyeccion
        .categorias
        .iter()
        .find(|c| c.nombre.to_lowercase() == cat_limpia.to_lowercase() && c.tipo == tipo);

    let cat_nombre_oficial = match cat_encontrada {
        Some(c) => c.nombre.clone(),
        None => {
            if proyeccion
                .categorias
                .iter()
                .any(|c| c.nombre.to_lowercase() == cat_limpia.to_lowercase())
            {
                return Err(ErrorDominio::nuevo(
                    "categoria",
                    "La categoría seleccionada no es valida para este tipo de movimiento.",
                ));
            }

            return Err(ErrorDominio::nuevo(
                "categoria",
                "La categoría seleccionada no existe.",
            ));
        }
    };
    let efecto = match tipo {
        TipoMovimiento::Ingreso => monto.cantidad(),
        TipoMovimiento::Gasto => -monto.cantidad(),
    };
    sumar_exacto(cta.saldo_actual()?, efecto)?;
    validar_efecto_subtotal(&proyeccion, &cta.moneda, efecto)?;
    match tipo {
        TipoMovimiento::Ingreso => sumar_exacto(cta.ingresos, monto.cantidad())?,
        TipoMovimiento::Gasto => sumar_exacto(cta.gastos, monto.cantidad())?,
    };
    let nota_limpia = nota_opt
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let datos = DatosMovimientoRegistrado {
        movimiento_id: ids.nuevo_id(),
        cuenta_id: cuenta_id.to_string(),
        tipo,
        monto,
        fecha: fecha_limpia,
        categoria: cat_nombre_oficial,
        nota: nota_limpia,
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "MovimientoRegistrado".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo guardar el movimiento."))?;

    ejecutar_obtener_detalle_cuenta(repo, cuenta_id)
}

pub fn ejecutar_registrar_movimiento<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    entrada: RegistrarMovimiento<'_>,
) -> Result<DetalleCuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_registrar_movimiento_con_puertos(repo, entrada, &reloj, &ids)
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar_corregir_movimiento_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    cuenta_id: &str,
    movimiento_id: &str,
    monto_correcto_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<DetalleCuenta, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let proyeccion = proyectar_libro(&eventos)?;

    let cta = proyeccion
        .cuentas
        .get(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta indicada no existe."))?;

    // Verificar que sea un movimiento original y no un ajuste
    let (tipo_orig, monto_vigente, _cat_orig, _fecha_orig) =
        cta.originales.get(movimiento_id).ok_or_else(|| {
            ErrorDominio::nuevo(
                "movimiento",
                "Solo se pueden corregir movimientos originales, no ajustes.",
            )
        })?;

    let es_gasto_grupo = cta.gastos_de_grupo.contains(movimiento_id)
        || cta
            .movimientos
            .iter()
            .find(|m| m.id == movimiento_id)
            .and_then(|m| m.nota.as_deref())
            .unwrap_or("")
            .starts_with("[gasto-grupo]");

    if es_gasto_grupo {
        return Err(ErrorDominio::nuevo(
            "movimiento",
            "Los gastos de grupo no se pueden editar ni corregir desde el libro.",
        ));
    }

    // El monto correcto puede ser 0 (para anular un movimiento que no debió existir) o positivo
    let moneda = buscar_moneda_en(&cta.moneda, &proyeccion.monedas)?;
    let monto_correcto = Monto::desde_str_con_moneda(monto_correcto_str, &moneda, "monto", true)?;

    let nuevo_valor = monto_correcto.cantidad();

    if nuevo_valor == *monto_vigente {
        return Err(ErrorDominio::nuevo(
            "monto",
            "El monto correcto indicado es igual al monto vigente actual.",
        ));
    }

    // Calcular efecto sobre el saldo según el tipo original:
    // - Si era Ingreso: efecto anterior = +monto_vigente, nuevo = +nuevo_valor => diferencia = nuevo_valor - monto_vigente
    // - Si era Gasto:   efecto anterior = -monto_vigente, nuevo = -nuevo_valor => diferencia = monto_vigente - nuevo_valor
    let diferencia = match tipo_orig {
        TipoMovimiento::Ingreso => sumar_exacto(nuevo_valor, -*monto_vigente)?,
        TipoMovimiento::Gasto => sumar_exacto(*monto_vigente, -nuevo_valor)?,
    };

    sumar_exacto(cta.ajustes, diferencia)?;
    sumar_exacto(cta.saldo_actual()?, diferencia)?;
    validar_efecto_subtotal(&proyeccion, &cta.moneda, diferencia)?;
    let hoy_str = reloj
        .ahora()
        .with_timezone(&Local)
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();

    let dec = moneda.decimales as usize;

    let nota = format!(
        "Ajuste de corrección (monto anterior: {:.*}, monto correcto: {:.*})",
        dec, monto_vigente, dec, nuevo_valor
    );

    let datos = DatosMovimientoCorregido {
        ajuste_id: ids.nuevo_id(),
        movimiento_original_id: movimiento_id.to_string(),
        cuenta_id: cuenta_id.to_string(),
        monto_correcto,
        diferencia,
        fecha: hoy_str,
        nota,
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "MovimientoCorregido".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo registrar la corrección."))?;

    ejecutar_obtener_detalle_cuenta(repo, cuenta_id)
}

pub fn ejecutar_corregir_movimiento<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    cuenta_id: &str,
    movimiento_id: &str,
    monto_correcto_str: &str,
    dispositivo_id: &str,
) -> Result<DetalleCuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_corregir_movimiento_con_puertos(
        repo,
        cuenta_id,
        movimiento_id,
        monto_correcto_str,
        dispositivo_id,
        &reloj,
        &ids,
    )
}

pub fn consultar_eventos_servidor_aplicados<R: RepositorioEventos>(
    repo: &R,
) -> Result<HashSet<String>, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let proyeccion = proyectar_libro(&eventos)?;
    Ok(proyeccion.eventos_servidor_aplicados)
}

pub fn ejecutar_obtener_detalle_cuenta<R: RepositorioEventos>(
    repo: &R,
    cuenta_id: &str,
) -> Result<DetalleCuenta, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let mut proyeccion = proyectar_libro(&eventos)?;

    let cta = proyeccion
        .cuentas
        .remove(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta no existe."))?;

    let saldo_actual = cta.saldo_actual()?;

    //Formatea el detalle de la cuenta según los decimales de su moneda
    let moneda = buscar_moneda_en(&cta.moneda, &proyeccion.monedas)?;
    let dec = moneda.decimales as usize;
    let mut movimientos = cta.movimientos;
    // Del más reciente al más antiguo
    movimientos.reverse();
    movimientos.sort_by(|a, b| b.fecha.cmp(&a.fecha));

    Ok(DetalleCuenta {
        saldo_actual: format!("{:.*}", dec, saldo_actual),
        composicion: ComposicionSaldo {
            inicial: format!("{:.*}", dec, cta.inicial),
            ingresos: format!("{:.*}", dec, cta.ingresos),
            gastos: format!("{:.*}", dec, cta.gastos),
            ajustes: format!("{:.*}", dec, cta.ajustes),
        },
        movimientos,
    })
}

// Representa el subtotal acumulado en una moneda específica
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtotalMoneda {
    pub codigo: String,
    pub simbolo: String,
    pub subtotal: String,
}

#[derive(Debug, Serialize)]
pub struct ResumenCuentas {
    pub cuentas: Vec<Cuenta>,
    pub subtotales: Vec<SubtotalMoneda>,
}

pub fn ejecutar_listar_cuentas<R: RepositorioEventos>(
    repo: &R,
) -> Result<ResumenCuentas, ErrorDominio> {
    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("general", "No se pudieron cargar las cuentas locales.")
    })?;
    let proyeccion = proyectar_libro(&eventos)?;

    let mut cuentas = Vec::new();
    let mut mapa_subtotales: BTreeMap<String, Decimal> = BTreeMap::new();

    for id in &proyeccion.cuentas_orden {
        if let Some(c) = proyeccion.cuentas.get(id) {
            let saldo_actual = c.saldo_actual()?;
            // Redondea y formatea saldos y subtotales según los decimales de cada moneda
            let moneda = buscar_moneda_en(&c.moneda, &proyeccion.monedas)?;
            let subtotal = mapa_subtotales
                .entry(c.moneda.clone())
                .or_insert(Decimal::ZERO);
            *subtotal = sumar_exacto(*subtotal, saldo_actual)?;

            cuentas.push(Cuenta {
                id: c.id.clone(),
                nombre: c.nombre.clone(),
                tipo: c.tipo.clone(),
                moneda: c.moneda.clone(),
                saldo: Monto {
                    cantidad: saldo_actual.round_dp(moneda.decimales),
                    moneda: c.moneda.clone(),
                },
            });
        }
    }

    let mut subtotales = Vec::new();
    for (codigo, total_dec) in mapa_subtotales {
        let info_moneda = buscar_moneda_en(&codigo, &proyeccion.monedas)?;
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

// Calcula saldos por cuenta y subtotales por moneda hasta una fecha dada
fn calcular_saldos_en_fecha(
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

            cuentas.push(Cuenta {
                id: c.id.clone(),
                nombre: c.nombre.clone(),
                tipo: c.tipo.clone(),
                moneda: c.moneda.clone(),
                saldo: Monto {
                    cantidad: saldo_fecha.round_dp(moneda.decimales),
                    moneda: c.moneda.clone(),
                },
            });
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

// Obtiene las cuentas y subtotales proyectados hasta una fecha de consulta
// Obtiene las cuentas y subtotales proyectados hasta una fecha de consulta
pub fn ejecutar_listar_cuentas_en_fecha_con_puertos<R: RepositorioEventos>(
    repo: &R,
    fecha_consulta: NaiveDate,
    reloj: &impl Reloj,
) -> Result<ResumenCuentas, ErrorDominio> {
    let fecha_consulta = validar_fecha_movimiento(
        &fecha_consulta.to_string(),
        reloj.ahora().with_timezone(&Local).date_naive(),
    )?;
    // Lee los eventos del repositorio local para reconstruir el libro
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las cuentas locales.",
            ));
        }
    };

    let libro = proyectar_libro(&eventos)?;
    calcular_saldos_en_fecha(&libro, fecha_consulta)
}

pub fn ejecutar_listar_cuentas_en_fecha<R: RepositorioEventos + Reloj>(
    repo: &R,
    fecha_consulta: NaiveDate,
) -> Result<ResumenCuentas, ErrorDominio> {
    ejecutar_listar_cuentas_en_fecha_con_puertos(repo, fecha_consulta, repo)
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
            let dia =
                NaiveDate::parse_from_str(&tasa.fecha, "%Y-%m-%d").map_err(|_| error_libro())?;
            if tasa.valor <= Decimal::ZERO || tasa.valor.scale() > 8 {
                return Err(error_libro());
            }
            if dia <= fecha && mejor.as_ref().is_none_or(|(anterior, _)| dia >= *anterior) {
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
    let convertido = match &aplicable.tasa {
        None => Some(cantidad),
        Some(t) if aplicable.inversa => cantidad.checked_div(t.valor),
        Some(t) => cantidad.checked_mul(t.valor),
    }
    .ok_or_else(|| {
        ErrorDominio::nuevo("valor", "La conversión excede el rango decimal permitido.")
    })?;
    Ok((convertido, aplicable.tasa, aplicable.inversa))
}

mod patrimonio;
pub use patrimonio::*;

#[cfg(test)]
mod pruebas_puertos {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct Fake {
        eventos: Vec<EventoLibro>,
        secuencia: Cell<usize>,
    }
    impl RelojDominio for Fake {
        fn ahora(&self) -> DateTime<Utc> {
            DateTime::parse_from_rfc3339("2026-01-01T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
        }
    }
    impl GeneradorIdDominio for Fake {
        fn nuevo_id(&self) -> String {
            let n = self.secuencia.get();
            self.secuencia.set(n + 1);
            format!("id-{n}")
        }
    }
    impl RepositorioEventos for Fake {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }
        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.eventos.clone())
        }
    }
    #[test]
    fn crear_cuenta_usa_reloj_y_identificadores_inyectados() {
        let mut repo = Fake::default();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Prueba", "efectivo", "USD", "10", "equipo").unwrap();
        assert_eq!(cuenta.id(), "id-0");
        assert_eq!(repo.eventos[0].id, "id-1");
        assert_eq!(repo.eventos[0].momento_registro, repo.ahora());
    }

    #[derive(Default)]
    struct RepoSoloEventos(Vec<EventoLibro>);
    impl RepositorioEventos for RepoSoloEventos {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.0.push(evento.clone());
            Ok(())
        }
        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn crear_cuenta_acepta_repositorio_sin_reloj_ni_generador() {
        let mut repo = RepoSoloEventos::default();
        let reloj = RelojFijo(
            DateTime::parse_from_rfc3339("2026-02-01T08:30:00Z")
                .unwrap()
                .with_timezone(&Utc),
        );
        let ids = IdsFijos::desde_iter(["cta-1".to_string(), "ev-1".to_string()]);
        let cuenta = ejecutar_crear_cuenta_con_puertos(
            &mut repo, "Efectivo", "efectivo", "USD", "25", "pc", &reloj, &ids,
        )
        .unwrap();
        assert_eq!(cuenta.id(), "cta-1");
        assert_eq!(repo.0[0].id, "ev-1");
        assert_eq!(repo.0[0].momento_registro, reloj.ahora());
    }
}
