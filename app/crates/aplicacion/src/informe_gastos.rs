//! Caso de uso para consultar el informe jerárquico de gastos por categoría.

use crate::gasto_mensual::RepositorioValoracionesGasto;
use crate::consultas_informes::consultar_gastos_por_categoria;
use chrono::Local;
use cuentas_claras_dominio::{
    Cuenta, ErrorDominio, ErrorGastoMensual, ErrorInformeGastos, EventoLibro, GastoVigenteLibro,
    InformeGastosPorCategoria, Moneda, RangoFechasInforme, Reloj, RepositorioEventos,
    TasaAplicadaGasto, TasaCambio, buscar_moneda_en, construir_informe_gastos_por_categoria,
    ejecutar_listar_cuentas, ejecutar_listar_monedas, ejecutar_listar_tasas,
    ejecutar_obtener_moneda_base, extraer_gastos_vigentes_del_libro, proyectar_categorias,
    proyectar_presupuestos_en_mes, valorar_gasto_en_fecha,
};
use std::collections::HashMap;

/// Instantánea en memoria para proyectar todo el libro con una sola lectura.
struct InstantaneaEventos {
    eventos: Vec<EventoLibro>,
}

impl RepositorioEventos for InstantaneaEventos {
    fn guardar_evento(&mut self, _evento: &EventoLibro) -> Result<(), String> {
        Err("La instantánea de lectura no permite guardar eventos.".to_string())
    }

    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
        Ok(self.eventos.clone())
    }
}

/// Valida el filtro opcional de cuenta y obtiene su nombre si existe.
fn resolver_cuenta_filtro(
    cuenta_id_opt: Option<&str>,
    cuentas: &[Cuenta],
) -> Result<(Option<String>, Option<String>), ErrorDominio> {
    let cuenta_id = match cuenta_id_opt {
        Some(texto) => texto.trim(),
        None => return Ok((None, None)),
    };

    if cuenta_id.is_empty() {
        return Ok((None, None));
    }

    for cuenta in cuentas {
        if cuenta.id() == cuenta_id {
            return Ok((
                Some(cuenta.id().to_string()),
                Some(cuenta.nombre().to_string()),
            ));
        }
    }

    Err(ErrorInformeGastos::CuentaInexistente.into())
}

/// Consulta y conserva las tasas aplicadas para gastos vigentes del rango.
fn cargar_y_conservar_valoraciones<V: RepositorioValoracionesGasto>(
    gastos_libro: &[GastoVigenteLibro],
    rango: RangoFechasInforme,
    cuenta_id_filtro: Option<&str>,
    moneda_base: &Moneda,
    tasas: &[TasaCambio],
    valoraciones: &mut V,
) -> Result<HashMap<String, TasaAplicadaGasto>, ErrorDominio> {
    let mut tasas_conservadas = HashMap::new();
    let codigo_base = moneda_base.codigo.trim().to_uppercase();

    for gasto in gastos_libro {
        if gasto.fecha < rango.desde || gasto.fecha > rango.hasta {
            continue;
        }
        if gasto.monto_vigente.is_zero() || gasto.monto_vigente.is_sign_negative() {
            continue;
        }
        if let Some(filtro_cuenta) = cuenta_id_filtro
            && gasto.cuenta_id != filtro_cuenta
        {
            continue;
        }

        let encontrada = valoraciones
            .obtener_valoracion(&gasto.movimiento_id, &moneda_base.codigo)
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "almacenamiento",
                    "No se pudo consultar la valoración conservada del gasto.",
                )
            })?;

        if let Some(tasa) = encontrada {
            tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
            continue;
        }

        if gasto.moneda.trim().to_uppercase() == codigo_base {
            continue;
        }

        match valorar_gasto_en_fecha(gasto, &moneda_base.codigo, tasas, None) {
            Ok(valorado) => {
                if let Some(tasa) = valorado.tasa_aplicada {
                    // Guarda la tasa solo la primera vez que se valora el movimiento.
                    valoraciones
                        .guardar_valoracion_si_no_existe(
                            &gasto.movimiento_id,
                            &moneda_base.codigo,
                            &tasa,
                        )
                        .map_err(|_| {
                            ErrorDominio::nuevo(
                                "almacenamiento",
                                "No se pudo guardar la valoración del gasto.",
                            )
                        })?;
                    tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
                }
            }
            // Deja que el dominio reporte las tasas faltantes sin fallar.
            Err(ErrorGastoMensual::TasaFaltante { .. }) => {}
            Err(err) => return Err(err.into()),
        }
    }

    Ok(tasas_conservadas)
}

