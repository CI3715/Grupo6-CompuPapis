//! Casos de uso de gasto mensual por categoría y avance de presupuestos.

use chrono::Local;
use cuentas_claras_dominio::{
    CategoriaJerarquica, ErrorDominio, ErrorGastoMensual, EventoLibro, GastoVigenteLibro,
    MesPresupuesto, Moneda, PresupuestoMensual, Reloj, RepositorioEventos, ResumenGastoMensual,
    TasaAplicadaGasto, TasaCambio, buscar_moneda_en, calcular_porcentaje_consumido,
    calcular_resumen_gasto_mensual, ejecutar_listar_monedas, ejecutar_listar_tasas,
    ejecutar_obtener_moneda_base, extraer_gastos_vigentes_del_libro,
    filtrar_gastos_de_categoria_en_mes, ids_categoria_con_subcategorias, proyectar_categorias,
    proyectar_presupuestos_en_mes, supera_umbral,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Puerto de persistencia para conservar la tasa aplicada a cada gasto.
pub trait RepositorioValoracionesGasto {
    /// Obtiene la tasa conservada para un movimiento y moneda base si existe.
    fn obtener_valoracion(
        &self,
        movimiento_id: &str,
        moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String>;

    /// Guarda la tasa aplicada a un movimiento solo si aún no existía.
    fn guardar_valoracion_si_no_existe(
        &mut self,
        movimiento_id: &str,
        moneda_base: &str,
        tasa: &TasaAplicadaGasto,
    ) -> Result<(), String>;
}

/// Adaptador por defecto que no persiste valoraciones y delega en tasas del libro.
#[derive(Debug, Default, Clone, Copy)]
pub struct SinPersistenciaValoraciones;

impl RepositorioValoracionesGasto for SinPersistenciaValoraciones {
    fn obtener_valoracion(
        &self,
        _movimiento_id: &str,
        _moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String> {
        Ok(None)
    }

    fn guardar_valoracion_si_no_existe(
        &mut self,
        _movimiento_id: &str,
        _moneda_base: &str,
        _tasa: &TasaAplicadaGasto,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// Vista mensual del presupuesto con su gasto acumulado y porcentaje de avance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvancePresupuestoMensual {
    pub presupuesto: PresupuestoMensual,
    pub gasto: ResumenGastoMensual,
    pub porcentaje_exacto: Option<String>,
    pub alcanzo_umbral: Option<bool>,
    pub excedido: Option<bool>,
}

/// Calcula el mes calendario indicado o el mes actual desde el reloj.
fn resolver_mes(mes_opt: Option<&str>, reloj: &impl Reloj) -> Result<MesPresupuesto, ErrorDominio> {
    match mes_opt {
        Some(texto) => MesPresupuesto::desde_str(texto)
            .map_err(|_| ErrorGastoMensual::MesInvalido.into()),
        None => Ok(MesPresupuesto::desde_fecha(
            reloj.ahora().with_timezone(&Local).date_naive(),
        )),
    }
}

/// Lee los eventos del repositorio convirtiendo fallos a error de dominio.
fn leer_eventos<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    repo.obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))
}

/// Obtiene las tasas vigentes respetando el orden ascendente e inserción del libro.
fn obtener_tasas_ordenadas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let mut tasas = ejecutar_listar_tasas(repo)?;
    // Revierte el orden descendente para que la última tasa del día prevalezca.
    tasas.reverse();
    Ok(tasas)
}

/// Calcula el resumen mensual de una categoría coordinando tasas conservadas.
fn valorar_categoria_en_mes<V: RepositorioValoracionesGasto>(
    categoria_id: &str,
    mes: MesPresupuesto,
    moneda_objetivo: &Moneda,
    categorias: &[CategoriaJerarquica],
    gastos_libro: &[GastoVigenteLibro],
    tasas: &[TasaCambio],
    valoraciones: &mut V,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let (categoria, ids) = ids_categoria_con_subcategorias(categoria_id, categorias)?;
    let gastos_mes = filtrar_gastos_de_categoria_en_mes(gastos_libro, mes, &ids);

    let mut tasas_conservadas: HashMap<String, TasaAplicadaGasto> = HashMap::new();
    for gasto in &gastos_mes {
        let encontrada = valoraciones
            .obtener_valoracion(&gasto.movimiento_id, &moneda_objetivo.codigo)
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "almacenamiento",
                    "No se pudo consultar la valoración conservada del gasto.",
                )
            })?;
        if let Some(tasa) = encontrada {
            tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
        }
    }

    let resumen = calcular_resumen_gasto_mensual(
        &categoria,
        mes,
        moneda_objetivo,
        &gastos_mes,
        tasas,
        &tasas_conservadas,
    )?;

    for valorado in &resumen.detalle {
        if !tasas_conservadas.contains_key(&valorado.movimiento_id)
            && let Some(tasa) = &valorado.tasa_aplicada
        {
            // Guarda la tasa solo la primera vez que se valora el movimiento.
            valoraciones
                .guardar_valoracion_si_no_existe(
                    &valorado.movimiento_id,
                    &moneda_objetivo.codigo,
                    tasa,
                )
                .map_err(|_| {
                    ErrorDominio::nuevo(
                        "almacenamiento",
                        "No se pudo guardar la valoración del gasto.",
                    )
                })?;
        }
    }

    Ok(resumen)
}

