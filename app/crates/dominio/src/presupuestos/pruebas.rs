use super::*;
use crate::catalogo_monedas;

fn crear_categoria(
    id: &str,
    nombre: &str,
    tipo: TipoMovimiento,
    padre_id: Option<&str>,
    archivada: bool,
    eliminada: bool,
) -> CategoriaJerarquica {
    CategoriaJerarquica {
        id: id.to_string(),
        nombre: nombre.to_string(),
        tipo,
        padre_id: padre_id.map(str::to_string),
        archivada,
        eliminada,
        duplicada: false,
    }
}

#[test]
fn validar_monto_presupuesto_casos_validos_e_invalidos() {
    let monedas = catalogo_monedas();

    let ok_punto = validar_monto_presupuesto("150.50", "USD", "USD", &monedas).unwrap();
    assert_eq!(ok_punto.cantidad(), Decimal::new(15050, 2));
    assert_eq!(ok_punto.moneda(), "USD");

    let ok_coma = validar_monto_presupuesto("200,25", " usd ", "usd", &monedas).unwrap();
    assert_eq!(ok_coma.cantidad(), Decimal::new(20025, 2));
    assert_eq!(ok_coma.moneda(), "USD");

    assert_eq!(
        validar_monto_presupuesto("0", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoNoPositivo)
    );
    assert_eq!(
        validar_monto_presupuesto("-10", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoNoPositivo)
    );
    assert_eq!(
        validar_monto_presupuesto("", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoVacio)
    );
    assert_eq!(
        validar_monto_presupuesto("   ", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoVacio)
    );
    assert_eq!(
        validar_monto_presupuesto("abc", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoNoNumerico)
    );
    assert_eq!(
        validar_monto_presupuesto("10.123", "USD", "USD", &monedas),
        Err(ErrorPresupuesto::MontoExcesoDecimales {
            moneda: "USD".to_string(),
            max_decimales: 2,
        })
    );
}

#[test]
fn validar_monto_rechaza_moneda_distinta_a_base_o_inexistente() {
    let monedas = catalogo_monedas();

    assert_eq!(
        validar_monto_presupuesto("100", "EUR", "USD", &monedas),
        Err(ErrorPresupuesto::MonedaDistintaABase {
            moneda_base: "USD".to_string(),
        })
    );
    assert_eq!(
        validar_monto_presupuesto("100", "XYZ", "XYZ", &monedas),
        Err(ErrorPresupuesto::MonedaInexistente)
    );
}

#[test]
fn validar_umbral_aviso_cubre_limites_y_valor_por_defecto() {
    assert_eq!(validar_umbral_aviso(None), Ok(80));
    assert_eq!(validar_umbral_aviso(Some(1)), Ok(1));
    assert_eq!(validar_umbral_aviso(Some(99)), Ok(99));
    assert_eq!(
        validar_umbral_aviso(Some(0)),
        Err(ErrorPresupuesto::UmbralFueraDeRango)
    );
    assert_eq!(
        validar_umbral_aviso(Some(100)),
        Err(ErrorPresupuesto::UmbralFueraDeRango)
    );
}

#[test]
fn validar_categoria_gasto_rechaza_ingreso_padre_ingreso_archivada_e_inexistente() {
    let categorias = vec![
        crear_categoria(
            "cat-gasto",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
            false,
        ),
        crear_categoria(
            "cat-sub-gasto",
            "Supermercado",
            TipoMovimiento::Gasto,
            Some("cat-gasto"),
            false,
            false,
        ),
        crear_categoria(
            "cat-archivada",
            "Antigua",
            TipoMovimiento::Gasto,
            None,
            true,
            false,
        ),
        crear_categoria(
            "cat-eliminada",
            "Borrada",
            TipoMovimiento::Gasto,
            None,
            false,
            true,
        ),
        crear_categoria(
            "cat-ingreso",
            "Salario",
            TipoMovimiento::Ingreso,
            None,
            false,
            false,
        ),
        crear_categoria(
            "cat-sub-de-ingreso",
            "Bono",
            TipoMovimiento::Gasto,
            Some("cat-ingreso"),
            false,
            false,
        ),
        crear_categoria(
            "cat-sub-padre-archivado",
            "Hija",
            TipoMovimiento::Gasto,
            Some("cat-archivada"),
            false,
            false,
        ),
    ];

    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-gasto", &categorias)
            .unwrap()
            .id,
        "cat-gasto"
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-sub-gasto", &categorias)
            .unwrap()
            .id,
        "cat-sub-gasto"
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("   ", &categorias),
        Err(ErrorPresupuesto::CategoriaVacia)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("no-existe", &categorias),
        Err(ErrorPresupuesto::CategoriaInexistente)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-archivada", &categorias),
        Err(ErrorPresupuesto::CategoriaInactiva)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-eliminada", &categorias),
        Err(ErrorPresupuesto::CategoriaInactiva)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-ingreso", &categorias),
        Err(ErrorPresupuesto::CategoriaDeIngreso)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-sub-de-ingreso", &categorias),
        Err(ErrorPresupuesto::CategoriaDeIngreso)
    );
    assert_eq!(
        validar_categoria_gasto_para_presupuesto("cat-sub-padre-archivado", &categorias),
        Err(ErrorPresupuesto::CategoriaInactiva)
    );
}