/// Consulta el informe jerárquico de gastos coordinando tasas conservadas.
pub fn consultar_informe_gastos_por_categoria_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    desde_opt: Option<&str>,
    hasta_opt: Option<&str>,
    cuenta_id_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<InformeGastosPorCategoria, ErrorDominio> {
    let hoy = reloj.ahora().with_timezone(&Local).date_naive();
    let rango = RangoFechasInforme::desde_opciones(desde_opt, hasta_opt, hoy)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))?;
    let snapshot = InstantaneaEventos { eventos };

    let resumen_cuentas = ejecutar_listar_cuentas(&snapshot)?;
    let monedas = ejecutar_listar_monedas(&snapshot)?;
    let moneda_base_codigo = ejecutar_obtener_moneda_base(&snapshot)?;
    let moneda_base = buscar_moneda_en(&moneda_base_codigo, &monedas)?;
    let mut tasas = ejecutar_listar_tasas(&snapshot)?;
    // Invierte el orden descendente para conservar la última tasa del día.
    tasas.reverse();

    let categorias = proyectar_categorias(&snapshot.eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&snapshot.eventos)?;

    let (cuenta_id_filtro, cuenta_nombre) =
        resolver_cuenta_filtro(cuenta_id_opt, &resumen_cuentas.cuentas)?;

    let presupuestos_mes = if cuenta_id_filtro.is_none()
        && let Some(mes) = rango.mes_calendario_completo()
    {
        proyectar_presupuestos_en_mes(&snapshot.eventos, mes)?
    } else {
        Vec::new()
    };

    let tasas_conservadas = cargar_y_conservar_valoraciones(
        &gastos_libro,
        rango,
        cuenta_id_filtro.as_deref(),
        &moneda_base,
        &tasas,
        valoraciones,
    )?;

    let informe = construir_informe_gastos_por_categoria(
        rango,
        cuenta_id_filtro.as_deref(),
        cuenta_nombre.as_deref(),
        &moneda_base,
        &monedas,
        &categorias,
        &gastos_libro,
        &tasas,
        &tasas_conservadas,
        &presupuestos_mes,
    )?;

    Ok(informe)
}

