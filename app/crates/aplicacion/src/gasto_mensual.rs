//! Casos de uso de gasto mensual por categoría y avance de presupuestos.

use chrono::Local;
use cuentas_claras_dominio::{
    CategoriaJerarquica, ErrorDominio, ErrorGastoMensual, EventoLibro, GastoVigenteLibro,
    MesPresupuesto, Moneda, PresupuestoMensual, Reloj, RepositorioEventos,
    ResultadoAvancePresupuesto, ResumenGastoMensual, TasaAplicadaGasto, TasaCambio,
    buscar_moneda_en, calcular_resumen_gasto_mensual, ejecutar_listar_monedas,
    ejecutar_listar_tasas, ejecutar_obtener_moneda_base, evaluar_avance_presupuesto,
    extraer_gastos_vigentes_del_libro, filtrar_gastos_de_categoria_en_mes,
    ids_categoria_con_subcategorias, proyectar_categorias, proyectar_presupuestos_en_mes,
};
use cuentas_claras_dominio::{
    DatosConsultaGastos, reconstruir_datos_gastos, tasa_para_gasto,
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

/// Vista mensual del presupuesto con su gasto acumulado y resultado de avance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvancePresupuestoMensual {
    pub presupuesto: PresupuestoMensual,
    pub gasto: ResumenGastoMensual,
    pub resultado: ResultadoAvancePresupuesto,
}

/// Calcula el mes calendario indicado o el mes actual desde el reloj.
fn resolver_mes(mes_opt: Option<&str>, reloj: &impl Reloj) -> Result<MesPresupuesto, ErrorDominio> {
    match mes_opt {
        Some(texto) => {
            MesPresupuesto::desde_str(texto).map_err(|_| ErrorGastoMensual::MesInvalido.into())
        }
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
#[allow(clippy::too_many_arguments)]
fn valorar_categoria_en_mes<V: RepositorioValoracionesGasto>(
    categoria_id: &str,
    mes: MesPresupuesto,
    moneda_objetivo: &Moneda,
    monedas: &[Moneda],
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
        monedas,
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
        &monedas,
        &categorias,
        &gastos_libro,
        &tasas,
        valoraciones,
    )
}

pub(crate) fn valorar_categoria_del_libro(
    categoria_id: &str,
    mes: MesPresupuesto,
    moneda: &Moneda,
    datos: &DatosConsultaGastos,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let (categoria, ids) =
        ids_categoria_con_subcategorias(categoria_id, &datos.categorias)?;

    // Nos quedamos con los gastos de la categoria y sus subcategorias
    let gastos = filtrar_gastos_de_categoria_en_mes(&datos.gastos, mes, &ids);
    let mut tasas = HashMap::new();

    for gasto in &gastos {
        // Buscamos la tasa que corresponde a la fecha de este gasto
        let resp = match tasa_para_gasto(gasto, &moneda.codigo, datos) {
            Ok(t) => t,
            Err(e) => {
                // Si falta una tasa seguimos revisando los demas gastos
                if e.campo == "tasa" {
                    continue;
                }

                return Err(e);
            }
        };

        if let Some(t) = resp.tasa {
            let aplicada = TasaAplicadaGasto {
                tasa_id: t.id,
                origen: t.origen,
                destino: t.destino,
                valor: t.valor,
                fecha: t.fecha,
                inversa: resp.inversa,
            };

            tasas.insert(gasto.movimiento_id.clone(), aplicada);
        }
    }

    // No buscamos otras tasas porque podriamos cambiar el valor de un gasto viejo
    let resp = calcular_resumen_gasto_mensual(
        &categoria,
        mes,
        moneda,
        &datos.monedas,
        &gastos,
        &[],
        &tasas,
    )?;

    Ok(resp)
}

/// Consulta el gasto mensual de una categoría usando solo tasas históricas.
pub fn consultar_gasto_mensual_categoria<R: RepositorioEventos>(
    repo: &R,
    categoria_id: &str,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;

    // Leemos los gastos junto a las tasas que ya tenian
    let eventos = leer_eventos(repo)?;
    let datos = reconstruir_datos_gastos(&eventos)?;

    let moneda = buscar_moneda_en(&datos.moneda_base, &datos.monedas)?;

    valorar_categoria_del_libro(categoria_id, mes, &moneda, &datos)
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
            &monedas,
            &categorias,
            &gastos_libro,
            &tasas,
            valoraciones,
        )?;

        // Delega la clasificación exacta y el manejo de tasas faltantes al dominio.
        let resultado = evaluar_avance_presupuesto(&presupuesto, &gasto, &moneda_presupuesto)?;

        avances.push(AvancePresupuestoMensual {
            presupuesto,
            gasto,
            resultado,
        });
    }

    Ok(avances)
}

