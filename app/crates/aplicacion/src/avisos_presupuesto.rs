//! Caso de uso para registrar movimientos y detectar avisos de presupuesto sin bloquear el guardado.

use crate::gasto_mensual::{
    RepositorioValoracionesGasto, SinPersistenciaValoraciones, valorar_categoria_del_libro,
};
use chrono::NaiveDate;
use cuentas_claras_dominio::{
    AvisoPresupuesto, DatosConsultaGastos, DatosMovimientoRegistrado, DetalleCuenta, ErrorDominio,
    EventoLibro, GeneradorId, MesPresupuesto, Moneda, PresupuestoMensual, RegistrarMovimiento,
    Reloj, RepositorioEventos, ResultadoAvancePresupuesto, TipoMovimiento, buscar_moneda_en,
    categorias_presupuesto_afectadas, detectar_aviso_por_cruce,
    ejecutar_registrar_movimiento_con_puertos, evaluar_avance_presupuesto, id_categoria_historica,
    proyectar_presupuestos_en_mes, reconstruir_datos_gastos,
};
use serde::Serialize;
use std::collections::HashSet;

/// Resultado del registro de un movimiento junto con los avisos presupuestarios emitidos.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoRegistroMovimiento {
    #[serde(flatten)]
    pub detalle: DetalleCuenta,
    pub avisos_presupuesto: Vec<AvisoPresupuesto>,
}

/// Extrae la categoría y el mes del gasto recién guardado comparando eventos.
fn extraer_categoria_y_mes_del_nuevo_gasto(
    eventos_antes: &[EventoLibro],
    eventos_despues: &[EventoLibro],
) -> Option<(String, MesPresupuesto)> {
    let mut ids_antes = HashSet::new();
    for evento in eventos_antes {
        ids_antes.insert(evento.id.as_str());
    }

    for evento in eventos_despues.iter().rev() {
        if ids_antes.contains(evento.id.as_str()) || evento.tipo != "MovimientoRegistrado" {
            continue;
        }

        let datos: DatosMovimientoRegistrado = match serde_json::from_str(&evento.datos_json) {
            Ok(d) => d,
            Err(_) => return None,
        };

        if datos.tipo != TipoMovimiento::Gasto {
            return None;
        }

        let fecha = NaiveDate::parse_from_str(&datos.fecha, "%Y-%m-%d").ok()?;
        let mes = MesPresupuesto::desde_fecha(fecha);
        let categoria_id = match datos.categoria_id {
            Some(id) => id,
            None => id_categoria_historica(&datos.categoria, &TipoMovimiento::Gasto),
        };

        return Some((categoria_id, mes));
    }

    None
}

fn evaluar_avance_categoria<V: RepositorioValoracionesGasto>(
    presupuesto: &PresupuestoMensual,
    moneda: &Moneda,
    mes: MesPresupuesto,
    datos: &DatosConsultaGastos,
    valoraciones: &mut V,
    guardar: bool,
) -> Option<ResultadoAvancePresupuesto> {
    // Calculamos los gastos igual que en los informes
    let resumen =
        valorar_categoria_del_libro(&presupuesto.categoria_id, mes, moneda, datos).ok()?;

    for gasto in &resumen.detalle {
        let id = &gasto.movimiento_id;

        // Vemos si ya teniamos una tasa guardada
        let anterior = valoraciones.obtener_valoracion(id, &moneda.codigo).ok()?;

        if anterior.is_some() || !guardar {
            continue;
        }

        // Si no la teniamos guardamos la que usamos para el gasto
        if let Some(tasa) = &gasto.tasa_aplicada {
            let _ = valoraciones.guardar_valoracion_si_no_existe(id, &moneda.codigo, tasa);
        }
    }

    // Vemos cuanto se ha gastado del presupuesto
    let resp = evaluar_avance_presupuesto(presupuesto, &resumen, moneda);

    resp.ok()
}

