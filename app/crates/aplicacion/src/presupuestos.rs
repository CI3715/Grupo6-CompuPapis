//! Casos de uso de presupuestos mensuales por categoría, independientes de Tauri y SQLite.

use chrono::Local;
use cuentas_claras_dominio::{
    DatosPresupuestoCambiado, DatosPresupuestoDefinido, DatosPresupuestoQuitado, ErrorDominio,
    ErrorPresupuesto, EventoLibro, GeneradorId, MesPresupuesto, PresupuestoMensual, Reloj,
    RepositorioEventos, ejecutar_listar_monedas, ejecutar_obtener_moneda_base, momento_causal,
    proyectar_categorias, proyectar_presupuesto_categoria_en_mes, proyectar_presupuestos_en_mes,
    validar_categoria_gasto_para_presupuesto, validar_monto_presupuesto,
    validar_proyeccion_eventos, validar_umbral_aviso,
};
use serde::Serialize;

/// Calcula el mes calendario actual a partir del reloj inyectado.
fn mes_actual(reloj: &impl Reloj) -> MesPresupuesto {
    MesPresupuesto::desde_fecha(reloj.ahora().with_timezone(&Local).date_naive())
}

/// Lee los eventos actuales del repositorio convirtiendo fallos a `ErrorDominio`.
fn leer_eventos<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    repo.obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))
}

/// Valida el libro proyectado y persiste un nuevo evento de presupuesto.
fn guardar_evento_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    tipo: &str,
    datos: impl Serialize,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let mut eventos = leer_eventos(repo)?;
    let momento = momento_causal(reloj.ahora(), &eventos)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo ordenar el evento."))?;
    let datos_json = serde_json::to_string(&datos).map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo preparar el evento de presupuesto.",
        )
    })?;

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: tipo.to_string(),
        momento_registro: momento,
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json,
    };

    // Verifica toda la proyección antes de persistir para evitar un libro inválido.
    eventos.push(evento.clone());
    validar_proyeccion_eventos(&eventos)?;

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo guardar el presupuesto."))
}

