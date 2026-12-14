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
mod operaciones_cuentas;
pub use operaciones_cuentas::*;
mod operaciones_movimientos;
pub use operaciones_movimientos::*;
mod catalogo_libro;
pub use catalogo_libro::*;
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
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las cuentas locales.",
            ));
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