fn evaluar_avisos_tras_gasto<R: RepositorioEventos, V: RepositorioValoracionesGasto>(
    repo: &R,
    valoraciones: &mut V,
    eventos_antes: &[EventoLibro],
) -> Vec<AvisoPresupuesto> {
    let eventos_despues = match repo.obtener_eventos() {
        Ok(eventos) => eventos,
        Err(_) => return Vec::new(),
    };

    let (categoria_id, mes) =
        match extraer_categoria_y_mes_del_nuevo_gasto(eventos_antes, &eventos_despues) {
            Some(datos) => datos,
            None => return Vec::new(),
        };

    // Sacamos los gastos y las tasas que tenemos despues del registro
    let datos_despues = match reconstruir_datos_gastos(&eventos_despues) {
        Ok(datos) => datos,
        Err(_) => return Vec::new(),
    };

    let afectadas = categorias_presupuesto_afectadas(&categoria_id, &datos_despues.categorias);

    // Sacamos los presupuestos del mes una sola vez
    let vigentes = match proyectar_presupuestos_en_mes(&eventos_despues, mes) {
        Ok(p) => p,
        Err(_) => return Vec::new(),
    };

    let mut presupuestos = Vec::new();
    for cat_id in afectadas {
        if let Some(p) = vigentes.iter().find(|p| p.categoria_id == cat_id) {
            presupuestos.push(p.clone());
        }
    }

    if presupuestos.is_empty() {
        return Vec::new();
    }

    // Tambien necesitamos saber cuanto se habia gastado de antes
    let datos_antes = match reconstruir_datos_gastos(eventos_antes) {
        Ok(datos) => datos,
        Err(_) => return Vec::new(),
    };

    let mut avisos = Vec::new();

    for p in presupuestos {
        let moneda = match buscar_moneda_en(p.monto.moneda(), &datos_despues.monedas) {
            Ok(m) => m,
            Err(_) => continue,
        };

        // Calculamos el avance antes de agregar el gasto
        let antes =
            match evaluar_avance_categoria(&p, &moneda, mes, &datos_antes, valoraciones, false) {
                Some(resp) => resp,
                None => continue,
            };

        let despues =
            match evaluar_avance_categoria(&p, &moneda, mes, &datos_despues, valoraciones, true) {
                Some(resp) => resp,
                None => continue,
            };

        // Solo mostramos el aviso si pasamos el limite o el umbral
        if let Some(aviso) = detectar_aviso_por_cruce(&p, mes, &antes, &despues) {
            avisos.push(aviso);
        }
    }

    avisos
}

/// Registra un movimiento y detecta avisos presupuestarios usando el almacén de valoraciones dado.
pub fn registrar_movimiento_con_avisos_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &mut R,
    valoraciones: &mut V,
    entrada: RegistrarMovimiento<'_>,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<ResultadoRegistroMovimiento, ErrorDominio> {
    let es_gasto = matches!(
        TipoMovimiento::desde_str(entrada.tipo_str),
        Ok(TipoMovimiento::Gasto)
    );
    let eventos_antes = if es_gasto {
        repo.obtener_eventos().ok()
    } else {
        None
    };

    let detalle = ejecutar_registrar_movimiento_con_puertos(repo, entrada, reloj, ids)?;

    if !es_gasto {
        return Ok(ResultadoRegistroMovimiento {
            detalle,
            avisos_presupuesto: Vec::new(),
        });
    }

    let avisos_presupuesto = match eventos_antes {
        Some(antes) => evaluar_avisos_tras_gasto(repo, valoraciones, &antes),
        None => Vec::new(),
    };

    Ok(ResultadoRegistroMovimiento {
        detalle,
        avisos_presupuesto,
    })
}