#[test]
fn mes_presupuesto_valida_formato_fecha_y_orden() {
    let enero = MesPresupuesto::desde_str("2026-01").unwrap();
    let diciembre = MesPresupuesto::desde_str(" 2026-12 ").unwrap();
    assert_eq!(enero.como_texto(), "2026-01");
    assert_eq!(diciembre.como_texto(), "2026-12");
    assert!(enero < diciembre);

    let desde_fecha =
        MesPresupuesto::desde_fecha(NaiveDate::from_ymd_opt(2026, 5, 19).unwrap());
    assert_eq!(desde_fecha.como_texto(), "2026-05");

    for invalido in [
        "",
        "2026-00",
        "2026-13",
        "2026-5",
        "26-05",
        "2026-05-01",
        "abcd-05",
        "0000-01",
        "2026/05",
    ] {
        assert_eq!(
            MesPresupuesto::desde_str(invalido),
            Err(ErrorPresupuesto::MesInvalido),
            "debió fallar para {invalido}"
        );
    }
}

#[test]
fn error_presupuesto_se_convierte_en_error_dominio_con_campo_exacto() {
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::CategoriaInexistente).campo,
        "categoria"
    );
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::MontoNoPositivo).campo,
        "monto"
    );
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::MonedaDistintaABase {
            moneda_base: "USD".to_string(),
        })
        .campo,
        "moneda"
    );
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::UmbralFueraDeRango).campo,
        "umbral"
    );
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::MesInvalido).campo,
        "mes"
    );
    assert_eq!(
        ErrorDominio::from(ErrorPresupuesto::PresupuestoYaExiste).campo,
        "presupuesto"
    );
}

#[test]
fn eventos_presupuesto_conservan_campo_categoria_id_en_json() {
    let monto = Monto::nuevo(Decimal::new(5000, 2), "USD").unwrap();

    let definido = serde_json::to_string(&DatosPresupuestoDefinido {
        categoria_id: "cat-1".to_string(),
        monto: monto.clone(),
        umbral_aviso: 80,
        mes_vigencia: "2026-05".to_string(),
    })
    .unwrap();
    assert!(definido.contains("\"categoria_id\":\"cat-1\""));

    let cambiado = serde_json::to_string(&DatosPresupuestoCambiado {
        categoria_id: "cat-1".to_string(),
        monto,
        umbral_aviso: 90,
        mes_vigencia: "2026-06".to_string(),
    })
    .unwrap();
    assert!(cambiado.contains("\"categoria_id\":\"cat-1\""));

    let quitado = serde_json::to_string(&DatosPresupuestoQuitado {
        categoria_id: "cat-1".to_string(),
        mes_vigencia: "2026-07".to_string(),
    })
    .unwrap();
    assert!(quitado.contains("\"categoria_id\":\"cat-1\""));
}

fn crear_evento_prueba(
    id: &str,
    segundo: i64,
    tipo: &str,
    datos: impl Serialize,
) -> EventoLibro {
    let base = chrono::DateTime::parse_from_rfc3339("2026-01-01T12:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    EventoLibro {
        id: id.to_string(),
        tipo: tipo.to_string(),
        momento_registro: base + chrono::Duration::seconds(segundo),
        dispositivo_origen: "disp-test".to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    }
}

