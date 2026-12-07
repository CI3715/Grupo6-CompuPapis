//! Pruebas de integración de gasto mensual y avance presupuestario con SQLite.

use crate::GeneradorUuid;
use crate::diagnostico_libro::diagnosticar;
use crate::domain::{
    DatosGastoDeGrupoAplicado, DatosMovimientoRegistrado, EstadoPresupuesto, EventoLibro, Monto,
    RegistrarMovimiento, Reloj, RepositorioEventos, ResultadoAvancePresupuesto, TipoMovimiento,
    ejecutar_corregir_movimiento_con_puertos, ejecutar_crear_cuenta_con_puertos,
    ejecutar_registrar_movimiento_con_puertos, id_categoria_historica, id_derivado_evento_servidor,
    id_evento_gasto_grupo,
};
use crate::respaldo::{ParametrosKdf, exportar_bytes, importar_bytes};
use crate::sqlite_repo::RepositorioSqlite;
use chrono::{DateTime, Utc};
use cuentas_claras_aplicacion::categorias::crear_categoria_jerarquica;
use cuentas_claras_aplicacion::gasto_mensual::{
    consultar_avance_presupuestos_mes, consultar_gasto_mensual_categoria,
};
use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
use cuentas_claras_aplicacion::tasas_monedas::{
    ejecutar_cambiar_moneda_base, ejecutar_registrar_tasa,
};
use rust_decimal::Decimal;
use std::path::PathBuf;

/// Reloj fijo en pruebas para simular consultas en fechas deterministas.
struct RelojPrueba {
    actual: DateTime<Utc>,
}

impl RelojPrueba {
    /// Crea un reloj fijo desde una marca temporal RFC 3339.
    fn nuevo(rfc3339: &str) -> Self {
        Self {
            actual: DateTime::parse_from_rfc3339(rfc3339)
                .unwrap()
                .with_timezone(&Utc),
        }
    }
}

impl Reloj for RelojPrueba {
    fn ahora(&self) -> DateTime<Utc> {
        self.actual
    }
}

/// Crea y devuelve una carpeta temporal única para una prueba.
fn crear_directorio_temporal(prefijo: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cc-gasto-mensual-{prefijo}-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Registra un gasto personal en SQLite y devuelve su identificador.
fn registrar_gasto_sqlite(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    monto_str: &str,
    fecha_str: &str,
    categoria_str: &str,
    reloj: &impl Reloj,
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
            dispositivo_id: "disp-a",
        },
        reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let eventos = repo.obtener_eventos().unwrap();
    let movimiento = eventos
        .iter()
        .rev()
        .find(|e| e.tipo == "MovimientoRegistrado")
        .unwrap();
    let datos: DatosMovimientoRegistrado = serde_json::from_str(&movimiento.datos_json).unwrap();
    datos.movimiento_id
}

