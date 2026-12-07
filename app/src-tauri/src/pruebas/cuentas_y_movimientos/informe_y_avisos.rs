//! Pruebas de integración con SQLite para informe jerárquico y avisos de presupuesto.

use crate::GeneradorUuid;
use crate::domain::{
    DatosGastoDeGrupoAplicado, DatosMovimientoRegistrado, EstadoPresupuesto, EventoLibro, Monto,
    RegistrarMovimiento, Reloj, RepositorioEventos, ResultadoAvancePresupuesto,
    TipoAvisoPresupuesto, TipoMovimiento, ejecutar_corregir_movimiento_con_puertos,
    ejecutar_crear_cuenta_con_puertos, id_derivado_evento_servidor, id_evento_gasto_grupo,
};
use crate::sqlite_repo::RepositorioSqlite;
use chrono::{DateTime, Duration, Utc};
use cuentas_claras_aplicacion::avisos_presupuesto::{
    ResultadoRegistroMovimiento, registrar_movimiento_con_avisos,
};
use cuentas_claras_aplicacion::categorias::{
    archivar_categoria_jerarquica, crear_categoria_jerarquica,
};
use cuentas_claras_aplicacion::informe_gastos::consultar_informe_gastos_por_categoria;
use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
use rust_decimal::Decimal;
use std::path::PathBuf;
use std::time::Instant;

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
        "cc-informe-avisos-{prefijo}-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Registra un gasto en SQLite devolviendo detalle y avisos de presupuesto.
fn registrar_gasto_con_avisos_sqlite(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    monto_str: &str,
    fecha_str: &str,
    categoria_str: &str,
    reloj: &impl Reloj,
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
            dispositivo_id: "disp-a",
        },
        reloj,
        &GeneradorUuid,
    )
    .unwrap()
}