/// Define un nuevo presupuesto mensual para una categoría de gasto activa.
#[allow(clippy::too_many_arguments)]
pub fn definir_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    monto_str: &str,
    moneda_str: &str,
    umbral_aviso: Option<u8>,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<PresupuestoMensual, ErrorDominio> {
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base = ejecutar_obtener_moneda_base(repo)?;
    let categorias = proyectar_categorias(&eventos)?;

    let categoria = validar_categoria_gasto_para_presupuesto(categoria_id, &categorias)?;
    let monto = validar_monto_presupuesto(monto_str, moneda_str, &moneda_base, &monedas)?;
    let umbral = validar_umbral_aviso(umbral_aviso)?;
    let mes = mes_actual(reloj);

    if proyectar_presupuesto_categoria_en_mes(&eventos, &categoria.id, mes)?.is_some() {
        return Err(ErrorDominio::nuevo(
            "presupuesto",
            "Ya existe un presupuesto activo para esta categoría; usa la opción de cambiar.",
        ));
    }

    let mes_vigencia = mes.como_texto();
    let datos = DatosPresupuestoDefinido {
        categoria_id: categoria.id.clone(),
        monto: monto.clone(),
        umbral_aviso: umbral,
        mes_vigencia: mes_vigencia.clone(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoDefinido",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )?;

    Ok(PresupuestoMensual {
        categoria_id: categoria.id,
        categoria_nombre: categoria.nombre,
        monto,
        umbral_aviso: umbral,
        vigente_desde: mes_vigencia,
    })
}

/// Cambia monto o umbral de un presupuesto vigente desde el mes actual.
#[allow(clippy::too_many_arguments)]
pub fn cambiar_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    monto_str: &str,
    moneda_str: &str,
    umbral_aviso: Option<u8>,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<PresupuestoMensual, ErrorDominio> {
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base = ejecutar_obtener_moneda_base(repo)?;
    let categorias = proyectar_categorias(&eventos)?;

    let categoria = validar_categoria_gasto_para_presupuesto(categoria_id, &categorias)?;
    let mes = mes_actual(reloj);
    let actual = proyectar_presupuesto_categoria_en_mes(&eventos, &categoria.id, mes)?
        .ok_or(ErrorPresupuesto::PresupuestoInexistente)?;

    // Conserva el umbral vigente cuando el usuario no envía uno nuevo.
    let umbral = match umbral_aviso {
        Some(valor) => validar_umbral_aviso(Some(valor))?,
        None => actual.umbral_aviso,
    };
    let monto = validar_monto_presupuesto(monto_str, moneda_str, &moneda_base, &monedas)?;

    let mes_vigencia = mes.como_texto();
    let datos = DatosPresupuestoCambiado {
        categoria_id: categoria.id.clone(),
        monto: monto.clone(),
        umbral_aviso: umbral,
        mes_vigencia: mes_vigencia.clone(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoCambiado",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )?;

    Ok(PresupuestoMensual {
        categoria_id: categoria.id,
        categoria_nombre: categoria.nombre,
        monto,
        umbral_aviso: umbral,
        vigente_desde: mes_vigencia,
    })
}

/// Quita la vigencia de un presupuesto desde el mes actual conservando su historial.
pub fn quitar_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Err(ErrorPresupuesto::CategoriaVacia.into());
    }

    let eventos = leer_eventos(repo)?;
    let mes = mes_actual(reloj);
    // Consulta solo vigencia activa para permitir quitar presupuestos de categorías archivadas.
    let actual = proyectar_presupuesto_categoria_en_mes(&eventos, id, mes)?
        .ok_or(ErrorPresupuesto::PresupuestoInexistente)?;

    let datos = DatosPresupuestoQuitado {
        categoria_id: actual.categoria_id,
        mes_vigencia: mes.como_texto(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoQuitado",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )
}

/// Lista los presupuestos activos para el mes indicado o el mes actual.
pub fn listar_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<PresupuestoMensual>, ErrorDominio> {
    let mes = match mes_opt {
        Some(texto) => MesPresupuesto::desde_str(texto)?,
        None => mes_actual(reloj),
    };
    let eventos = leer_eventos(repo)?;
    proyectar_presupuestos_en_mes(&eventos, mes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::{
        archivar_categoria_jerarquica, crear_categoria_jerarquica, eliminar_categoria_jerarquica,
    };
    use chrono::{DateTime, Utc};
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
        /// Crea el reloj a partir de una fecha RFC 3339.
        fn nuevo(rfc3339: &str) -> Self {
            Self {
                actual: DateTime::parse_from_rfc3339(rfc3339)
                    .unwrap()
                    .with_timezone(&Utc),
            }
        }

        /// Cambia la fecha actual del reloj para avanzar entre meses.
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

    /// Comprueba que el error tenga el campo esperado y un mensaje entendible.
    fn validar_error_claro(err: &ErrorDominio, campo_esperado: &str) {
        assert_eq!(err.campo, campo_esperado);
        assert!(!err.mensaje.trim().is_empty());
        let texto = err.mensaje.to_lowercase();
        for termino_tecnico in ["panic", "backtrace", "::", "serde", "sql"] {
            assert!(
                !texto.contains(termino_tecnico),
                "el mensaje contiene detalle técnico '{termino_tecnico}': {}",
                err.mensaje
            );
        }
    }

    #[test]
    fn definir_presupuesto_valido_en_raiz_y_subcategoria() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let raiz = crear_categoria_jerarquica(
            &mut repo,
            "Alimentación propia",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let sub = crear_categoria_jerarquica(
            &mut repo,
            "Supermercado",
            "gasto",
            Some(&raiz.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let p_raiz = definir_presupuesto(
            &mut repo,
            &raiz.id,
            "300",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(p_raiz.umbral_aviso, 80);
        assert_eq!(format!("{:.2}", p_raiz.monto.cantidad()), "300.00");
        assert_eq!(p_raiz.monto.moneda(), "USD");
        assert_eq!(p_raiz.vigente_desde, "2026-10");

        let p_sub = definir_presupuesto(
            &mut repo,
            &sub.id,
            "85.50",
            "USD",
            Some(75),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(p_sub.umbral_aviso, 75);
        assert_eq!(p_sub.monto.cantidad().to_string(), "85.50");

        let lista = listar_presupuestos_mes(&repo, None, &reloj).unwrap();
        assert_eq!(lista.len(), 2);
    }

    #[test]
    fn rechaza_entradas_invalidas_con_campo_y_mensaje_claro() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let gasto_activa = crear_categoria_jerarquica(
            &mut repo,
            "Transporte propio",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let gasto_archivada = crear_categoria_jerarquica(
            &mut repo,
            "Antigua",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        archivar_categoria_jerarquica(&mut repo, &gasto_archivada.id, "disp-1", &reloj, &ids)
            .unwrap();

        let ingreso = crear_categoria_jerarquica(
            &mut repo,
            "Consultoría",
            "ingreso",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        let sub_ingreso = crear_categoria_jerarquica(
            &mut repo,
            "Bonos extra",
            "ingreso",
            Some(&ingreso.id),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let err_cero = definir_presupuesto(
            &mut repo,
            &gasto_activa.id,
            "0",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_cero, "monto");

        let err_negativo = definir_presupuesto(
            &mut repo,
            &gasto_activa.id,
            "-25",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_negativo, "monto");

        let err_moneda = definir_presupuesto(
            &mut repo,
            &gasto_activa.id,
            "100",
            "EUR",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_moneda, "moneda");

        let err_umbral_0 = definir_presupuesto(
            &mut repo,
            &gasto_activa.id,
            "100",
            "USD",
            Some(0),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_umbral_0, "umbral");

        let err_umbral_100 = definir_presupuesto(
            &mut repo,
            &gasto_activa.id,
            "100",
            "USD",
            Some(100),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_umbral_100, "umbral");

        let err_ingreso = definir_presupuesto(
            &mut repo,
            &ingreso.id,
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_ingreso, "categoria");

        let err_sub_ingreso = definir_presupuesto(
            &mut repo,
            &sub_ingreso.id,
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_sub_ingreso, "categoria");

        let err_inexistente = definir_presupuesto(
            &mut repo,
            "cat-inexistente",
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_inexistente, "categoria");

        let err_archivada = definir_presupuesto(
            &mut repo,
            &gasto_archivada.id,
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_archivada, "categoria");
    }

    #[test]
    fn flujo_temporal_conserva_historial_al_cambiar_y_quitar() {
        let mut repo = RepoMemoria::default();
        let mut reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let categoria = crear_categoria_jerarquica(
            &mut repo,
            "Ocio propio",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        definir_presupuesto(
            &mut repo,
            &categoria.id,
            "120",
            "USD",
            Some(70),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let en_oct = listar_presupuestos_mes(&repo, Some("2026-10"), &reloj).unwrap();
        let en_nov = listar_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        assert_eq!(format!("{:.2}", en_oct[0].monto.cantidad()), "120.00");
        assert_eq!(format!("{:.2}", en_nov[0].monto.cantidad()), "120.00");

        // Avanza el reloj a diciembre para cambiar el límite sin tocar meses pasados.
        reloj.fijar("2026-12-15T12:00:00Z");
        let cambiado = cambiar_presupuesto(
            &mut repo,
            &categoria.id,
            "200",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(cambiado.umbral_aviso, 70);
        assert_eq!(cambiado.vigente_desde, "2026-12");

        let oct_tras_cambio = listar_presupuestos_mes(&repo, Some("2026-10"), &reloj).unwrap();
        let nov_tras_cambio = listar_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
        let dic_tras_cambio = listar_presupuestos_mes(&repo, Some("2026-12"), &reloj).unwrap();
        let ene_tras_cambio = listar_presupuestos_mes(&repo, Some("2027-01"), &reloj).unwrap();

        assert_eq!(
            format!("{:.2}", oct_tras_cambio[0].monto.cantidad()),
            "120.00"
        );
        assert_eq!(
            format!("{:.2}", nov_tras_cambio[0].monto.cantidad()),
            "120.00"
        );
        assert_eq!(
            format!("{:.2}", dic_tras_cambio[0].monto.cantidad()),
            "200.00"
        );
        assert_eq!(
            format!("{:.2}", ene_tras_cambio[0].monto.cantidad()),
            "200.00"
        );

        // Avanza a enero y retira la vigencia conservando diciembre intacto.
        reloj.fijar("2027-01-15T12:00:00Z");
        quitar_presupuesto(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap();

        let dic_tras_quitar = listar_presupuestos_mes(&repo, Some("2026-12"), &reloj).unwrap();
        let ene_tras_quitar = listar_presupuestos_mes(&repo, Some("2027-01"), &reloj).unwrap();
        let feb_tras_quitar = listar_presupuestos_mes(&repo, Some("2027-02"), &reloj).unwrap();

        assert_eq!(
            format!("{:.2}", dic_tras_quitar[0].monto.cantidad()),
            "200.00"
        );
        assert!(ene_tras_quitar.is_empty());
        assert!(feb_tras_quitar.is_empty());
    }

    #[test]
    fn reglas_de_unicidad_y_presupuesto_activo() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let categoria = crear_categoria_jerarquica(
            &mut repo,
            "Hogar propio",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let err_cambiar_sin_activo = cambiar_presupuesto(
            &mut repo,
            &categoria.id,
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_cambiar_sin_activo, "presupuesto");

        let err_quitar_sin_activo =
            quitar_presupuesto(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap_err();
        validar_error_claro(&err_quitar_sin_activo, "presupuesto");

        definir_presupuesto(
            &mut repo,
            &categoria.id,
            "100",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let err_duplicado = definir_presupuesto(
            &mut repo,
            &categoria.id,
            "150",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap_err();
        validar_error_claro(&err_duplicado, "presupuesto");

        // Archiva la categoría para confirmar que aún permite quitar su presupuesto vigente.
        archivar_categoria_jerarquica(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap();
        quitar_presupuesto(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap();

        let err_requitar =
            quitar_presupuesto(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap_err();
        validar_error_claro(&err_requitar, "presupuesto");
    }

    #[test]
    fn libro_de_eventos_es_inmutable_y_solo_crece() {
        let mut repo = RepoMemoria::default();
        let mut reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let categoria = crear_categoria_jerarquica(
            &mut repo,
            "Libros propios",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let antes_definir = repo.eventos.clone();
        definir_presupuesto(
            &mut repo,
            &categoria.id,
            "90",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(repo.eventos.len(), antes_definir.len() + 1);
        assert!(repo.eventos.starts_with(&antes_definir));

        reloj.fijar("2026-11-15T12:00:00Z");
        let antes_cambiar = repo.eventos.clone();
        cambiar_presupuesto(
            &mut repo,
            &categoria.id,
            "110",
            "USD",
            Some(85),
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(repo.eventos.len(), antes_cambiar.len() + 1);
        assert!(repo.eventos.starts_with(&antes_cambiar));

        reloj.fijar("2026-12-15T12:00:00Z");
        let antes_quitar = repo.eventos.clone();
        quitar_presupuesto(&mut repo, &categoria.id, "disp-1", &reloj, &ids).unwrap();
        assert_eq!(repo.eventos.len(), antes_quitar.len() + 1);
        assert!(repo.eventos.starts_with(&antes_quitar));
    }

    #[test]
    fn no_permite_eliminar_categoria_con_presupuesto() {
        let mut repo = RepoMemoria::default();
        let reloj = RelojEditable::nuevo("2026-10-15T12:00:00Z");
        let ids = IdsSecuenciales::default();

        let categoria = crear_categoria_jerarquica(
            &mut repo,
            "Mascotas",
            "gasto",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        definir_presupuesto(
            &mut repo,
            &categoria.id,
            "80",
            "USD",
            None,
            "disp-1",
            &reloj,
            &ids,
        )
        .unwrap();

        let err = eliminar_categoria_jerarquica(&mut repo, &categoria.id, "disp-1", &reloj, &ids)
            .unwrap_err();
        assert_eq!(err.campo, "categoria");
        assert_eq!(
            err.mensaje,
            "La categoría tiene movimientos o presupuesto; puedes archivarla."
        );
    }
}
