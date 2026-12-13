use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

mod valores;
pub use valores::*;

mod categorias;
pub use categorias::*;

mod categorias_historicas;
pub use categorias_historicas::{id_categoria_gasto_grupo, id_categoria_historica};
mod presupuestos;
pub use presupuestos::*;

mod eventos;
pub use eventos::*;
mod transferencias;
pub use transferencias::{DatosTransferenciaRegistrada, TasaTransferencia};
mod eventos_e9;
pub use eventos_e9::{TIPOS_EVENTOS_E9, validar_datos_evento_e9};

mod sugerencias;
pub use sugerencias::*;

mod gasto_mensual;
pub use gasto_mensual::*;

mod avisos_presupuesto;
pub use avisos_presupuesto::*;

mod informe_gastos;
pub use informe_gastos::*;

mod proyeccion;
pub use proyeccion::*;
pub(crate) use proyeccion::{
    ProyeccionLibro, error_libro, proyectar_libro, sumar_exacto, validar_efecto_subtotal,
};
mod consultas_movimientos;
pub use consultas_movimientos::*;
mod consultas_presupuestos;
pub use consultas_presupuestos::*;
mod consultas_gastos;
pub use consultas_gastos::*;
mod consultas_informes;
pub use consultas_informes::*;
mod saldos_mensuales;
pub use saldos_mensuales::*;
mod valoracion_patrimonio;
pub use valoracion_patrimonio::{SubtotalCierre, TasaFaltanteCierre, ValoracionCierre};
mod evolucion_mensual;
pub use evolucion_mensual::*;
mod comparacion_periodos;
pub use comparacion_periodos::*;
mod gastos_por_categoria;
pub use gastos_por_categoria::*;
mod filtros_informes;
pub use filtros_informes::*;
mod tasas_informes;
pub use tasas_informes::*;
mod valoraciones_gastos;
pub(crate) use valoraciones_gastos::HistorialValoraciones;
pub use valoraciones_gastos::{TasaAplicadaGasto, fijaciones_faltantes};
mod simplificar_deudas;
pub use simplificar_deudas::*;
pub trait Reloj {
    fn ahora(&self) -> DateTime<Utc>;
}

pub trait GeneradorId {
    fn nuevo_id(&self) -> String;
}

pub use GeneradorId as GeneradorIdDominio;
pub use Reloj as RelojDominio;

pub const TIPOS_EVENTOS_CATEGORIAS: [&str; 7] = [
    "CategoriaCreada",
    "MovimientoRegistrado",
    "CategoriaJerarquicaCreada",
    "CategoriaRenombrada",
    "CategoriaArchivada",
    "CategoriaDesarchivada",
    "CategoriaEliminada",
];

pub trait RepositorioEventos {
    fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String>;
    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String>;
    fn obtener_eventos_e9(&self) -> Result<Vec<EventoLibro>, String> {
        let mut nuevos = Vec::new();

        for ev in self.obtener_eventos()? {
            if TIPOS_EVENTOS_E9.contains(&ev.tipo.as_str()) {
                nuevos.push(ev);
            }
        }

        let ordenados = ordenar_eventos_determinista(&nuevos);
        Ok(ordenados.into_iter().cloned().collect())
    }

    fn obtener_eventos_categorias(&self) -> Result<Vec<EventoLibro>, String> {
        let mut eventos = self.obtener_eventos()?;

        eventos.retain(|ev| TIPOS_EVENTOS_CATEGORIAS.contains(&ev.tipo.as_str()));

        Ok(eventos)
    }
    fn obtener_eventos_historial_presupuestos(&self) -> Result<Vec<EventoLibro>, String> {
        let mut eventos = self.obtener_eventos()?;

        eventos.retain(|ev| {
            let tipo = ev.tipo.as_str();
            TIPOS_EVENTOS_CATEGORIAS.contains(&tipo) || TIPOS_EVENTOS_PRESUPUESTOS.contains(&tipo)
        });

        Ok(eventos)
    }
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
    // Guardamos el instante y el dia en el que se creo la cuenta
    let ahora = reloj.ahora();
    let datos = DatosCuentaCreada {
        cuenta_id: cuenta_id.clone(),
        nombre: nombre_limpio.to_string(),
        tipo: tipo.clone(),
        saldo_inicial: monto_inicial.clone(),
        fecha_creacion: Some(ahora.with_timezone(&Local).date_naive()),
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "CuentaCreada".to_string(),
        momento_registro: ahora,
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento).map_err(|_| {
        ErrorDominio::nuevo("general", "No se pudo guardar la cuenta en el dispositivo.")
    })?;

    Ok(Cuenta::nueva(
        cuenta_id,
        nombre_limpio.to_string(),
        tipo,
        monto_inicial.moneda().to_string(),
        monto_inicial,
    ))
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
    proyectar_libro(&eventos)?;

    if proyectar_categorias(&eventos)?.iter().any(|c| {
        !c.eliminada
            && c.padre_id.is_none()
            && c.tipo == tipo
            && normalizar_nombre_categoria(&c.nombre) == normalizar_nombre_categoria(nombre_limpio)
    }) {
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
    // Ya tenemos las categorias del libro
    let arbol = &proyeccion.arbol_categorias;
    let seleccion = arbol
        .iter()
        .find(|c| !c.archivada && !c.eliminada && c.tipo == tipo && c.id == cat_limpia)
        .or_else(|| {
            arbol.iter().find(|c| {
                !c.archivada
                    && !c.eliminada
                    && c.tipo == tipo
                    && c.padre_id.is_none()
                    && c.nombre.to_lowercase() == cat_limpia.to_lowercase()
            })
        });

    let cat_nombre_oficial = match seleccion {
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
        categoria_id: seleccion.map(|c| c.id.clone()),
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
            transferencias: format!("{:.*}", dec, cta.transferencias),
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
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo("general", "No se pudieron cargar las cuentas locales."));
        }
    };

    let libro = proyectar_libro(&eventos)?;

    resumen_cuentas_de_proyeccion(&libro)
}

pub fn datos_para_gastos_grupo(
    eventos: &[EventoLibro],
) -> Result<(ResumenCuentas, Vec<Moneda>, Vec<CategoriaJerarquica>), ErrorDominio> {
    // Asi no tenemos que proyectar el libro para cada cosa
    let libro = proyectar_libro(eventos)?;
    let cuentas = resumen_cuentas_de_proyeccion(&libro)?;
    let monedas = libro.monedas;
    let categorias = libro.arbol_categorias;

    Ok((cuentas, monedas, categorias))
}

fn resumen_cuentas_de_proyeccion(
    proyeccion: &ProyeccionLibro,
) -> Result<ResumenCuentas, ErrorDominio> {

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

            cuentas.push(Cuenta::nueva(
                c.id.clone(),
                c.nombre.clone(),
                c.tipo.clone(),
                c.moneda.clone(),
                Monto {
                    cantidad: saldo_actual.round_dp(moneda.decimales),
                    moneda: c.moneda.clone(),
                },
            ));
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

mod patrimonio;
use patrimonio::calcular_saldos_en_fecha;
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