/// Consulta el informe jerárquico de gastos usando solo tasas históricas.
pub fn consultar_informe_gastos_por_categoria<R: RepositorioEventos>(
    repo: &R,
    desde_opt: Option<&str>,
    hasta_opt: Option<&str>,
    cuenta_id_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<InformeGastosPorCategoria, ErrorDominio> {
    let hoy = reloj.ahora().with_timezone(&Local).date_naive();
    let rango = RangoFechasInforme::desde_opciones(desde_opt, hasta_opt, hoy)?;

    let datos = consultar_gastos_por_categoria(repo, rango, cuenta_id_opt)?;

    Ok(datos.informe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::{archivar_categoria_jerarquica, crear_categoria_jerarquica};
    use crate::presupuestos::definir_presupuesto;
    use crate::tasas_monedas::ejecutar_registrar_tasa;
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{
        DatosGastoDeGrupoAplicado, DatosGastoDeGrupoCuentaResuelta, DatosMovimientoRegistrado,
        EstadoPresupuesto, GeneradorId, Monto, RegistrarMovimiento, ResultadoAvancePresupuesto,
        SubtotalMoneda, catalogo_monedas, ejecutar_corregir_movimiento_con_puertos,
        ejecutar_crear_cuenta_con_puertos, ejecutar_registrar_movimiento_con_puertos,
        id_derivado_evento_servidor, id_evento_gasto_grupo,
    };
    use std::cell::Cell;

    /// Repositorio en memoria que cuenta cuántas veces se lee el libro.
    #[derive(Default)]
    struct RepoMemoria {
        eventos: Vec<EventoLibro>,
        lecturas: Cell<usize>,
    }

    impl RepositorioEventos for RepoMemoria {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }

        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            self.lecturas.set(self.lecturas.get() + 1);
            Ok(self.eventos.clone())
        }
    }

    /// Reloj editable en memoria para fijar fechas en pruebas.
    struct RelojEditable {
        actual: DateTime<Utc>,
    }

    impl RelojEditable {
        /// Crea un reloj editable desde una fecha RFC 3339.
        fn nuevo(rfc3339: &str) -> Self {
            Self {
                actual: DateTime::parse_from_rfc3339(rfc3339)
                    .unwrap()
                    .with_timezone(&Utc),
            }
        }
    }

    impl Reloj for RelojEditable {
        fn ahora(&self) -> DateTime<Utc> {
            self.actual
        }
    }

    /// Generador secuencial simple para asignar identificadores deterministas.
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

    /// Almacén en memoria para verificar conservación de tasas aplicadas.
    #[derive(Default)]
    struct ValoracionesMemoria {
        guardadas: HashMap<(String, String), TasaAplicadaGasto>,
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

    fn registrar_gasto(
        repo: &mut RepoMemoria,
        cuenta_id: &str,
        monto_str: &str,
        fecha_str: &str,
        categoria_str: &str,
        reloj: &impl Reloj,
        ids: &impl GeneradorId,
    ) -> String {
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

        let ultimo = repo.eventos.last().unwrap();
        let datos: DatosMovimientoRegistrado = serde_json::from_str(&ultimo.datos_json).unwrap();
        datos.movimiento_id
    }

    fn registrar_ingreso(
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
                tipo_str: "ingreso",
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

    fn resolver_cuenta_gasto_grupo(
        repo: &mut RepoMemoria,
        evento_servidor_id: &str,
        cuenta_id: &str,
        reloj: &impl Reloj,
        ids: &impl GeneradorId,
    ) {
        let evento = EventoLibro {
            id: ids.nuevo_id(),
            tipo: "GastoDeGrupoCuentaResuelta".to_string(),
            momento_registro: reloj.ahora(),
            dispositivo_origen: "disp-1".to_string(),
            datos_json: serde_json::to_string(&DatosGastoDeGrupoCuentaResuelta {
                evento_servidor_id: evento_servidor_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
            })
            .unwrap(),
        };
        repo.guardar_evento_local(&evento).unwrap();
    }

    #[test]
    fn rango_por_defecto_usa_mes_en_curso_del_reloj_y_lee_una_sola_vez() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-20T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        registrar_gasto(
            &mut repo,
            &cta,
            "15.00",
            "2026-10-31",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "25.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );

        repo.lecturas.set(0);
        let informe =
            consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();

        assert_eq!(repo.lecturas.get(), 1);
        assert_eq!(informe.desde, "2026-11-01");
        assert_eq!(informe.hasta, "2026-11-30");
        assert_eq!(informe.cantidad_gastos, 1);
        assert_eq!(
            informe.total_general_en_base,
            Some(monto_desde_str("25.00", "USD"))
        );
    }

    #[test]
    fn rango_personalizado_multimes_y_error_si_desde_mayor_que_hasta() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat = crear_categoria_jerarquica(
            &mut repo,
            "Transporte propio",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(
            &mut repo,
            &cta,
            "10.00",
            "2026-10-15",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "20.00",
            "2026-11-05",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "40.00",
            "2026-09-20",
            &cat.id,
            &reloj,
            &ids,
        );

        let informe = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-10-01"),
            Some("2026-11-15"),
            None,
            &reloj,
        )
        .unwrap();
        assert_eq!(informe.desde, "2026-10-01");
        assert_eq!(informe.hasta, "2026-11-15");
        assert_eq!(informe.cantidad_gastos, 2);
        assert_eq!(
            informe.total_general_en_base,
            Some(monto_desde_str("30.00", "USD"))
        );

        let err = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-11-20"),
            Some("2026-11-10"),
            None,
            &reloj,
        )
        .unwrap_err();
        assert_eq!(err.campo, "desde");
    }

    #[test]
    fn desglose_subcategorias_suma_al_total_del_padre() {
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

        registrar_gasto(
            &mut repo,
            &cta,
            "20.00",
            "2026-11-04",
            &padre.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "35.50",
            "2026-11-08",
            &sub_super.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "14.50",
            "2026-11-12",
            &sub_rest.id,
            &reloj,
            &ids,
        );

        let informe = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-11-01"),
            Some("2026-11-30"),
            None,
            &reloj,
        )
        .unwrap();

        assert_eq!(informe.categorias.len(), 1);
        let fila_padre = &informe.categorias[0];
        assert_eq!(fila_padre.categoria_id, padre.id);
        assert_eq!(fila_padre.cantidad_gastos, 3);
        assert_eq!(
            fila_padre.total_en_base,
            Some(monto_desde_str("70.00", "USD"))
        );
        assert_eq!(fila_padre.subcategorias.len(), 2);
        assert_eq!(fila_padre.subcategorias[0].categoria_id, sub_super.id);
        assert_eq!(
            fila_padre.subcategorias[0].total_en_base,
            Some(monto_desde_str("35.50", "USD"))
        );
    }

    #[test]
    fn filtro_por_cuenta_incluye_gasto_de_grupo_resuelto_y_rechaza_cuenta_inexistente() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_1 = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cta_2 = crear_cuenta(&mut repo, "Banco", "USD", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Viajes", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();

        registrar_gasto(
            &mut repo,
            &cta_1,
            "50.00",
            "2026-11-03",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta_2,
            "18.00",
            "2026-11-06",
            &cat.id,
            &reloj,
            &ids,
        );

        agregar_gasto_grupo(
            &mut repo,
            DatosGastoDeGrupoAplicado {
                movimiento_id: id_derivado_evento_servidor(
                    "cuentas-claras:gasto-grupo-mov",
                    "srv-1",
                ),
                cuenta_id: cta_1.clone(),
                evento_servidor_id: "srv-1".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-1".to_string(),
                concepto: "Hotel · Posada".to_string(),
                fecha: "2026-11-10".to_string(),
                monto: monto_desde_str("40.00", "USD"),
                incluye_centimos_redondeo: false,
                categoria: None,
                categoria_id: Some(cat.id.clone()),
            },
            &reloj,
        );
        resolver_cuenta_gasto_grupo(&mut repo, "srv-1", &cta_2, &reloj, &ids);

        let informe_cta_2 = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-11-01"),
            Some("2026-11-30"),
            Some(&cta_2),
            &reloj,
        )
        .unwrap();

        assert_eq!(informe_cta_2.cuenta_id, Some(cta_2));
        assert_eq!(informe_cta_2.cuenta_nombre, Some("Banco".to_string()));
        assert_eq!(informe_cta_2.cantidad_gastos, 2);
        assert_eq!(
            informe_cta_2.total_general_en_base,
            Some(monto_desde_str("58.00", "USD"))
        );

        let err = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-11-01"),
            Some("2026-11-30"),
            Some("cta-no-existe"),
            &reloj,
        )
        .unwrap_err();
        assert_eq!(err.campo, "cuenta");
    }

    #[test]
    fn categorias_y_subcategorias_archivadas_solo_aparecen_con_gastos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let padre =
            crear_categoria_jerarquica(&mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        let sub_arch_con_gasto = crear_categoria_jerarquica(
            &mut repo,
            "Cafetería",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let sub_arch_sin_gasto = crear_categoria_jerarquica(
            &mut repo,
            "Heladería",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let padre_arch_con_gasto =
            crear_categoria_jerarquica(&mut repo, "Mudanza", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        let padre_arch_sin_gasto = crear_categoria_jerarquica(
            &mut repo,
            "Antigüedades",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(
            &mut repo,
            &cta,
            "12.00",
            "2026-11-05",
            &sub_arch_con_gasto.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta,
            "45.00",
            "2026-11-06",
            &padre_arch_con_gasto.id,
            &reloj,
            &ids,
        );

        archivar_categoria_jerarquica(&mut repo, &sub_arch_con_gasto.id, "disp-1", &reloj, &ids)
            .unwrap();
        archivar_categoria_jerarquica(&mut repo, &sub_arch_sin_gasto.id, "disp-1", &reloj, &ids)
            .unwrap();
        archivar_categoria_jerarquica(&mut repo, &padre_arch_con_gasto.id, "disp-1", &reloj, &ids)
            .unwrap();
        archivar_categoria_jerarquica(&mut repo, &padre_arch_sin_gasto.id, "disp-1", &reloj, &ids)
            .unwrap();

        let informe =
            consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();

        assert_eq!(informe.categorias.len(), 2);
        assert_eq!(informe.categorias[0].categoria_id, padre_arch_con_gasto.id);
        assert!(informe.categorias[0].archivada);
        assert_eq!(informe.categorias[1].categoria_id, padre.id);
        assert_eq!(informe.categorias[1].subcategorias.len(), 1);
        assert_eq!(
            informe.categorias[1].subcategorias[0].categoria_id,
            sub_arch_con_gasto.id
        );
        assert!(informe.categorias[1].subcategorias[0].archivada);
    }

    #[test]
    fn ajustes_gastos_de_grupo_y_exclusion_total_de_ingresos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat = crear_categoria_jerarquica(
            &mut repo,
            "Hogar propio",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let mov_ajustado = registrar_gasto(
            &mut repo,
            &cta,
            "50.00",
            "2026-11-04",
            &cat.id,
            &reloj,
            &ids,
        );
        ejecutar_corregir_movimiento_con_puertos(
            &mut repo,
            &cta,
            &mov_ajustado,
            "75.00",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_ingreso(
            &mut repo,
            &cta,
            "900.00",
            "2026-11-05",
            "Salario",
            &reloj,
            &ids,
        );

        agregar_gasto_grupo(
            &mut repo,
            DatosGastoDeGrupoAplicado {
                movimiento_id: id_derivado_evento_servidor(
                    "cuentas-claras:gasto-grupo-mov",
                    "srv-hogar",
                ),
                cuenta_id: cta.clone(),
                evento_servidor_id: "srv-hogar".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-1".to_string(),
                concepto: "Casa · Internet".to_string(),
                fecha: "2026-11-09".to_string(),
                monto: monto_desde_str("25.00", "USD"),
                incluye_centimos_redondeo: false,
                categoria: None,
                categoria_id: Some(cat.id.clone()),
            },
            &reloj,
        );

        let informe =
            consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();

        assert_eq!(informe.cantidad_gastos, 2);
        assert_eq!(
            informe.total_general_en_base,
            Some(monto_desde_str("100.00", "USD"))
        );
        assert_eq!(informe.categorias.len(), 1);
        assert_eq!(informe.categorias[0].categoria_id, cat.id);
    }

    #[test]
    fn tasas_faltantes_sin_total_consolidado_con_subtotales_y_avisos_deduplicados() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_usd = crear_cuenta(&mut repo, "Dólares", "USD", &reloj, &ids);
        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cta_ves = crear_cuenta(&mut repo, "Bolívares", "VES", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Compras", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();

        ejecutar_registrar_tasa(
            &mut repo,
            "VES",
            "USD",
            "0.02",
            "2026-11-01",
            "BCV",
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(
            &mut repo,
            &cta_usd,
            "30.00",
            "2026-11-05",
            &cat.id,
            &reloj,
            &ids,
        );
        let mov_ves = registrar_gasto(
            &mut repo,
            &cta_ves,
            "100.00",
            "2026-11-06",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta_eur,
            "10.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );
        registrar_gasto(
            &mut repo,
            &cta_eur,
            "15.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );

        let mut valoraciones = ValoracionesMemoria::default();
        let informe = consultar_informe_gastos_por_categoria_con_valoraciones(
            &repo,
            &mut valoraciones,
            None,
            None,
            None,
            &reloj,
        )
        .unwrap();

        assert!(
            valoraciones
                .guardadas
                .contains_key(&(mov_ves, "USD".to_string()))
        );
        assert_eq!(informe.total_general_en_base, None);
        assert_eq!(informe.tasas_faltantes.len(), 1);
        assert_eq!(informe.tasas_faltantes[0].origen, "EUR");
        assert_eq!(informe.tasas_faltantes[0].fecha, "2026-11-10");
        assert_eq!(
            informe.subtotales_generales_por_moneda,
            vec![
                SubtotalMoneda {
                    codigo: "EUR".to_string(),
                    simbolo: "€".to_string(),
                    subtotal: "25.00".to_string(),
                },
                SubtotalMoneda {
                    codigo: "USD".to_string(),
                    simbolo: "$".to_string(),
                    subtotal: "30.00".to_string(),
                },
                SubtotalMoneda {
                    codigo: "VES".to_string(),
                    simbolo: "Bs.".to_string(),
                    subtotal: "100.00".to_string(),
                },
            ]
        );
    }

    #[test]
    fn presupuestos_en_mes_completo_sin_cuenta_y_omitidos_con_cuenta_o_multimes() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-25T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();

        definir_presupuesto(
            &mut repo,
            &cat.id,
            "100.00",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        registrar_gasto(
            &mut repo,
            &cta,
            "85.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );

        let mes_completo =
            consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();
        assert!(mes_completo.presupuestos_aplicables);
        let presupuesto = mes_completo.categorias[0].presupuesto.as_ref().unwrap();
        assert_eq!(
            presupuesto.resultado,
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base: monto_desde_str("85.00", "USD"),
                porcentaje_mostrado: 85,
                estado: EstadoPresupuesto::CercaDelLimite,
                monto_excedido: None,
            }
        );

        let con_cuenta =
            consultar_informe_gastos_por_categoria(&repo, None, None, Some(&cta), &reloj).unwrap();
        assert!(!con_cuenta.presupuestos_aplicables);
        assert_eq!(con_cuenta.categorias[0].presupuesto, None);

        let multimes = consultar_informe_gastos_por_categoria(
            &repo,
            Some("2026-10-01"),
            Some("2026-11-30"),
            None,
            &reloj,
        )
        .unwrap();
        assert!(!multimes.presupuestos_aplicables);
        assert_eq!(multimes.categorias[0].presupuesto, None);
    }
}