fn evento_crear_categoria(id: &str, segundo: i64, cat_id: &str, nombre: &str) -> EventoLibro {
    crear_evento_prueba(
        id,
        segundo,
        "CategoriaJerarquicaCreada",
        crate::CategoriaCreadaV2 {
            categoria_id: cat_id.to_string(),
            nombre: nombre.to_string(),
            tipo: TipoMovimiento::Gasto,
            padre_id: None,
        },
    )
}

#[test]
fn proyeccion_respeta_vigencia_mensual_y_repeticion_automatica() {
    let eventos = vec![
        evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
        crear_evento_prueba(
            "ev-2",
            2,
            "PresupuestoDefinido",
            DatosPresupuestoDefinido {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(25000, 2), "USD").unwrap(),
                umbral_aviso: 80,
                mes_vigencia: "2026-05".to_string(),
            },
        ),
    ];

    let abril = MesPresupuesto::desde_str("2026-04").unwrap();
    let mayo = MesPresupuesto::desde_str("2026-05").unwrap();
    let junio = MesPresupuesto::desde_str("2026-06").unwrap();
    let diciembre = MesPresupuesto::desde_str("2026-12").unwrap();

    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", abril).unwrap(),
        None
    );
    assert!(
        proyectar_presupuestos_en_mes(&eventos, abril)
            .unwrap()
            .is_empty()
    );

    let esperado = PresupuestoMensual {
        categoria_id: "cat-comida".to_string(),
        categoria_nombre: "Comida".to_string(),
        monto: Monto::nuevo(Decimal::new(25000, 2), "USD").unwrap(),
        umbral_aviso: 80,
        vigente_desde: "2026-05".to_string(),
    };

    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", mayo).unwrap(),
        Some(esperado.clone())
    );
    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", junio).unwrap(),
        Some(esperado.clone())
    );
    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", diciembre).unwrap(),
        Some(esperado.clone())
    );
    assert_eq!(
        proyectar_presupuestos_en_mes(&eventos, diciembre).unwrap(),
        vec![esperado]
    );
}

#[test]
fn proyeccion_conserva_historial_al_cambiar_o_quitar_en_mes_posterior() {
    let eventos = vec![
        evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
        crear_evento_prueba(
            "ev-2",
            2,
            "PresupuestoDefinido",
            DatosPresupuestoDefinido {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(20000, 2), "USD").unwrap(),
                umbral_aviso: 75,
                mes_vigencia: "2026-05".to_string(),
            },
        ),
        crear_evento_prueba(
            "ev-3",
            3,
            "PresupuestoCambiado",
            DatosPresupuestoCambiado {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(35000, 2), "USD").unwrap(),
                umbral_aviso: 90,
                mes_vigencia: "2026-07".to_string(),
            },
        ),
        crear_evento_prueba(
            "ev-4",
            4,
            "PresupuestoQuitado",
            DatosPresupuestoQuitado {
                categoria_id: "cat-comida".to_string(),
                mes_vigencia: "2026-09".to_string(),
            },
        ),
    ];

    let junio = MesPresupuesto::desde_str("2026-06").unwrap();
    let agosto = MesPresupuesto::desde_str("2026-08").unwrap();
    let septiembre = MesPresupuesto::desde_str("2026-09").unwrap();
    let octubre = MesPresupuesto::desde_str("2026-10").unwrap();

    let en_junio = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", junio)
        .unwrap()
        .unwrap();
    assert_eq!(en_junio.monto.cantidad(), Decimal::new(20000, 2));
    assert_eq!(en_junio.umbral_aviso, 75);
    assert_eq!(en_junio.vigente_desde, "2026-05");

    let en_agosto = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", agosto)
        .unwrap()
        .unwrap();
    assert_eq!(en_agosto.monto.cantidad(), Decimal::new(35000, 2));
    assert_eq!(en_agosto.umbral_aviso, 90);
    assert_eq!(en_agosto.vigente_desde, "2026-07");

    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", septiembre).unwrap(),
        None
    );
    assert_eq!(
        proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", octubre).unwrap(),
        None
    );
    assert!(
        proyectar_presupuestos_en_mes(&eventos, octubre)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn proyeccion_usa_nombre_actual_de_categoria_renombrada_y_sobrescribe_mismo_mes() {
    let eventos = vec![
        evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
        crear_evento_prueba(
            "ev-2",
            2,
            "PresupuestoDefinido",
            DatosPresupuestoDefinido {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(10000, 2), "USD").unwrap(),
                umbral_aviso: 80,
                mes_vigencia: "2026-05".to_string(),
            },
        ),
        crear_evento_prueba(
            "ev-3",
            3,
            "PresupuestoCambiado",
            DatosPresupuestoCambiado {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(15000, 2), "USD").unwrap(),
                umbral_aviso: 85,
                mes_vigencia: "2026-05".to_string(),
            },
        ),
        crear_evento_prueba(
            "ev-4",
            4,
            "CategoriaRenombrada",
            crate::CategoriaRenombrada {
                categoria_id: "cat-comida".to_string(),
                nombre: "Alimentación diaria".to_string(),
            },
        ),
    ];

    let mayo = MesPresupuesto::desde_str("2026-05").unwrap();
    let proyectado = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", mayo)
        .unwrap()
        .unwrap();

    assert_eq!(proyectado.categoria_nombre, "Alimentación diaria");
    assert_eq!(proyectado.monto.cantidad(), Decimal::new(15000, 2));
    assert_eq!(proyectado.umbral_aviso, 85);
}