/// Registra un movimiento y detecta avisos presupuestarios usando solo tasas históricas del libro.
pub fn registrar_movimiento_con_avisos<R: RepositorioEventos>(
    repo: &mut R,
    entrada: RegistrarMovimiento<'_>,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<ResultadoRegistroMovimiento, ErrorDominio> {
    let mut sin_persistencia = SinPersistenciaValoraciones;
    registrar_movimiento_con_avisos_con_valoraciones(
        repo,
        &mut sin_persistencia,
        entrada,
        reloj,
        ids,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::crear_categoria_jerarquica;
    use crate::presupuestos::definir_presupuesto;
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{
        Monto, TasaAplicadaGasto, TipoAvisoPresupuesto, catalogo_monedas,
        ejecutar_crear_cuenta_con_puertos,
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

    /// Reloj editable en memoria para fijar fechas deterministas en pruebas.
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

    /// Almacén simulado que falla siempre para verificar que nunca bloquea el gasto.
    struct ValoracionesConFallo;

    impl RepositorioValoracionesGasto for ValoracionesConFallo {
        fn obtener_valoracion(
            &self,
            _movimiento_id: &str,
            _moneda_base: &str,
        ) -> Result<Option<TasaAplicadaGasto>, String> {
            Err("fallo simulado de lectura".to_string())
        }

        fn guardar_valoracion_si_no_existe(
            &mut self,
            _movimiento_id: &str,
            _moneda_base: &str,
            _tasa: &TasaAplicadaGasto,
        ) -> Result<(), String> {
            Err("fallo simulado de escritura".to_string())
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

    fn monto_usd(texto: &str) -> Monto {
        let monedas = catalogo_monedas();
        let moneda = buscar_moneda_en("USD", &monedas).unwrap();
        Monto::desde_str_con_moneda(texto, &moneda, "monto", true).unwrap()
    }

    fn registrar_gasto(
        repo: &mut RepoMemoria,
        cuenta_id: &str,
        monto_str: &str,
        fecha_str: &str,
        categoria_str: &str,
        reloj: &impl Reloj,
        ids: &impl GeneradorId,
    ) -> ResultadoRegistroMovimiento {
        registrar_movimiento_con_avisos(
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
        .unwrap()
    }

    #[test]
    fn ciclo_completo_sin_repeticion() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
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

        let res_1 = registrar_gasto(
            &mut repo,
            &cta,
            "85.00",
            "2026-11-05",
            &cat.id,
            &reloj,
            &ids,
        );
        assert_eq!(res_1.avisos_presupuesto.len(), 1);
        assert_eq!(
            res_1.avisos_presupuesto[0].tipo,
            TipoAvisoPresupuesto::CercaDelLimite
        );
        assert_eq!(res_1.avisos_presupuesto[0].porcentaje_mostrado, 85);
        assert_eq!(res_1.avisos_presupuesto[0].monto_excedido, None);

        let res_2 = registrar_gasto(
            &mut repo,
            &cta,
            "10.00",
            "2026-11-06",
            &cat.id,
            &reloj,
            &ids,
        );
        assert!(res_2.avisos_presupuesto.is_empty());

        let res_3 = registrar_gasto(
            &mut repo,
            &cta,
            "20.00",
            "2026-11-07",
            &cat.id,
            &reloj,
            &ids,
        );
        assert_eq!(res_3.avisos_presupuesto.len(), 1);
        assert_eq!(
            res_3.avisos_presupuesto[0].tipo,
            TipoAvisoPresupuesto::Excedido
        );
        assert_eq!(res_3.avisos_presupuesto[0].porcentaje_mostrado, 115);
        assert_eq!(
            res_3.avisos_presupuesto[0].monto_excedido,
            Some(monto_usd("15.00"))
        );

        let res_4 = registrar_gasto(
            &mut repo,
            &cta,
            "10.00",
            "2026-11-08",
            &cat.id,
            &reloj,
            &ids,
        );
        assert!(res_4.avisos_presupuesto.is_empty());
        assert_eq!(res_4.detalle.movimientos.len(), 4);
    }

    #[test]
    fn salto_directo_en_orden_a_excedido_en_un_gasto() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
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

        let res = registrar_gasto(
            &mut repo,
            &cta,
            "130.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );
        assert_eq!(res.avisos_presupuesto.len(), 1);
        assert_eq!(
            res.avisos_presupuesto[0].tipo,
            TipoAvisoPresupuesto::Excedido
        );
        assert_eq!(res.avisos_presupuesto[0].porcentaje_mostrado, 130);
        assert_eq!(
            res.avisos_presupuesto[0].monto_excedido,
            Some(monto_usd("30.00"))
        );
    }

    #[test]
    fn gasto_en_subcategoria_emite_avisos_para_subcategoria_y_padre() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let padre =
            crear_categoria_jerarquica(&mut repo, "Comida", "gasto", None, "disp-1", &reloj, &ids)
                .unwrap();
        let sub = crear_categoria_jerarquica(
            &mut repo,
            "Supermercado",
            "gasto",
            Some(&padre.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        definir_presupuesto(
            &mut repo,
            &padre.id,
            "100.00",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        definir_presupuesto(
            &mut repo,
            &sub.id,
            "50.00",
            "USD",
            Some(80),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let res = registrar_gasto(
            &mut repo,
            &cta,
            "85.00",
            "2026-11-11",
            &sub.id,
            &reloj,
            &ids,
        );
        assert_eq!(res.avisos_presupuesto.len(), 2);

        let aviso_sub = res
            .avisos_presupuesto
            .iter()
            .find(|a| a.categoria_id == sub.id)
            .unwrap();
        assert_eq!(aviso_sub.tipo, TipoAvisoPresupuesto::Excedido);
        assert_eq!(aviso_sub.monto_excedido, Some(monto_usd("35.00")));

        let aviso_padre = res
            .avisos_presupuesto
            .iter()
            .find(|a| a.categoria_id == padre.id)
            .unwrap();
        assert_eq!(aviso_padre.tipo, TipoAvisoPresupuesto::CercaDelLimite);
        assert_eq!(aviso_padre.monto_excedido, None);
    }

    #[test]
    fn gasto_sin_tasa_de_cambio_guarda_sin_avisos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta_eur = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
        let cat =
            crear_categoria_jerarquica(&mut repo, "Viajes", "gasto", None, "disp-1", &reloj, &ids)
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

        let res = registrar_gasto(
            &mut repo,
            &cta_eur,
            "95.00",
            "2026-11-12",
            &cat.id,
            &reloj,
            &ids,
        );
        assert_eq!(res.detalle.movimientos.len(), 1);
        assert!(res.avisos_presupuesto.is_empty());
    }

    #[test]
    fn ingreso_se_guarda_sin_emitir_avisos() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Efectivo", "USD", &reloj, &ids);
        let res = registrar_movimiento_con_avisos(
            &mut repo,
            RegistrarMovimiento {
                cuenta_id: &cta,
                tipo_str: "ingreso",
                monto_str: "500.00",
                fecha_str: "2026-11-12",
                categoria_str: "Salario",
                nota_opt: None,
                dispositivo_id: "disp-1",
            },
            &reloj,
            &ids,
        )
        .unwrap();

        assert_eq!(res.detalle.movimientos.len(), 1);
        assert!(res.avisos_presupuesto.is_empty());
    }

    #[test]
    fn error_en_valoraciones_no_bloquea_el_gasto_y_json_es_compatible() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-15T12:00:00Z");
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

        let mut valoraciones_fallo = ValoracionesConFallo;
        let res = registrar_movimiento_con_avisos_con_valoraciones(
            &mut repo,
            &mut valoraciones_fallo,
            RegistrarMovimiento {
                cuenta_id: &cta,
                tipo_str: "gasto",
                monto_str: "90.00",
                fecha_str: "2026-11-13",
                categoria_str: &cat.id,
                nota_opt: None,
                dispositivo_id: "disp-1",
            },
            &reloj,
            &ids,
        )
        .unwrap();

        assert_eq!(res.detalle.movimientos.len(), 1);
        assert!(res.avisos_presupuesto.is_empty());

        let json = serde_json::to_value(&res).unwrap();
        assert!(json.get("saldoActual").is_some());
        assert!(json.get("composicion").is_some());
        assert!(json.get("movimientos").is_some());
        assert!(json.get("avisosPresupuesto").is_some());
    }

    #[test]
    fn aviso_conserva_el_valor_de_los_gastos_anteriores() {
        use crate::tasas_monedas::ejecutar_registrar_tasa_con_vigencia;

        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-11-10T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let cta = crear_cuenta(&mut repo, "Euros", "EUR", &reloj, &ids);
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

        // Registramos la tasa que tenemos al hacer el primer gasto
        ejecutar_registrar_tasa_con_vigencia(
            &mut repo,
            "EUR",
            "USD",
            "1.20",
            "2026-11-01",
            "manual",
            Some("2026-11-30"),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let resp = registrar_gasto(
            &mut repo,
            &cta,
            "50.00",
            "2026-11-10",
            &cat.id,
            &reloj,
            &ids,
        );

        assert!(resp.avisos_presupuesto.is_empty());

        // Ahora cambiamos la tasa para una fecha del pasado
        let reloj = RelojEditable::nuevo("2026-11-12T12:00:00Z");

        ejecutar_registrar_tasa_con_vigencia(
            &mut repo,
            "EUR",
            "USD",
            "2.00",
            "2026-11-05",
            "manual",
            Some("2026-11-30"),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        // Hacemos otro gasto con la tasa nueva
        let reloj = RelojEditable::nuevo("2026-11-13T12:00:00Z");

        let resp = registrar_gasto(
            &mut repo,
            &cta,
            "15.00",
            "2026-11-13",
            &cat.id,
            &reloj,
            &ids,
        );

        assert_eq!(resp.avisos_presupuesto.len(), 1);
        assert_eq!(
            resp.avisos_presupuesto[0].tipo,
            TipoAvisoPresupuesto::CercaDelLimite
        );
        assert_eq!(
            resp.avisos_presupuesto[0].gastado_en_base,
            monto_usd("90.00")
        );

        // El aviso y la consulta del presupuesto deben mostrar lo mismo
        let avances =
            crate::gasto_mensual::consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj)
                .unwrap();

        assert_eq!(
            avances[0].gasto.total_en_base.as_ref().unwrap(),
            &resp.avisos_presupuesto[0].gastado_en_base
        );
    }
}