/// Registra un ingreso en SQLite devolviendo detalle y avisos de presupuesto.
fn registrar_ingreso_sqlite(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    monto_str: &str,
    fecha_str: &str,
    categoria_str: &str,
    reloj: &impl Reloj,
) -> ResultadoRegistroMovimiento {
    registrar_movimiento_con_avisos(
        repo,
        RegistrarMovimiento {
            cuenta_id,
            tipo_str: "ingreso",
            monto_str,
            fecha_str,
            categoria_str,
            nota_opt: None,
            dispositivo_id: "disp-a",
        },
        reloj,
        &GeneradorUuid,
    )
    .unwrap()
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

/// Inserta un gasto directo con marca temporal estrictamente creciente para rendimiento.
fn insertar_gasto_rapido(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    categoria_id: &str,
    categoria_nombre: &str,
    fecha_str: &str,
    momento: DateTime<Utc>,
) {
    let datos = DatosMovimientoRegistrado {
        movimiento_id: uuid::Uuid::new_v4().to_string(),
        cuenta_id: cuenta_id.to_string(),
        tipo: TipoMovimiento::Gasto,
        monto: Monto::nuevo("10.00".parse::<Decimal>().unwrap(), "USD").unwrap(),
        fecha: fecha_str.to_string(),
        categoria: categoria_nombre.to_string(),
        categoria_id: Some(categoria_id.to_string()),
        nota: None,
    };
    let evento = EventoLibro {
        id: uuid::Uuid::new_v4().to_string(),
        tipo: "MovimientoRegistrado".to_string(),
        momento_registro: momento,
        dispositivo_origen: "disp-a".to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };
    repo.guardar_evento(&evento).unwrap();
}

#[test]
fn sqlite_avisos_presupuesto_por_cruce_y_contrato_json() {
    let dir = crear_directorio_temporal("avisos");
    let ruta_db = dir.join("avisos.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    let cta = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Efectivo",
        "efectivo",
        "USD",
        "1000",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Alimentación hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let res_1 = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta.id(),
        "85.00",
        "2026-11-05",
        &cat.id,
        &reloj,
    );
    assert_eq!(res_1.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_1.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::CercaDelLimite
    );
    assert_eq!(res_1.avisos_presupuesto[0].porcentaje_mostrado, 85);
    assert_eq!(res_1.avisos_presupuesto[0].monto_excedido, None);

    let json = serde_json::to_value(&res_1).unwrap();
    assert!(json.get("saldoActual").is_some());
    assert!(json.get("composicion").is_some());
    assert!(json.get("movimientos").is_some());
    assert_eq!(json["avisosPresupuesto"].as_array().unwrap().len(), 1);

    let res_2 = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta.id(),
        "10.00",
        "2026-11-06",
        &cat.id,
        &reloj,
    );
    assert!(res_2.avisos_presupuesto.is_empty());
    assert_eq!(res_2.detalle.movimientos.len(), 2);

    let res_3 = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta.id(),
        "20.00",
        "2026-11-07",
        &cat.id,
        &reloj,
    );
    assert_eq!(res_3.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_3.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::Excedido
    );
    assert_eq!(res_3.avisos_presupuesto[0].porcentaje_mostrado, 115);
    assert_eq!(
        res_3.avisos_presupuesto[0].monto_excedido,
        Some(Monto::nuevo("15.00".parse::<Decimal>().unwrap(), "USD").unwrap())
    );

    let res_4 = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta.id(),
        "5.00",
        "2026-11-08",
        &cat.id,
        &reloj,
    );
    assert!(res_4.avisos_presupuesto.is_empty());
    assert_eq!(res_4.detalle.movimientos.len(), 4);

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let detalle_reabierto =
        crate::domain::ejecutar_obtener_detalle_cuenta(&reabierto, cta.id()).unwrap();
    assert_eq!(detalle_reabierto.movimientos.len(), 4);

    drop(reabierto);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_gasto_en_moneda_sin_tasa_guarda_sin_avisos() {
    let dir = crear_directorio_temporal("sin-tasa");
    let ruta_db = dir.join("sin-tasa.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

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
    definir_presupuesto(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let res = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_eur.id(),
        "90.00",
        "2026-11-10",
        &cat.id,
        &reloj,
    );
    assert_eq!(res.detalle.movimientos.len(), 1);
    assert!(res.avisos_presupuesto.is_empty());

    let json = serde_json::to_value(&res).unwrap();
    assert_eq!(json["avisosPresupuesto"], serde_json::json!([]));

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let detalle_reabierto =
        crate::domain::ejecutar_obtener_detalle_cuenta(&reabierto, cta_eur.id()).unwrap();
    assert_eq!(detalle_reabierto.movimientos.len(), 1);

    drop(reabierto);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_informe_jerarquico_filtros_archivadas_ajustes_grupo_y_tasa_faltante() {
    let dir = crear_directorio_temporal("informe");
    let ruta_db = dir.join("informe.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let reloj = RelojPrueba::nuevo("2026-11-25T12:00:00Z");

    let cta_usd_1 = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Efectivo",
        "efectivo",
        "USD",
        "1000",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cta_usd_2 = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Banco",
        "banco",
        "USD",
        "1000",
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

    let cat_comida = crear_categoria_jerarquica(
        &mut repo,
        "Comida",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub_super = crear_categoria_jerarquica(
        &mut repo,
        "Supermercado",
        "gasto",
        Some(&cat_comida.id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub_rest = crear_categoria_jerarquica(
        &mut repo,
        "Restaurantes",
        "gasto",
        Some(&cat_comida.id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_archivada_con_gasto = crear_categoria_jerarquica(
        &mut repo,
        "Viaje pasado",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_archivada_vacia = crear_categoria_jerarquica(
        &mut repo,
        "Archivada vacía",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    definir_presupuesto(
        &mut repo,
        &cat_comida.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let mov_ajustado = registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_usd_1.id(),
        "20.00",
        "2026-11-05",
        &cat_comida.id,
        &reloj,
    );
    let mov_id = mov_ajustado.detalle.movimientos[0].id.clone();
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        cta_usd_1.id(),
        &mov_id,
        "30.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_usd_1.id(),
        "40.00",
        "2026-11-08",
        &sub_super.id,
        &reloj,
    );
    agregar_gasto_grupo_sqlite(
        &mut repo,
        DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-1"),
            cuenta_id: cta_usd_2.id().to_string(),
            evento_servidor_id: "srv-1".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Cena · Equipo".to_string(),
            fecha: "2026-11-10".to_string(),
            monto: Monto::nuevo("15.00".parse::<Decimal>().unwrap(), "USD").unwrap(),
            incluye_centimos_redondeo: false,
            categoria_id: Some(sub_rest.id.clone()),
            categoria: None,
        },
        &reloj,
    );

    registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_usd_1.id(),
        "12.00",
        "2026-11-12",
        &cat_archivada_con_gasto.id,
        &reloj,
    );
    archivar_categoria_jerarquica(
        &mut repo,
        &cat_archivada_con_gasto.id,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    archivar_categoria_jerarquica(
        &mut repo,
        &cat_archivada_vacia.id,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_usd_1.id(),
        "50.00",
        "2026-10-15",
        &cat_comida.id,
        &reloj,
    );
    registrar_ingreso_sqlite(
        &mut repo,
        cta_usd_1.id(),
        "500.00",
        "2026-11-01",
        "Salario",
        &reloj,
    );

    let informe_mes =
        consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();
    assert_eq!(informe_mes.desde, "2026-11-01");
    assert_eq!(informe_mes.hasta, "2026-11-30");
    assert!(informe_mes.presupuestos_aplicables);
    assert_eq!(informe_mes.cantidad_gastos, 4);
    assert_eq!(
        informe_mes.total_general_en_base,
        Some(Monto::nuevo("97.00".parse::<Decimal>().unwrap(), "USD").unwrap())
    );
    assert_eq!(informe_mes.categorias.len(), 2);
    assert_eq!(informe_mes.categorias[0].categoria_id, cat_comida.id);
    assert_eq!(informe_mes.categorias[0].subcategorias.len(), 2);
    assert!(matches!(
        informe_mes.categorias[0]
            .presupuesto
            .as_ref()
            .unwrap()
            .resultado,
        ResultadoAvancePresupuesto::Calculado {
            porcentaje_mostrado: 85,
            estado: EstadoPresupuesto::CercaDelLimite,
            ..
        }
    ));
    assert_eq!(
        informe_mes.categorias[1].categoria_id,
        cat_archivada_con_gasto.id
    );
    assert!(informe_mes.categorias[1].archivada);

    let informe_rango = consultar_informe_gastos_por_categoria(
        &repo,
        Some("2026-10-01"),
        Some("2026-11-30"),
        None,
        &reloj,
    )
    .unwrap();
    assert!(!informe_rango.presupuestos_aplicables);
    assert_eq!(informe_rango.cantidad_gastos, 5);
    assert_eq!(
        informe_rango.total_general_en_base,
        Some(Monto::nuevo("147.00".parse::<Decimal>().unwrap(), "USD").unwrap())
    );

    let informe_cuenta =
        consultar_informe_gastos_por_categoria(&repo, None, None, Some(cta_usd_2.id()), &reloj)
            .unwrap();
    assert!(!informe_cuenta.presupuestos_aplicables);
    assert_eq!(informe_cuenta.cuenta_nombre, Some("Banco".to_string()));
    assert_eq!(informe_cuenta.cantidad_gastos, 1);
    assert_eq!(
        informe_cuenta.total_general_en_base,
        Some(Monto::nuevo("15.00".parse::<Decimal>().unwrap(), "USD").unwrap())
    );

    registrar_gasto_con_avisos_sqlite(
        &mut repo,
        cta_eur.id(),
        "25.00",
        "2026-11-18",
        &cat_comida.id,
        &reloj,
    );
    let informe_sin_tasa =
        consultar_informe_gastos_por_categoria(&repo, None, None, None, &reloj).unwrap();
    let json_sin_tasa = serde_json::to_value(&informe_sin_tasa).unwrap();
    assert_eq!(json_sin_tasa["totalGeneralEnBase"], serde_json::Value::Null);
    assert_eq!(json_sin_tasa["tasasFaltantes"].as_array().unwrap().len(), 1);
    assert_eq!(
        json_sin_tasa["subtotalesGeneralesPorMoneda"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let informe_reabierto =
        consultar_informe_gastos_por_categoria(&reabierto, None, None, None, &reloj).unwrap();
    assert_eq!(informe_reabierto, informe_sin_tasa);

    drop(reabierto);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sqlite_informe_rendimiento_con_muchos_gastos() {
    let dir = crear_directorio_temporal("rendimiento");
    let ruta_db = dir.join("rendimiento.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let reloj_base = RelojPrueba::nuevo("2026-11-01T10:00:00Z");

    let cta = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Principal",
        "efectivo",
        "USD",
        "1000000",
        "disp-a",
        &reloj_base,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_1 = crear_categoria_jerarquica(
        &mut repo,
        "Comida",
        "gasto",
        None,
        "disp-a",
        &RelojPrueba::nuevo("2026-11-01T10:00:01Z"),
        &GeneradorUuid,
    )
    .unwrap();
    let cat_2 = crear_categoria_jerarquica(
        &mut repo,
        "Supermercado",
        "gasto",
        Some(&cat_1.id),
        "disp-a",
        &RelojPrueba::nuevo("2026-11-01T10:00:02Z"),
        &GeneradorUuid,
    )
    .unwrap();
    let cat_3 = crear_categoria_jerarquica(
        &mut repo,
        "Transporte propio",
        "gasto",
        None,
        "disp-a",
        &RelojPrueba::nuevo("2026-11-01T10:00:03Z"),
        &GeneradorUuid,
    )
    .unwrap();
    let categorias = [
        (&cat_1.id, "Comida"),
        (&cat_2.id, "Supermercado"),
        (&cat_3.id, "Transporte propio"),
    ];

    for i in 0..500_i64 {
        let (cat_id, cat_nombre) = categorias[(i as usize) % categorias.len()];
        let dia = (i % 28) + 1;
        let fecha = format!("2026-11-{dia:02}");
        let momento = reloj_base.ahora() + Duration::seconds(10 + i);
        insertar_gasto_rapido(&mut repo, cta.id(), cat_id, cat_nombre, &fecha, momento);
    }

    let reloj_consulta = RelojPrueba::nuevo("2026-11-28T20:00:00Z");
    let inicio = Instant::now();
    let informe = consultar_informe_gastos_por_categoria(
        &repo,
        Some("2026-11-01"),
        Some("2026-11-30"),
        None,
        &reloj_consulta,
    )
    .unwrap();
    let duracion = inicio.elapsed();

    assert_eq!(informe.cantidad_gastos, 500);
    assert_eq!(
        informe.total_general_en_base,
        Some(Monto::nuevo("5000.00".parse::<Decimal>().unwrap(), "USD").unwrap())
    );
    assert!(
        duracion < std::time::Duration::from_secs(1),
        "el informe tardó demasiado: {:?}",
        duracion
    );

    drop(repo);
    std::fs::remove_dir_all(&dir).unwrap();
}