/// Consulta el gasto mensual de una categoría coordinando tasas conservadas.
pub fn consultar_gasto_mensual_categoria_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    categoria_id: &str,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base_codigo = ejecutar_obtener_moneda_base(repo)?;
    let moneda_base = buscar_moneda_en(&moneda_base_codigo, &monedas)?;
    let categorias = proyectar_categorias(&eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&eventos)?;
    let tasas = obtener_tasas_ordenadas(repo)?;

    valorar_categoria_en_mes(
        categoria_id,
        mes,
        &moneda_base,
        &categorias,
        &gastos_libro,
        &tasas,
        valoraciones,
    )
}

/// Consulta el gasto mensual de una categoría usando solo tasas históricas.
pub fn consultar_gasto_mensual_categoria<R: RepositorioEventos>(
    repo: &R,
    categoria_id: &str,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let mut sin_persistencia = SinPersistenciaValoraciones;
    consultar_gasto_mensual_categoria_con_valoraciones(
        repo,
        &mut sin_persistencia,
        categoria_id,
        mes_opt,
        reloj,
    )
}

/// Consulta el avance mensual de los presupuestos coordinando tasas conservadas.
pub fn consultar_avance_presupuestos_mes_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<AvancePresupuestoMensual>, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let presupuestos = proyectar_presupuestos_en_mes(&eventos, mes)?;
    if presupuestos.is_empty() {
        return Ok(Vec::new());
    }

    let monedas = ejecutar_listar_monedas(repo)?;
    let categorias = proyectar_categorias(&eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&eventos)?;
    let tasas = obtener_tasas_ordenadas(repo)?;

    let mut avances = Vec::new();
    for presupuesto in presupuestos {
        let moneda_presupuesto = buscar_moneda_en(presupuesto.monto.moneda(), &monedas)?;
        let gasto = valorar_categoria_en_mes(
            &presupuesto.categoria_id,
            mes,
            &moneda_presupuesto,
            &categorias,
            &gastos_libro,
            &tasas,
            valoraciones,
        )?;

        let (porcentaje_exacto, alcanzo_umbral, excedido) =
            if gasto.tasas_faltantes.is_empty()
                && let Some(total) = &gasto.total_en_base
            {
                let porcentaje = calcular_porcentaje_consumido(
                    total.cantidad(),
                    presupuesto.monto.cantidad(),
                )?;
                let alerta = supera_umbral(porcentaje, presupuesto.umbral_aviso);
                let paso_limite = supera_umbral(porcentaje, 100);
                (
                    Some(porcentaje.to_string()),
                    Some(alerta),
                    Some(paso_limite),
                )
            } else {
                (None, None, None)
            };

        avances.push(AvancePresupuestoMensual {
            presupuesto,
            gasto,
            porcentaje_exacto,
            alcanzo_umbral,
            excedido,
        });
    }

    Ok(avances)
}