/// Revisa el avance mensual de los presupuestos usando solo tasas históricas.
pub fn consultar_avance_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<AvancePresupuestoMensual>, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let presupuestos = proyectar_presupuestos_en_mes(&eventos, mes)?;

    // Si no tenemos presupuestos salimos de una vez
    if presupuestos.is_empty() {
        return Ok(Vec::new());
    }

    // Sacamos los datos de los gastos
    let datos = reconstruir_datos_gastos(&eventos)?;
    let mut resp = Vec::new();

    for p in presupuestos {
        // Buscamos la moneda que se uso para ese presupuesto
        let moneda = buscar_moneda_en(p.monto.moneda(), &datos.monedas)?;
        let gasto = valorar_categoria_del_libro(&p.categoria_id, mes, &moneda, &datos)?;

        // Vemos cuanto se ha gastado hasta ahora
        let avance = evaluar_avance_presupuesto(&p, &gasto, &moneda)?;

        let resultado = AvancePresupuestoMensual {
            presupuesto: p,
            gasto,
            resultado: avance,
        };

        resp.push(resultado);
    }

    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::crear_categoria_jerarquica;
    use crate::presupuestos::definir_presupuesto;
    use crate::tasas_monedas::{
        ejecutar_cambiar_moneda_base, ejecutar_eliminar_tasa, ejecutar_registrar_tasa,
    };
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{
        DatosGastoDeGrupoAplicado, DatosMovimientoRegistrado, EstadoPresupuesto, GeneradorId,
        Monto, RegistrarMovimiento, SubtotalMoneda, TipoMovimiento, catalogo_monedas,
        ejecutar_corregir_movimiento_con_puertos, ejecutar_crear_cuenta_con_puertos,
        ejecutar_registrar_movimiento_con_puertos, id_categoria_historica,
        id_derivado_evento_servidor, id_evento_gasto_grupo,
    };
    use std::cell::Cell;

    /// Repositorio en memoria para probar casos de uso sin SQLite.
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

    /// Reloj editable en memoria para simular cambios de mes en pruebas.
    struct RelojEditable {
        actual: DateTime<Utc>,
    }

    impl RelojEditable {
        /// Crea un reloj editable a partir de una fecha RFC 3339.
        fn nuevo(rfc3339: &str) -> Self {
            Self {
                actual: DateTime::parse_from_rfc3339(rfc3339)
                    .unwrap()
                    .with_timezone(&Utc),
            }
        }

        /// Cambia el instante actual del reloj para simular otro mes.
        fn fijar(&mut self, rfc3339: &str) {
            self.actual = DateTime::parse_from_rfc3339(rfc3339)
                .unwrap()
                .with_timezone(&Utc);
        }
    }

    impl Reloj for RelojEditable {
        fn ahora(&self) -> DateTime<Utc> {
            self.actual
        }
    }

    /// Generador secuencial simple para asignar identificadores deterministas en pruebas.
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

    /// Almacén en memoria para verificar conservación de tasas sin SQLite.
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

    fn crear_cuenta(
        repo: &mut RepoMemoria,
        nombre: &str,
        moneda: &str,
        reloj: &impl Reloj,
        ids: &impl GeneradorId,
    ) -> String {
        ejecutar_crear_cuenta_con_puertos(
            repo, nombre, "efectivo", moneda, "5000", "disp-1", reloj, ids,
        )
        .unwrap()
        .id()
        .to_string()
    }

    fn registrar_movimiento(
        repo: &mut RepoMemoria,
        cuenta_id: &str,
        tipo_str: &str,
        monto_str: &str,
        fecha_str: &str,
        categoria_str: &str,
        reloj: &impl Reloj,
    ) -> String {
        let ids = IdsSecuenciales {
            contador: Cell::new(repo.eventos.len() * 10 + 1),
        };
        ejecutar_registrar_movimiento_con_puertos(
            repo,
            RegistrarMovimiento {
                cuenta_id,
                tipo_str,
                monto_str,
                fecha_str,
                categoria_str,
                nota_opt: None,
                dispositivo_id: "disp-1",
            },
            reloj,
            &ids,
        )
        .unwrap();

        let ultimo = repo.eventos.last().unwrap();
        let datos: DatosMovimientoRegistrado = serde_json::from_str(&ultimo.datos_json).unwrap();
        datos.movimiento_id
    }

    fn monto_desde_str(valor: &str, codigo_moneda: &str) -> Monto {
        let monedas = catalogo_monedas();
        let moneda = buscar_moneda_en(codigo_moneda, &monedas).unwrap();
        Monto::desde_str_con_moneda(valor, &moneda, "monto", true).unwrap()
    }

    fn agregar_gasto_grupo(
        repo: &mut RepoMemoria,
        datos: DatosGastoDeGrupoAplicado,
        reloj: &impl Reloj,
    ) {
        let evento = EventoLibro {
            id: id_evento_gasto_grupo(&datos.evento_servidor_id, &datos.cuenta_id),
            tipo: "GastoDeGrupoAplicado".to_string(),
            momento_registro: reloj.ahora(),
            dispositivo_origen: "servidor".to_string(),
            datos_json: serde_json::to_string(&datos).unwrap(),
        };
        repo.guardar_evento_local(&evento).unwrap();
    }

    #[test]
    fn jerarquia_categorias_padre_suma_subcategorias_y_subcategoria_solo_lo_propio() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let padre =
            crear_categoria_jerarquica(&mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        let sub_super = crear_categoria_jerarquica(
            &mut repo,
            "Supermercado",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let sub_rest = crear_categoria_jerarquica(
            &mut repo,
            "Restaurantes",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let otra = crear_categoria_jerarquica(
            &mut repo,
            "Salud propia",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "20.00",
            "2026-11-05",
            &padre.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "30.50",
            "2026-11-10",
            &sub_super.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "15.00",
            "2026-11-12",
            &sub_rest.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "40.00",
            "2026-11-15",
            &otra.id,
            &reloj,
        );

        let resumen_padre =
            consultar_gasto_mensual_categoria(&repo, &padre.id, Some("2026-11"), &reloj).unwrap();
        assert_eq!(resumen_padre.cantidad_gastos, 3);
        assert_eq!(
            resumen_padre.total_en_base.unwrap().cantidad().to_string(),
            "65.50"
        );

        let resumen_sub =
            consultar_gasto_mensual_categoria(&repo, &sub_super.id, Some("2026-11"), &reloj)
                .unwrap();
        assert_eq!(resumen_sub.cantidad_gastos, 1);
        assert_eq!(
            resumen_sub.total_en_base.unwrap().cantidad().to_string(),
            "30.50"
        );
    }

    #[test]
    fn ajustes_y_correcciones_actualizan_monto_y_conservan_mes_original() {
        let mut repo = RepoMemoria::default();
        let mut reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat = crear_categoria_jerarquica(
            &mut repo,
            "Servicios propios",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let mov_sube = registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "50.00",
            "2026-11-05",
            &cat.id,
            &reloj,
        );
        let mov_baja = registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "80.00",
            "2026-11-10",
            &cat.id,
            &reloj,
        );
        let mov_anula = registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "30.00",
            "2026-11-15",
            &cat.id,
            &reloj,
        );

        ejecutar_corregir_movimiento_con_puertos(
            &mut repo, &cta, &mov_sube, "75.00", "disp-1", &reloj, &ids,
        )
        .unwrap();

        // Corrige en diciembre para validar que los ajustes no cambian el mes del gasto.
        reloj.fijar("2026-12-03T12:00:00Z");
        ejecutar_corregir_movimiento_con_puertos(
            &mut repo, &cta, &mov_baja, "35.00", "disp-1", &reloj, &ids,
        )
        .unwrap();
        ejecutar_corregir_movimiento_con_puertos(
            &mut repo, &cta, &mov_anula, "0.00", "disp-1", &reloj, &ids,
        )
        .unwrap();

        let noviembre =
            consultar_gasto_mensual_categoria(&repo, &cat.id, Some("2026-11"), &reloj).unwrap();
        assert_eq!(noviembre.cantidad_gastos, 2);
        assert_eq!(
            noviembre.total_en_base.unwrap().cantidad().to_string(),
            "110.00"
        );

        let diciembre =
            consultar_gasto_mensual_categoria(&repo, &cat.id, Some("2026-12"), &reloj).unwrap();
        assert_eq!(diciembre.cantidad_gastos, 0);
        assert_eq!(diciembre.total_en_base.unwrap().cantidad().to_string(), "0");
    }

    #[test]
    fn gastos_de_grupo_usa_otros_gastos_subcategoria_explicita_y_sin_duplicar() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_1 = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cta_2 = crear_cuenta(&mut repo, "Banco", "USD", &reloj, &ids);
        let cat_viajes =
            crear_categoria_jerarquica(&mut repo, "Viajes", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        let sub_hotel = crear_categoria_jerarquica(
            &mut repo,
            "Hotel",
            "gasto",
            Some(&cat_viajes.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let datos_sin_cat_1 = DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-1"),
            cuenta_id: cta_1.clone(),
            evento_servidor_id: "srv-1".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Cena · Pizza".to_string(),
            fecha: "2026-11-14".to_string(),
            monto: monto_desde_str("25.00", "USD"),
            incluye_centimos_redondeo: false,
            categoria: None,
            categoria_id: None,
        };
        let mut datos_sin_cat_2 = datos_sin_cat_1.clone();
        datos_sin_cat_2.cuenta_id = cta_2;

        agregar_gasto_grupo(&mut repo, datos_sin_cat_1, &reloj);
        agregar_gasto_grupo(&mut repo, datos_sin_cat_2, &reloj);
        agregar_gasto_grupo(
            &mut repo,
            DatosGastoDeGrupoAplicado {
                movimiento_id: id_derivado_evento_servidor(
                    "cuentas-claras:gasto-grupo-mov",
                    "srv-2",
                ),
                cuenta_id: cta_1,
                evento_servidor_id: "srv-2".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-2".to_string(),
                concepto: "Playa · Posada".to_string(),
                fecha: "2026-11-16".to_string(),
                monto: monto_desde_str("60.00", "USD"),
                incluye_centimos_redondeo: false,
                categoria: None,
                categoria_id: Some(sub_hotel.id.clone()),
            },
            &reloj,
        );

        let cat_otros = id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto);
        let resumen_otros =
            consultar_gasto_mensual_categoria(&repo, &cat_otros, Some("2026-11"), &reloj).unwrap();
        assert_eq!(resumen_otros.cantidad_gastos, 1);
        assert_eq!(
            resumen_otros.total_en_base.unwrap().cantidad().to_string(),
            "25.00"
        );
        assert!(resumen_otros.detalle[0].es_gasto_de_grupo);

        let resumen_sub =
            consultar_gasto_mensual_categoria(&repo, &sub_hotel.id, Some("2026-11"), &reloj)
                .unwrap();
        assert_eq!(resumen_sub.cantidad_gastos, 1);
        assert_eq!(
            resumen_sub.total_en_base.unwrap().cantidad().to_string(),
            "60.00"
        );
        assert!(resumen_sub.detalle[0].es_gasto_de_grupo);

        let resumen_padre =
            consultar_gasto_mensual_categoria(&repo, &cat_viajes.id, Some("2026-11"), &reloj)
                .unwrap();
        assert_eq!(resumen_padre.cantidad_gastos, 1);
        assert_eq!(
            resumen_padre.total_en_base.unwrap().cantidad().to_string(),
            "60.00"
        );
    }

    #[test]
    fn excluye_ingresos_y_eventos_ajenos_al_gasto() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        ejecutar_registrar_tasa(
            &mut repo,
            "EUR",
            "USD",
            "1.10",
            "2026-11-01",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let mov_ingreso = registrar_movimiento(
            &mut repo,
            &cta,
            "ingreso",
            "500.00",
            "2026-11-05",
            "Salario",
            &reloj,
        );
        ejecutar_corregir_movimiento_con_puertos(
            &mut repo,
            &cta,
            &mov_ingreso,
            "600.00",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "18.50",
            "2026-11-08",
            "Alimentación",
            &reloj,
        );

        let cat_comida = id_categoria_historica("Alimentación", &TipoMovimiento::Gasto);
        let resumen =
            consultar_gasto_mensual_categoria(&repo, &cat_comida, Some("2026-11"), &reloj).unwrap();
        assert_eq!(resumen.cantidad_gastos, 1);
        assert_eq!(
            resumen.total_en_base.unwrap().cantidad().to_string(),
            "18.50"
        );

        let cat_salario = id_categoria_historica("Salario", &TipoMovimiento::Ingreso);
        let err = consultar_gasto_mensual_categoria(&repo, &cat_salario, Some("2026-11"), &reloj)
            .unwrap_err();
        assert_eq!(err.campo, "categoria");
    }

    #[test]
    fn multiples_monedas_por_fecha_y_caso_referencia_no_alteran_pasado() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-1", &reloj, &ids).unwrap();
        let cta_usd = crear_cuenta(&mut repo, "Dólares", "USD", &reloj, &ids);
        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cta_ves = crear_cuenta(&mut repo, "Bolívares", "VES", &reloj, &ids);

        let cat_ref = crear_categoria_jerarquica(
            &mut repo,
            "Referencia BCV",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_multi = crear_categoria_jerarquica(
            &mut repo,
            "Compras globales",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        ejecutar_registrar_tasa(
            &mut repo,
            "USD",
            "VES",
            "887.00",
            "2026-11-01",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        ejecutar_registrar_tasa(
            &mut repo,
            "EUR",
            "VES",
            "950.00",
            "2026-11-05",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_movimiento(
            &mut repo,
            &cta_usd,
            "gasto",
            "30.00",
            "2026-11-10",
            &cat_ref.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_usd,
            "gasto",
            "30.00",
            "2026-11-10",
            &cat_multi.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_eur,
            "gasto",
            "10.00",
            "2026-11-12",
            &cat_multi.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_ves,
            "gasto",
            "1000.00",
            "2026-11-15",
            &cat_multi.id,
            &reloj,
        );

        let ref_antes =
            consultar_gasto_mensual_categoria(&repo, &cat_ref.id, Some("2026-11"), &reloj).unwrap();
        let multi_antes =
            consultar_gasto_mensual_categoria(&repo, &cat_multi.id, Some("2026-11"), &reloj)
                .unwrap();
        assert_eq!(
            ref_antes.total_en_base.unwrap().cantidad().to_string(),
            "26610.00"
        );
        assert_eq!(
            multi_antes.total_en_base.unwrap().cantidad().to_string(),
            "37110.00"
        );

        // Registra tasas posteriores: los gastos de días previos conservan su tasa histórica.
        ejecutar_registrar_tasa(
            &mut repo,
            "USD",
            "VES",
            "900.00",
            "2026-11-20",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        ejecutar_registrar_tasa(
            &mut repo,
            "EUR",
            "VES",
            "980.00",
            "2026-11-20",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let ref_despues =
            consultar_gasto_mensual_categoria(&repo, &cat_ref.id, Some("2026-11"), &reloj).unwrap();
        let multi_despues =
            consultar_gasto_mensual_categoria(&repo, &cat_multi.id, Some("2026-11"), &reloj)
                .unwrap();
        assert_eq!(
            ref_despues.total_en_base.unwrap().cantidad().to_string(),
            "26610.00"
        );
        assert_eq!(
            multi_despues.total_en_base.unwrap().cantidad().to_string(),
            "37110.00"
        );
    }

    #[test]
    fn conservacion_con_valoraciones_memoria_resiste_tasa_retroactiva_y_eliminada() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-1", &reloj, &ids).unwrap();
        let cta_usd = crear_cuenta(&mut repo, "Dólares", "USD", &reloj, &ids);
        let cat = crear_categoria_jerarquica(
            &mut repo, "Equipaje", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();

        let tasa_inicial = ejecutar_registrar_tasa(
            &mut repo,
            "USD",
            "VES",
            "887.00",
            "2026-11-01",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        registrar_movimiento(
            &mut repo,
            &cta_usd,
            "gasto",
            "30.00",
            "2026-11-10",
            &cat.id,
            &reloj,
        );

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

        // Elimina la tasa original y agrega una tasa retroactiva distinta antes del gasto.
        ejecutar_eliminar_tasa(&mut repo, &tasa_inicial.id, "disp-1", &reloj, &ids).unwrap();
        ejecutar_registrar_tasa(
            &mut repo,
            "USD",
            "VES",
            "940.00",
            "2026-11-05",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let con_conservacion = consultar_gasto_mensual_categoria_con_valoraciones(
            &repo,
            &mut valoraciones,
            &cat.id,
            Some("2026-11"),
            &reloj,
        )
        .unwrap();
        assert_eq!(
            con_conservacion
                .total_en_base
                .unwrap()
                .cantidad()
                .to_string(),
            "26610.00"
        );
        assert_eq!(valoraciones.llamadas_guardar, 1);

        // La consulta normal tambien debe mantener el valor anterior
        let resp =
            consultar_gasto_mensual_categoria(&repo, &cat.id, Some("2026-11"), &reloj).unwrap();

        assert_eq!(
            resp.total_en_base.unwrap().cantidad().to_string(),
            "26610.00"
        );
    }

    #[test]
    fn tasa_faltante_deja_total_y_porcentajes_en_none_con_par_y_fecha_exactos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cat = crear_categoria_jerarquica(
            &mut repo,
            "Importados",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat.id,
            "100",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        registrar_movimiento(
            &mut repo,
            &cta_eur,
            "gasto",
            "40.00",
            "2026-11-08",
            &cat.id,
            &reloj,
        );

        let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(avances.len(), 1);

        let avance = &avances[0];
        assert_eq!(avance.gasto.total_en_base, None);
        assert_eq!(avance.gasto.total_exacto_en_base, None);
        match &avance.resultado {
            ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
                tasas_faltantes,
                subtotales_por_moneda,
            } => {
                assert_eq!(tasas_faltantes.len(), 1);
                assert_eq!(tasas_faltantes[0].origen, "EUR");
                assert_eq!(tasas_faltantes[0].destino, "USD");
                assert_eq!(tasas_faltantes[0].fecha, "2026-11-08");
                assert_eq!(
                    subtotales_por_moneda,
                    &[SubtotalMoneda {
                        codigo: "EUR".to_string(),
                        simbolo: "€".to_string(),
                        subtotal: "40.00".to_string(),
                    }]
                );
            }
            ResultadoAvancePresupuesto::Calculado { .. } => {
                panic!("Se esperaba resultado pendiente cuando falta la tasa.");
            }
        }
    }

    #[test]
    fn precision_decimal_en_porcentaje_de_avance_y_bordes_del_umbral() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat_bajo = crear_categoria_jerarquica(
            &mut repo,
            "Borde abajo",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_exacto = crear_categoria_jerarquica(
            &mut repo,
            "Borde exacto",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_arriba = crear_categoria_jerarquica(
            &mut repo,
            "Borde arriba",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_cien = crear_categoria_jerarquica(
            &mut repo,
            "Limite exacto",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_frac = crear_categoria_jerarquica(
            &mut repo,
            "Fraccion exacta",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        for cat_id in [&cat_bajo.id, &cat_exacto.id, &cat_arriba.id, &cat_cien.id] {
            definir_presupuesto(
                &mut repo,
                cat_id,
                "100",
                "USD",
                Some(80),
                "disp-1",
                &reloj,
                &ids,
            )
            .unwrap();
        }
        definir_presupuesto(
            &mut repo,
            &cat_frac.id,
            "300",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "79.99",
            "2026-11-05",
            &cat_bajo.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "80.00",
            "2026-11-05",
            &cat_exacto.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "80.01",
            "2026-11-05",
            &cat_arriba.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "100.00",
            "2026-11-05",
            &cat_cien.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "239.99",
            "2026-11-05",
            &cat_frac.id,
            &reloj,
        );

        let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        let buscar = |cat_id: &str| {
            avances
                .iter()
                .find(|a| a.presupuesto.categoria_id == cat_id)
                .unwrap()
        };

        let abajo = buscar(&cat_bajo.id);
        assert_eq!(
            abajo.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("79.99", "USD"),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        let exacto = buscar(&cat_exacto.id);
        assert_eq!(
            exacto.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("80.00", "USD"),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        let arriba = buscar(&cat_arriba.id);
        assert_eq!(
            arriba.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("80.01", "USD"),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        // Igual al límite sigue en CercaDelLimite sin excedente.
        let cien = buscar(&cat_cien.id);
        assert_eq!(
            cien.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("100.00", "USD"),
                porcentaje_mostrado: 100,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        let fraccion = buscar(&cat_frac.id);
        assert_eq!(
            fraccion.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("239.99", "USD"),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );
    }

    #[test]
    fn rechaza_mes_invalido_con_campo_mes() {
        let repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");

        let err_gasto =
            consultar_gasto_mensual_categoria(&repo, "cat-1", Some("2026-13"), &reloj).unwrap_err();
        assert_eq!(err_gasto.campo, "mes");

        let err_avance =
            consultar_avance_presupuestos_mes(&repo, Some("2026-13"), &reloj).unwrap_err();
        assert_eq!(err_avance.campo, "mes");
    }

    #[test]
    fn multiples_tasas_faltantes_deduplicadas_y_subtotales_sin_consolidar() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_usd = crear_cuenta(&mut repo, "Dólares", "USD", &reloj, &ids);
        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cta_usdt = crear_cuenta(&mut repo, "Tether", "USDT", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Viajes", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat.id,
            "500",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_movimiento(
            &mut repo,
            &cta_usd,
            "gasto",
            "50.00",
            "2026-11-05",
            &cat.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_eur,
            "gasto",
            "20.00",
            "2026-11-10",
            &cat.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_eur,
            "gasto",
            "35.50",
            "2026-11-10",
            &cat.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_usdt,
            "gasto",
            "15.25",
            "2026-11-12",
            &cat.id,
            &reloj,
        );

        let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(avances.len(), 1);

        match &avances[0].resultado {
            ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
                tasas_faltantes,
                subtotales_por_moneda,
            } => {
                assert_eq!(tasas_faltantes.len(), 2);
                assert_eq!(tasas_faltantes[0].origen, "EUR");
                assert_eq!(tasas_faltantes[0].destino, "USD");
                assert_eq!(tasas_faltantes[0].fecha, "2026-11-10");
                assert_eq!(tasas_faltantes[1].origen, "USDT");
                assert_eq!(tasas_faltantes[1].destino, "USD");
                assert_eq!(tasas_faltantes[1].fecha, "2026-11-12");

                for aviso in tasas_faltantes {
                    assert!(aviso.mensaje.contains("Falta una tasa"));
                    assert!(!aviso.mensaje.contains("Err"));
                    assert!(!aviso.mensaje.contains("panic"));
                    assert!(!aviso.mensaje.contains("::"));
                }

                assert_eq!(
                    subtotales_por_moneda,
                    &[
                        SubtotalMoneda {
                            codigo: "EUR".to_string(),
                            simbolo: "€".to_string(),
                            subtotal: "55.50".to_string(),
                        },
                        SubtotalMoneda {
                            codigo: "USD".to_string(),
                            simbolo: "$".to_string(),
                            subtotal: "50.00".to_string(),
                        },
                        SubtotalMoneda {
                            codigo: "USDT".to_string(),
                            simbolo: "USDT".to_string(),
                            subtotal: "15.25".to_string(),
                        },
                    ]
                );
            }
            ResultadoAvancePresupuesto::Calculado { .. } => {
                panic!("Se esperaba resultado pendiente cuando faltan tasas.");
            }
        }
    }

    #[test]
    fn aislamiento_entre_presupuestos_del_mismo_mes_con_y_sin_tasa() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_usd = crear_cuenta(&mut repo, "Dólares", "USD", &reloj, &ids);
        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cat_pendiente = crear_categoria_jerarquica(
            &mut repo, "Sin tasa", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();
        let cat_calculada = crear_categoria_jerarquica(
            &mut repo, "Con tasa", "gasto", None, "disp-1", &reloj, &ids,
        )
        .unwrap();

        for cat_id in [&cat_pendiente.id, &cat_calculada.id] {
            definir_presupuesto(
                &mut repo,
                cat_id,
                "200",
                "USD",
                Some(80),
                "disp-1",
                &reloj,
                &ids,
            )
            .unwrap();
        }

        registrar_movimiento(
            &mut repo,
            &cta_eur,
            "gasto",
            "40.00",
            "2026-11-10",
            &cat_pendiente.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta_usd,
            "gasto",
            "50.00",
            "2026-11-10",
            &cat_calculada.id,
            &reloj,
        );

        let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(avances.len(), 2);

        let pendiente = avances
            .iter()
            .find(|a| a.presupuesto.categoria_id == cat_pendiente.id)
            .unwrap();
        assert!(matches!(
            pendiente.resultado,
            ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. }
        ));

        let calculada = avances
            .iter()
            .find(|a| a.presupuesto.categoria_id == cat_calculada.id)
            .unwrap();
        assert_eq!(
            calculada.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("50.00", "USD"),
                porcentaje_mostrado: 25,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );
    }

    #[test]
    fn escenario_progresivo_especificacion_en_bolivares() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-1", &reloj, &ids).unwrap();
        let cta_ves = crear_cuenta(&mut repo, "Bolívares", "VES", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Mercado", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat.id,
            "60000.00",
            "VES",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        // Paso 1: 20.000,00 -> 33 % EnOrden.
        registrar_movimiento(
            &mut repo,
            &cta_ves,
            "gasto",
            "20000.00",
            "2026-11-02",
            &cat.id,
            &reloj,
        );
        let paso_1 = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(
            paso_1[0].resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("20000.00", "VES"),
                porcentaje_mostrado: 33,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        // Paso 2: acumulado 46.610,00 -> 78 % EnOrden.
        registrar_movimiento(
            &mut repo,
            &cta_ves,
            "gasto",
            "26610.00",
            "2026-11-08",
            &cat.id,
            &reloj,
        );
        let paso_2 = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(
            paso_2[0].resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("46610.00", "VES"),
                porcentaje_mostrado: 78,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        // Paso 3: acumulado 51.610,00 -> 86 % CercaDelLimite.
        registrar_movimiento(
            &mut repo,
            &cta_ves,
            "gasto",
            "5000.00",
            "2026-11-14",
            &cat.id,
            &reloj,
        );
        let paso_3 = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(
            paso_3[0].resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("51610.00", "VES"),
                porcentaje_mostrado: 86,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        // Paso 4: acumulado 60.610,00 -> 101 % Excedido por 610,00 VES.
        registrar_movimiento(
            &mut repo,
            &cta_ves,
            "gasto",
            "9000.00",
            "2026-11-20",
            &cat.id,
            &reloj,
        );
        let paso_4 = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(
            paso_4[0].resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("60610.00", "VES"),
                porcentaje_mostrado: 101,
                estado: EstadoPresupuesto::Excedido,
                monto_excedido: Some(monto_desde_str("610.00", "VES")),
            }
        );
    }

    #[test]
    fn casos_borde_redondeo_de_presentacion_en_aplicacion() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat_umbral = crear_categoria_jerarquica(
            &mut repo,
            "Casi umbral",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let cat_exceso = crear_categoria_jerarquica(
            &mut repo,
            "Exceso minimo",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        definir_presupuesto(
            &mut repo,
            &cat_umbral.id,
            "1000.00",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &cat_exceso.id,
            "60000.00",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "799.60",
            "2026-11-05",
            &cat_umbral.id,
            &reloj,
        );
        registrar_movimiento(
            &mut repo,
            &cta,
            "gasto",
            "60000.01",
            "2026-11-06",
            &cat_exceso.id,
            &reloj,
        );

        let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        let umbral = avances
            .iter()
            .find(|a| a.presupuesto.categoria_id == cat_umbral.id)
            .unwrap();
        assert_eq!(
            umbral.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("799.60", "USD"),
                porcentaje_mostrado: 80,
                estado: EstadoPresupuesto::EnOrden,
                monto_excedido: None,
            }
        );

        let exceso = avances
            .iter()
            .find(|a| a.presupuesto.categoria_id == cat_exceso.id)
            .unwrap();
        assert_eq!(
            exceso.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("60000.01", "USD"),
                porcentaje_mostrado: 100,
                estado: EstadoPresupuesto::Excedido,
                monto_excedido: Some(monto_desde_str("0.01", "USD")),
            }
        );
    }
}