/// Guarda un evento de gasto de grupo en el libro SQLite.
fn agregar_gasto_grupo_sqlite(
    repo: &mut RepositorioSqlite,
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
fn sqlite_flujo_completo_valoracion_correccion_gasto_grupo_y_avance() {
    let dir = crear_directorio_temporal("flujo");
    let ruta_db = dir.join("flujo.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-a", &reloj, &GeneradorUuid).unwrap();
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "887.00",
        "2026-11-01",
        "BCV",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "1000",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cta_ves = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Bolívares",
        "efectivo",
        "VES",
        "50000",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let padre = crear_categoria_jerarquica(
        &mut repo,
        "Alimentación hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub = crear_categoria_jerarquica(
        &mut repo,
        "Supermercado",
        "gasto",
        Some(&padre.id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    definir_presupuesto(
        &mut repo,
        &padre.id,
        "40000.00",
        "VES",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    registrar_gasto_sqlite(
        &mut repo,
        cta_usd.id(),
        "30.00",
        "2026-11-10",
        &padre.id,
        &reloj,
    );
    let mov_ves = registrar_gasto_sqlite(
        &mut repo,
        cta_ves.id(),
        "5000.00",
        "2026-11-12",
        &sub.id,
        &reloj,
    );
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        cta_ves.id(),
        &mov_ves,
        "8000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    agregar_gasto_grupo_sqlite(
        &mut repo,
        DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-1"),
            cuenta_id: cta_ves.id().to_string(),
            evento_servidor_id: "srv-1".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Casa · Compras".to_string(),
            fecha: "2026-11-14".to_string(),
            monto: Monto::nuevo("2000.00".parse::<Decimal>().unwrap(), "VES").unwrap(),
            incluye_centimos_redondeo: false,
            categoria_id: Some(sub.id.clone()),
            categoria: None,
        },
        &reloj,
    );

    let resumen =
        consultar_gasto_mensual_categoria(&repo, &padre.id, Some("2026-11"), &reloj).unwrap();
    assert_eq!(resumen.cantidad_gastos, 3);
    assert!(resumen.tasas_faltantes.is_empty());
    assert_eq!(
        resumen
            .total_en_base
            .as_ref()
            .unwrap()
            .cantidad()
            .to_string(),
        "36610.00"
    );

    let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
    assert_eq!(avances.len(), 1);
    assert!(matches!(
        &avances[0].resultado,
        ResultadoAvancePresupuesto::Calculado {
            porcentaje_mostrado: 92,
            estado: EstadoPresupuesto::CercaDelLimite,
            monto_excedido: None,
            ..
        }
    ));

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let resumen_reabierto =
        consultar_gasto_mensual_categoria(&reabierto, &padre.id, Some("2026-11"), &reloj).unwrap();
    assert_eq!(resumen_reabierto, resumen);

    drop(reabierto);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_nueva_tasa_posterior_no_altera_gasto_historico() {
    let dir = crear_directorio_temporal("inmutabilidad");
    let ruta_db = dir.join("inmutabilidad.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-a", &reloj, &GeneradorUuid).unwrap();
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "887.00",
        "2026-11-01",
        "BCV",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "500",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Viajes",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    registrar_gasto_sqlite(
        &mut repo,
        cta_usd.id(),
        "30.00",
        "2026-11-10",
        &cat.id,
        &reloj,
    );
    let antes = consultar_gasto_mensual_categoria(&repo, &cat.id, Some("2026-11"), &reloj).unwrap();
    assert_eq!(
        antes.total_en_base.as_ref().unwrap().cantidad().to_string(),
        "26610.00"
    );

    // Registra una tasa posterior al gasto y verifica que no cambie el pasado.
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "900.00",
        "2026-11-20",
        "BCV",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let despues =
        consultar_gasto_mensual_categoria(&repo, &cat.id, Some("2026-11"), &reloj).unwrap();
    assert_eq!(
        despues
            .total_en_base
            .as_ref()
            .unwrap()
            .cantidad()
            .to_string(),
        "26610.00"
    );

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let tras_reabrir =
        consultar_gasto_mensual_categoria(&reabierto, &cat.id, Some("2026-11"), &reloj).unwrap();
    assert_eq!(
        tras_reabrir
            .total_en_base
            .as_ref()
            .unwrap()
            .cantidad()
            .to_string(),
        "26610.00"
    );

    drop(reabierto);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_exportacion_importacion_ndjson_y_diagnostico_con_gastos_de_grupo() {
    let dir = crear_directorio_temporal("ndjson");
    let mut origen = RepositorioSqlite::inicializar(dir.join("origen.sqlite")).unwrap();
    let mut destino = RepositorioSqlite::inicializar(dir.join("destino.sqlite")).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut origen,
        "Efectivo",
        "efectivo",
        "USD",
        "500",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_viajes = crear_categoria_jerarquica(
        &mut origen,
        "Viajes",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub_hotel = crear_categoria_jerarquica(
        &mut origen,
        "Hotel",
        "gasto",
        Some(&cat_viajes.id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    agregar_gasto_grupo_sqlite(
        &mut origen,
        DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-con"),
            cuenta_id: cta_usd.id().to_string(),
            evento_servidor_id: "srv-con".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Viaje · Hotel".to_string(),
            fecha: "2026-11-10".to_string(),
            monto: Monto::nuevo("60.00".parse::<Decimal>().unwrap(), "USD").unwrap(),
            incluye_centimos_redondeo: false,
            categoria_id: Some(sub_hotel.id.clone()),
            categoria: None,
        },
        &reloj,
    );
    agregar_gasto_grupo_sqlite(
        &mut origen,
        DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-sin"),
            cuenta_id: cta_usd.id().to_string(),
            evento_servidor_id: "srv-sin".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-2".to_string(),
            concepto: "Cena · Taxi".to_string(),
            fecha: "2026-11-12".to_string(),
            monto: Monto::nuevo("25.00".parse::<Decimal>().unwrap(), "USD").unwrap(),
            incluye_centimos_redondeo: false,
            categoria_id: None,
            categoria: None,
        },
        &reloj,
    );

    let eventos_origen = origen.obtener_eventos().unwrap();
    let diag_origen = diagnosticar(&eventos_origen);
    assert!(diag_origen.compatible);
    assert!(diag_origen.primer_evento_incompatible.is_none());

    let (bytes_ndjson, cantidad, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    assert_eq!(cantidad, eventos_origen.len());

    let imp_1 = importar_bytes(&mut destino, &bytes_ndjson, None).unwrap();
    let imp_2 = importar_bytes(&mut destino, &bytes_ndjson, None).unwrap();
    assert_eq!(imp_1.nuevos, eventos_origen.len());
    assert!(imp_1.rechazados.is_empty());
    assert_eq!(imp_2.nuevos, 0);
    assert_eq!(imp_2.ya_existian, eventos_origen.len());

    let diag_destino = diagnosticar(&destino.obtener_eventos().unwrap());
    assert!(diag_destino.compatible);
    assert!(diag_destino.primer_evento_incompatible.is_none());

    let cat_otros = id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto);
    for cat_id in [&sub_hotel.id, &cat_otros] {
        let en_origen =
            consultar_gasto_mensual_categoria(&origen, cat_id, Some("2026-11"), &reloj).unwrap();
        let en_destino =
            consultar_gasto_mensual_categoria(&destino, cat_id, Some("2026-11"), &reloj).unwrap();
        assert_eq!(en_destino, en_origen);
    }

    drop(origen);
    drop(destino);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_contrato_json_avance_presupuesto_pendiente_y_excedido() {
    let dir = crear_directorio_temporal("contrato-json");
    let ruta_db = dir.join("contrato.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "100000",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cta_eur = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Euros",
        "efectivo",
        "EUR",
        "500",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let cat_pendiente = crear_categoria_jerarquica(
        &mut repo,
        "Importados",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_excedida = crear_categoria_jerarquica(
        &mut repo,
        "Hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    definir_presupuesto(
        &mut repo,
        &cat_pendiente.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut repo,
        &cat_excedida.id,
        "60000.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Registra un gasto sin tasa y otro que excede el presupuesto por 0.01.
    registrar_gasto_sqlite(
        &mut repo,
        cta_eur.id(),
        "40.00",
        "2026-11-08",
        &cat_pendiente.id,
        &reloj,
    );
    registrar_gasto_sqlite(
        &mut repo,
        cta_usd.id(),
        "60000.01",
        "2026-11-10",
        &cat_excedida.id,
        &reloj,
    );

    let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
    let json = serde_json::to_value(&avances).unwrap();
    let lista = json.as_array().unwrap();
    assert_eq!(lista.len(), 2);

    let mut visto_pendiente = false;
    let mut visto_excedido = false;

    for item in lista {
        let cat_id = item["presupuesto"]["categoriaId"].as_str().unwrap();
        let resultado = &item["resultado"];

        if cat_id == cat_pendiente.id {
            visto_pendiente = true;
            assert_eq!(resultado["tipo"], "pendiente_por_tasas_faltantes");
            assert!(resultado.get("porcentajeMostrado").is_none());
            assert!(resultado.get("estado").is_none());
            assert!(resultado.get("montoExcedido").is_none());
            assert!(resultado.get("tasasFaltantes").is_some());
            assert!(resultado.get("subtotalesPorMoneda").is_some());
        } else if cat_id == cat_excedida.id {
            visto_excedido = true;
            assert_eq!(resultado["tipo"], "calculado");
            assert_eq!(resultado["porcentajeMostrado"], 100);
            assert_eq!(resultado["estado"], "excedido");
            assert_eq!(resultado["montoExcedido"]["cantidad"], "0.01");
        }
    }

    assert!(visto_pendiente);
    assert!(visto_excedido);

    drop(repo);
    std::fs::remove_dir_all(&dir).unwrap();
}