#[test]
fn proyectar_libro_mantiene_consistencia_tras_cambio_de_moneda_base() {
    let ev_definido = crear_evento_prueba(
        "ev-2",
        2,
        "PresupuestoDefinido",
        DatosPresupuestoDefinido {
            categoria_id: "cat-comida".to_string(),
            monto: Monto::nuevo(Decimal::new(20000, 2), "USD").unwrap(),
            umbral_aviso: 80,
            mes_vigencia: "2026-05".to_string(),
        },
    );
    let ev_cambio_base = crear_evento_prueba(
        "ev-3",
        3,
        "MonedaBaseCambiada",
        crate::DatosMonedaBaseCambiada {
            codigo: "EUR".to_string(),
        },
    );
    let ev_cambiado_eur = crear_evento_prueba(
        "ev-4",
        4,
        "PresupuestoCambiado",
        DatosPresupuestoCambiado {
            categoria_id: "cat-comida".to_string(),
            monto: Monto::nuevo(Decimal::new(18000, 2), "EUR").unwrap(),
            umbral_aviso: 85,
            mes_vigencia: "2026-06".to_string(),
        },
    );
    let ev_quitado = crear_evento_prueba(
        "ev-5",
        5,
        "PresupuestoQuitado",
        DatosPresupuestoQuitado {
            categoria_id: "cat-comida".to_string(),
            mes_vigencia: "2026-07".to_string(),
        },
    );

    assert!(crate::datos_evento_validos(
        &ev_definido.tipo,
        &ev_definido.datos_json
    ));
    assert!(crate::datos_evento_validos(
        &ev_cambiado_eur.tipo,
        &ev_cambiado_eur.datos_json
    ));
    assert!(crate::datos_evento_validos(
        &ev_quitado.tipo,
        &ev_quitado.datos_json
    ));

    let eventos_validos = vec![
        evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
        ev_definido.clone(),
        ev_cambio_base.clone(),
        ev_cambiado_eur,
        ev_quitado,
        crear_evento_prueba(
            "ev-6",
            6,
            "CategoriaArchivada",
            crate::CategoriaModificada {
                categoria_id: "cat-comida".to_string(),
            },
        ),
    ];

    assert!(crate::validar_proyeccion_eventos(&eventos_validos).is_ok());

    let eventos_moneda_vieja_despues = vec![
        evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
        ev_definido,
        ev_cambio_base,
        crear_evento_prueba(
            "ev-4",
            4,
            "PresupuestoCambiado",
            DatosPresupuestoCambiado {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(18000, 2), "USD").unwrap(),
                umbral_aviso: 85,
                mes_vigencia: "2026-06".to_string(),
            },
        ),
    ];

    assert!(crate::validar_proyeccion_eventos(&eventos_moneda_vieja_despues).is_err());
}