/// Consulta el avance mensual de los presupuestos usando solo tasas históricas.
pub fn consultar_avance_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<AvancePresupuestoMensual>, ErrorDominio> {
    let mut sin_persistencia = SinPersistenciaValoraciones;
    consultar_avance_presupuestos_mes_con_valoraciones(repo, &mut sin_persistencia, mes_opt, reloj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::crear_categoria_jerarquica;
    use crate::presupuestos::definir_presupuesto;
    use crate::tasas_monedas::{ejecutar_cambiar_moneda_base, ejecutar_registrar_tasa};
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{
        GeneradorId, RegistrarMovimiento, ejecutar_crear_cuenta_con_puertos,
        ejecutar_registrar_movimiento_con_puertos,
    };
    use std::cell::Cell;

    #[derive(Default)]
    struct RepoMemoria {
        eventos: Vec<EventoLibro>,
    }

    impl RepositorioEventos for RepoMemoria {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }

        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.eventos.clone())
        }
    }

    struct RelojFijo(DateTime<Utc>);

    impl RelojFijo {
        fn nuevo(rfc3339: &str) -> Self {
            Self(
                DateTime::parse_from_rfc3339(rfc3339)
                    .unwrap()
                    .with_timezone(&Utc),
            )
        }
    }

    impl Reloj for RelojFijo {
        fn ahora(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct IdsSecuenciales {
        contador: Cell<usize>,
    }

    impl GeneradorId for IdsSecuenciales {
        fn nuevo_id(&self) -> String {
            let siguiente = self.contador.get() + 1;
            self.contador.set(siguiente);
            format!("id-{siguiente}")
        }
    }

    #[derive(Default)]
    struct ValoracionesMemoria {
        guardadas: HashMap<(String, String), TasaAplicadaGasto>,
        llamadas_guardar: usize,
    }

    impl RepositorioValoracionesGasto for ValoracionesMemoria {
        fn obtener_valoracion(
            &self,
            movimiento_id: &str,
            moneda_base: &str,
        ) -> Result<Option<TasaAplicadaGasto>, String> {
            Ok(self
                .guardadas
                .get(&(movimiento_id.to_string(), moneda_base.to_string()))
                .cloned())
        }

        fn guardar_valoracion_si_no_existe(
            &mut self,
            movimiento_id: &str,
            moneda_base: &str,
            tasa: &TasaAplicadaGasto,
        ) -> Result<(), String> {
            self.llamadas_guardar += 1;
            self.guardadas
                .entry((movimiento_id.to_string(), moneda_base.to_string()))
                .or_insert_with(|| tasa.clone());
            Ok(())
        }
    }

    fn registrar_gasto(
        repo: &mut RepoMemoria,
        cuenta_id: &str,
        monto_str: &str,
        fecha_str: &str,
        categoria_str: &str,
        reloj: &impl Reloj,
        ids: &impl GeneradorId,
    ) {
        ejecutar_registrar_movimiento_con_puertos(
            repo,
            RegistrarMovimiento {
                cuenta_id,
                tipo_str: "gasto",
                monto_str,
                fecha_str,
                categoria_str,
                nota_opt: None,
                dispositivo_id: "disp-1",
            },
            reloj,
            ids,
        )
        .unwrap();
    }

    #[test]
    fn consulta_gasto_mensual_suma_subcategorias_y_excluye_ingresos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojFijo::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = ejecutar_crear_cuenta_con_puertos(
            &mut repo, "Efectivo", "efectivo", "USD", "1000", "disp-1", &reloj, &ids,
        )
        .unwrap();
        let padre = crear_categoria_jerarquica(
            &mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        let sub = crear_categoria_jerarquica(
            &mut repo,
            "Mercado",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(&mut repo, cta.id(), "20.00", "2026-11-05", &padre.id, &reloj, &ids);
        registrar_gasto(&mut repo, cta.id(), "30.50", "2026-11-12", &sub.id, &reloj, &ids);
        ejecutar_registrar_movimiento_con_puertos(
            &mut repo,
            RegistrarMovimiento {
                cuenta_id: cta.id(),
                tipo_str: "ingreso",
                monto_str: "500.00",
                fecha_str: "2026-11-10",
                categoria_str: "Salario",
                nota_opt: None,
                dispositivo_id: "disp-1",
            },
            &reloj,
            &ids,
        )
        .unwrap();

        let resumen =
            consultar_gasto_mensual_categoria(&repo, &padre.id, Some("2026-11"), &reloj).unwrap();
        assert_eq!(resumen.cantidad_gastos, 2);
        assert_eq!(resumen.moneda_base, "USD");
        assert_eq!(
            resumen.total_en_base.unwrap().cantidad().to_string(),
            "50.50"
        );
    }

    #[test]
    fn coordina_valoraciones_conservadas_guardando_una_sola_vez() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojFijo::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-1", &reloj, &ids).unwrap();
        let cta_usd = ejecutar_crear_cuenta_con_puertos(
            &mut repo, "Dólares", "efectivo", "USD", "500", "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cat = crear_categoria_jerarquica(
            &mut repo, "Viajes", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        ejecutar_registrar_tasa(
            &mut repo, "USD", "VES", "887.00", "2026-11-01", "BCV", "disp-1", &reloj, &ids,
        )
        .unwrap();
        registrar_gasto(&mut repo, cta_usd.id(), "30.00", "2026-11-10", &cat.id, &reloj, &ids);

        let mut valoraciones = ValoracionesMemoria::default();
        let primera = consultar_gasto_mensual_categoria_con_valoraciones(
            &repo,
            &mut valoraciones,
            &cat.id,
            Some("2026-11"),
            &reloj,
        )
        .unwrap();
        assert_eq!(
            primera.total_en_base.unwrap().cantidad().to_string(),
            "26610.00"
        );
        assert_eq!(valoraciones.llamadas_guardar, 1);

        // Registra otra tasa para la misma fecha: debe seguir usando la valoración congelada.
        ejecutar_registrar_tasa(
            &mut repo, "USD", "VES", "910.00", "2026-11-01", "BCV", "disp-1", &reloj, &ids,
        )
        .unwrap();
        let segunda = consultar_gasto_mensual_categoria_con_valoraciones(
            &repo,
            &mut valoraciones,
            &cat.id,
            Some("2026-11"),
            &reloj,
        )
        .unwrap();
        assert_eq!(
            segunda.total_en_base.unwrap().cantidad().to_string(),
            "26610.00"
        );
        assert_eq!(valoraciones.llamadas_guardar, 1);
    }

    #[test]
    fn consulta_avance_presupuestos_normal_alerta_excedido_y_sin_tasa() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojFijo::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_usd = ejecutar_crear_cuenta_con_puertos(
            &mut repo, "Efectivo", "efectivo", "USD", "1000", "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cta_eur = ejecutar_crear_cuenta_con_puertos(
            &mut repo, "Euros", "efectivo", "EUR", "1000", "disp-1", &reloj, &ids,
        )
        .unwrap();

        let cat_normal = crear_categoria_jerarquica(
            &mut repo, "Hogar", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cat_alerta = crear_categoria_jerarquica(
            &mut repo, "Transporte propio", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cat_excedido = crear_categoria_jerarquica(
            &mut repo, "Ocio", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cat_sin_tasa = crear_categoria_jerarquica(
            &mut repo, "Compras EUR", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();

        definir_presupuesto(
            &mut repo,
            &cat_normal.id,
            "100",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat_alerta.id,
            "100",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat_excedido.id,
            "100",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat_sin_tasa.id,
            "100",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(&mut repo, cta_usd.id(), "50.00", "2026-11-05", &cat_normal.id, &reloj, &ids);
        registrar_gasto(&mut repo, cta_usd.id(), "85.00", "2026-11-06", &cat_alerta.id, &reloj, &ids);
        registrar_gasto(&mut repo, cta_usd.id(), "120.00", "2026-11-07", &cat_excedido.id, &reloj, &ids);
        registrar_gasto(&mut repo, cta_eur.id(), "40.00", "2026-11-08", &cat_sin_tasa.id, &reloj, &ids);

        let avances = consultar_avance_presupuestos_mes(&repo, None, &reloj).unwrap();
        assert_eq!(avances.len(), 4);

        let buscar = |cat_id: &str| {
            avances
                .iter()
                .find(|a| a.presupuesto.categoria_id == cat_id)
                .unwrap()
        };

        let a_normal = buscar(&cat_normal.id);
        assert_eq!(a_normal.porcentaje_exacto.as_deref(), Some("50.00"));
        assert_eq!(a_normal.alcanzo_umbral, Some(false));
        assert_eq!(a_normal.excedido, Some(false));

        let a_alerta = buscar(&cat_alerta.id);
        assert_eq!(a_alerta.porcentaje_exacto.as_deref(), Some("85.00"));
        assert_eq!(a_alerta.alcanzo_umbral, Some(true));
        assert_eq!(a_alerta.excedido, Some(false));

        let a_excedido = buscar(&cat_excedido.id);
        assert_eq!(a_excedido.porcentaje_exacto.as_deref(), Some("120.00"));
        assert_eq!(a_excedido.alcanzo_umbral, Some(true));
        assert_eq!(a_excedido.excedido, Some(true));

        let a_sin_tasa = buscar(&cat_sin_tasa.id);
        assert_eq!(a_sin_tasa.gasto.total_en_base, None);
        assert_eq!(a_sin_tasa.gasto.tasas_faltantes.len(), 1);
        assert_eq!(a_sin_tasa.porcentaje_exacto, None);
        assert_eq!(a_sin_tasa.alcanzo_umbral, None);
        assert_eq!(a_sin_tasa.excedido, None);
    }

    #[test]
    fn rechaza_mes_invalido_con_campo_mes() {
        let repo = RepoMemoria::default();
        let reloj = RelojFijo::nuevo("2026-11-25T12:00:00Z");

        let err_gasto =
            consultar_gasto_mensual_categoria(&repo, "cat-1", Some("2026-13"), &reloj)
                .unwrap_err();
        assert_eq!(err_gasto.campo, "mes");

        let err_avance =
            consultar_avance_presupuestos_mes(&repo, Some("2026-13"), &reloj).unwrap_err();
        assert_eq!(err_avance.campo, "mes");
    }
}
