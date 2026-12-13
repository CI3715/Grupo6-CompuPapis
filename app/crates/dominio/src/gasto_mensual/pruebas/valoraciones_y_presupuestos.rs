use super::super::*;

fn categoria_prueba(
    id: &str,
    nombre: &str,
    tipo: TipoMovimiento,
    padre_id: Option<&str>,
    archivada: bool,
) -> CategoriaJerarquica {
    CategoriaJerarquica {
        id: id.to_string(),
        nombre: nombre.to_string(),
        tipo,
        padre_id: padre_id.map(str::to_string),
        archivada,
        eliminada: false,
        duplicada: false,
    }
}

fn gasto_prueba(
    mov_id: &str,
    fecha: (i32, u32, u32),
    categoria_id: &str,
    monto: &str,
) -> GastoVigenteLibro {
    GastoVigenteLibro {
        movimiento_id: mov_id.to_string(),
        cuenta_id: "cta-1".to_string(),
        fecha: NaiveDate::from_ymd_opt(fecha.0, fecha.1, fecha.2).unwrap(),
        categoria_id: categoria_id.to_string(),
        moneda: "USD".to_string(),
        monto_vigente: monto.parse().unwrap(),
        es_gasto_de_grupo: false,
    }
}

fn catalogo_categorias_prueba() -> Vec<CategoriaJerarquica> {
    vec![
        categoria_prueba(
            "cat-comida",
            "Alimentación",
            TipoMovimiento::Gasto,
            None,
            false,
        ),
        categoria_prueba(
            "sub-super",
            "Supermercado",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            false,
        ),
        categoria_prueba(
            "sub-rest",
            "Restaurantes",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            true,
        ),
        categoria_prueba(
            "cat-transporte",
            "Transporte",
            TipoMovimiento::Gasto,
            None,
            false,
        ),
        categoria_prueba("cat-ing", "Salario", TipoMovimiento::Ingreso, None, false),
        categoria_prueba(
            "sub-ing",
            "Bono",
            TipoMovimiento::Ingreso,
            Some("cat-ing"),
            false,
        ),
    ]
}

#[test]
fn padre_suma_gastos_propios_y_de_subcategorias_incluso_archivadas() {
    let categorias = catalogo_categorias_prueba();
    let (cat, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();
    assert_eq!(cat.id, "cat-comida");
    assert!(ids.contains("cat-comida"));
    assert!(ids.contains("sub-super"));
    assert!(ids.contains("sub-rest"));
    assert!(!ids.contains("cat-transporte"));

    let gastos = vec![
        gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
        gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
        gasto_prueba("m-arch", (2026, 3, 12), "sub-rest", "15.00"),
        gasto_prueba("m-otra", (2026, 3, 14), "cat-transporte", "99.00"),
    ];

    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
    assert_eq!(filtrados.len(), 3);
    assert_eq!(filtrados[0].movimiento_id, "m-padre");
    assert_eq!(filtrados[1].movimiento_id, "m-sub");
    assert_eq!(filtrados[2].movimiento_id, "m-arch");
}

#[test]
fn subcategoria_suma_unicamente_sus_propios_gastos() {
    let categorias = catalogo_categorias_prueba();
    let (cat, ids) = ids_categoria_con_subcategorias("sub-super", &categorias).unwrap();
    assert_eq!(cat.id, "sub-super");
    assert_eq!(ids.len(), 1);
    assert!(ids.contains("sub-super"));

    let gastos = vec![
        gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
        gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
        gasto_prueba("m-hermana", (2026, 3, 12), "sub-rest", "15.00"),
    ];

    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
    assert_eq!(filtrados.len(), 1);
    assert_eq!(filtrados[0].movimiento_id, "m-sub");
}

#[test]
fn filtra_bordes_del_mes_calendario_y_excluye_monto_cero() {
    let categorias = catalogo_categorias_prueba();
    let (_, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();

    let gastos = vec![
        gasto_prueba("m-mes-ant", (2026, 2, 28), "cat-comida", "10.00"),
        gasto_prueba("m-dia-1", (2026, 3, 1), "cat-comida", "25.00"),
        gasto_prueba("m-anulado", (2026, 3, 15), "sub-super", "0.00"),
        gasto_prueba("m-ultimo", (2026, 3, 31), "sub-super", "40.00"),
        gasto_prueba("m-mes-sig", (2026, 4, 1), "cat-comida", "50.00"),
    ];

    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
    assert_eq!(filtrados.len(), 2);
    assert_eq!(filtrados[0].movimiento_id, "m-dia-1");
    assert_eq!(filtrados[1].movimiento_id, "m-ultimo");
}

#[test]
fn rechaza_categorias_vacias_inexistentes_y_de_ingreso_y_convierte_a_error_dominio() {
    let categorias = catalogo_categorias_prueba();

    assert_eq!(
        ids_categoria_con_subcategorias("   ", &categorias),
        Err(ErrorGastoMensual::CategoriaVacia)
    );
    assert_eq!(
        ids_categoria_con_subcategorias("no-existe", &categorias),
        Err(ErrorGastoMensual::CategoriaInexistente)
    );
    assert_eq!(
        ids_categoria_con_subcategorias("cat-ing", &categorias),
        Err(ErrorGastoMensual::CategoriaDeIngreso)
    );
    assert_eq!(
        ids_categoria_con_subcategorias("sub-ing", &categorias),
        Err(ErrorGastoMensual::CategoriaDeIngreso)
    );

    let err_cat: ErrorDominio = ErrorGastoMensual::CategoriaDeIngreso.into();
    assert_eq!(err_cat.campo, "categoria");

    let err_mes: ErrorDominio = ErrorGastoMensual::MesInvalido.into();
    assert_eq!(err_mes.campo, "mes");

    let err_tasa: ErrorDominio = ErrorGastoMensual::TasaFaltante {
        origen: "EUR".to_string(),
        destino: "USD".to_string(),
        fecha: "2026-03-10".to_string(),
    }
    .into();
    assert_eq!(err_tasa.campo, "tasa");

    let err_monto: ErrorDominio = ErrorGastoMensual::DesbordamientoDecimal.into();
    assert_eq!(err_monto.campo, "monto");
}

fn moneda_prueba(codigo: &str, nombre: &str, simbolo: &str, decimales: u32) -> Moneda {
    Moneda {
        codigo: codigo.to_string(),
        nombre: nombre.to_string(),
        simbolo: simbolo.to_string(),
        decimales,
    }
}

fn tasa_prueba(id: &str, origen: &str, destino: &str, valor: &str, fecha: &str) -> TasaCambio {
    TasaCambio {
        id: id.to_string(),
        origen: origen.to_string(),
        destino: destino.to_string(),
        valor: valor.parse().unwrap(),
        fecha: fecha.to_string(),
        vigente_hasta: None,
        fuente: "BCV".to_string(),
    }
}

fn gasto_moneda_prueba(
    mov_id: &str,
    fecha: (i32, u32, u32),
    categoria_id: &str,
    moneda: &str,
    monto: &str,
) -> GastoVigenteLibro {
    GastoVigenteLibro {
        movimiento_id: mov_id.to_string(),
        cuenta_id: "cta-1".to_string(),
        fecha: NaiveDate::from_ymd_opt(fecha.0, fecha.1, fecha.2).unwrap(),
        categoria_id: categoria_id.to_string(),
        moneda: moneda.to_string(),
        monto_vigente: monto.parse().unwrap(),
        es_gasto_de_grupo: false,
    }
}

#[test]
fn caso_referencia_gasto_usa_tasa_en_su_fecha_y_no_cambia_con_tasa_posterior() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let ves = moneda_prueba("VES", "Bolívar", "Bs", 2);
    let monedas = vec![ves.clone(), usd];
    let mes = MesPresupuesto::desde_str("2026-11").unwrap();
    let gasto = gasto_moneda_prueba("m-ref", (2026, 11, 10), "cat-comida", "USD", "30.00");

    let tasas_iniciales = vec![tasa_prueba("t-1", "USD", "VES", "887.00", "2026-11-01")];
    let valorado_1 = valorar_gasto_en_fecha(&gasto, "VES", &tasas_iniciales, None).unwrap();
    assert_eq!(
        valorado_1.monto_en_base,
        "26610.00".parse::<Decimal>().unwrap()
    );

    let tasas_con_posterior = vec![
        tasa_prueba("t-1", "USD", "VES", "887.00", "2026-11-01"),
        tasa_prueba("t-2", "USD", "VES", "900.00", "2026-11-20"),
    ];
    let resumen = calcular_resumen_gasto_mensual(
        &cat,
        mes,
        &ves,
        &monedas,
        &[gasto],
        &tasas_con_posterior,
        &HashMap::new(),
    )
    .unwrap();

    assert_eq!(resumen.cantidad_gastos, 1);
    assert!(resumen.tasas_faltantes.is_empty());
    assert_eq!(
        resumen.total_en_base.unwrap().cantidad(),
        "26610.00".parse::<Decimal>().unwrap()
    );
    assert_eq!(
        resumen.detalle[0].monto_en_base,
        "26610.00".parse::<Decimal>().unwrap()
    );
}

#[test]
fn valora_gasto_con_tasa_inversa_y_con_tasa_conservada() {
    let gasto_eur = gasto_moneda_prueba("m-eur", (2026, 3, 10), "cat-1", "EUR", "50.00");
    let tasas = vec![tasa_prueba("t-inv", "USD", "EUR", "0.80", "2026-03-01")];

    let valorado_inv = valorar_gasto_en_fecha(&gasto_eur, "USD", &tasas, None).unwrap();
    assert_eq!(
        valorado_inv.monto_en_base,
        "62.50".parse::<Decimal>().unwrap()
    );
    assert!(valorado_inv.tasa_aplicada.as_ref().unwrap().inversa);

    let tasa_fija = TasaAplicadaGasto {
        tasa_id: "t-fija".to_string(),
        origen: "EUR".to_string(),
        destino: "USD".to_string(),
        valor: "1.15".parse().unwrap(),
        fecha: "2026-03-05".to_string(),
        inversa: false,
    };
    let valorado_fijo = valorar_gasto_en_fecha(&gasto_eur, "USD", &[], Some(&tasa_fija)).unwrap();
    assert_eq!(
        valorado_fijo.monto_en_base,
        "57.50".parse::<Decimal>().unwrap()
    );
    assert_eq!(valorado_fijo.tasa_aplicada, Some(tasa_fija));
}

#[test]
fn acumula_multiples_monedas_y_redondea_solo_al_final() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);
    let monedas = vec![usd.clone(), eur];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let tasas = vec![tasa_prueba("t-1", "USD", "EUR", "3.00", "2026-03-01")];

    let gastos = vec![
        gasto_moneda_prueba("m-1", (2026, 3, 2), "cat-comida", "EUR", "1.00"),
        gasto_moneda_prueba("m-2", (2026, 3, 3), "cat-comida", "EUR", "1.00"),
        gasto_moneda_prueba("m-3", (2026, 3, 4), "cat-comida", "EUR", "1.00"),
        gasto_moneda_prueba("m-4", (2026, 3, 5), "cat-comida", "USD", "10.00"),
    ];

    let resumen =
        calcular_resumen_gasto_mensual(&cat, mes, &usd, &monedas, &gastos, &tasas, &HashMap::new())
            .unwrap();

    assert_eq!(resumen.cantidad_gastos, 4);
    assert_eq!(
        resumen.total_en_base.unwrap().cantidad(),
        "11.00".parse::<Decimal>().unwrap()
    );
}

#[test]
fn reporta_tasas_faltantes_deduplicadas_sin_inventar_total() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);
    let monedas = vec![usd.clone(), eur];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let fecha_sin_tasa = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();

    let gastos = vec![
        gasto_moneda_prueba("m-usd", (2026, 3, 5), "cat-comida", "USD", "15.00"),
        gasto_moneda_prueba("m-eur-1", (2026, 3, 10), "cat-comida", "EUR", "20.00"),
        gasto_moneda_prueba("m-eur-2", (2026, 3, 10), "cat-comida", "EUR", "30.00"),
    ];

    let resumen =
        calcular_resumen_gasto_mensual(&cat, mes, &usd, &monedas, &gastos, &[], &HashMap::new())
            .unwrap();

    assert_eq!(resumen.total_en_base, None);
    assert_eq!(resumen.cantidad_gastos, 3);
    assert_eq!(resumen.detalle.len(), 1);
    assert_eq!(resumen.tasas_faltantes.len(), 1);
    assert_eq!(
        resumen.tasas_faltantes[0],
        TasaFaltanteGasto {
            origen: "EUR".to_string(),
            destino: "USD".to_string(),
            fecha: "2026-03-10".to_string(),
            mensaje: formatear_aviso_tasa_faltante("EUR", "USD", fecha_sin_tasa),
        }
    );
}

#[test]
fn calcula_porcentaje_exacto_y_evalua_umbrales() {
    let p_casi = calcular_porcentaje_consumido(
        "79.999".parse::<Decimal>().unwrap(),
        "100.00".parse::<Decimal>().unwrap(),
    )
    .unwrap();
    assert_eq!(p_casi, "79.999".parse::<Decimal>().unwrap());
    assert!(!supera_umbral(p_casi, 80));

    let p_exacto = calcular_porcentaje_consumido(
        "80.00".parse::<Decimal>().unwrap(),
        "100.00".parse::<Decimal>().unwrap(),
    )
    .unwrap();
    assert_eq!(p_exacto, "80".parse::<Decimal>().unwrap());
    assert!(supera_umbral(p_exacto, 80));

    let p_exceso = calcular_porcentaje_consumido(
        "125.00".parse::<Decimal>().unwrap(),
        "100.00".parse::<Decimal>().unwrap(),
    )
    .unwrap();
    assert!(supera_umbral(p_exceso, 100));

    assert_eq!(
        calcular_porcentaje_consumido("10.00".parse::<Decimal>().unwrap(), Decimal::ZERO,),
        Err(ErrorGastoMensual::DesbordamientoDecimal)
    );
}

#[test]
fn multiples_tasas_faltantes_sin_duplicados_ordenadas_y_subtotales_sin_consolidar() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);
    let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
    let monedas = vec![usd.clone(), eur, ves];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();

    let gastos = vec![
        gasto_moneda_prueba("m-1", (2026, 3, 15), "cat-comida", "VES", "500.00"),
        gasto_moneda_prueba("m-2", (2026, 3, 10), "cat-comida", "EUR", "20.00"),
        gasto_moneda_prueba("m-3", (2026, 3, 10), "cat-comida", "VES", "300.50"),
        gasto_moneda_prueba("m-4", (2026, 3, 10), "cat-comida", "EUR", "15.25"),
        gasto_moneda_prueba("m-5", (2026, 3, 15), "cat-comida", "VES", "250.00"),
        gasto_moneda_prueba("m-6", (2026, 3, 12), "cat-comida", "USD", "40.00"),
    ];

    let resumen =
        calcular_resumen_gasto_mensual(&cat, mes, &usd, &monedas, &gastos, &[], &HashMap::new())
            .unwrap();

    assert_eq!(resumen.total_en_base, None);
    assert_eq!(resumen.total_exacto_en_base, None);
    assert_eq!(resumen.tasas_faltantes.len(), 3);

    let claves_faltantes: Vec<(&str, &str, &str)> = resumen
        .tasas_faltantes
        .iter()
        .map(|t| (t.fecha.as_str(), t.origen.as_str(), t.destino.as_str()))
        .collect();
    assert_eq!(
        claves_faltantes,
        vec![
            ("2026-03-10", "EUR", "USD"),
            ("2026-03-10", "VES", "USD"),
            ("2026-03-15", "VES", "USD"),
        ]
    );

    assert_eq!(
        resumen.subtotales_por_moneda,
        vec![
            SubtotalMoneda {
                codigo: "EUR".to_string(),
                simbolo: "€".to_string(),
                subtotal: "35.25".to_string(),
            },
            SubtotalMoneda {
                codigo: "USD".to_string(),
                simbolo: "$".to_string(),
                subtotal: "40.00".to_string(),
            },
            SubtotalMoneda {
                codigo: "VES".to_string(),
                simbolo: "Bs.".to_string(),
                subtotal: "1050.50".to_string(),
            },
        ]
    );
}

#[test]
fn conversion_inversa_conserva_total_exacto_y_redondea_total_en_base() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);
    let monedas = vec![usd.clone(), eur];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let tasas = vec![tasa_prueba("t-1", "USD", "EUR", "3.00", "2026-03-01")];
    let gastos = vec![gasto_moneda_prueba(
        "m-1",
        (2026, 3, 5),
        "cat-comida",
        "EUR",
        "2.00",
    )];

    let resumen =
        calcular_resumen_gasto_mensual(&cat, mes, &usd, &monedas, &gastos, &tasas, &HashMap::new())
            .unwrap();

    assert!(resumen.tasas_faltantes.is_empty());
    let esperado_exacto = "2.00"
        .parse::<Decimal>()
        .unwrap()
        .checked_div("3.00".parse::<Decimal>().unwrap())
        .unwrap();
    assert_eq!(resumen.total_exacto_en_base, Some(esperado_exacto));
    assert_eq!(
        resumen.total_en_base.as_ref().unwrap().cantidad(),
        "0.67".parse::<Decimal>().unwrap()
    );
    assert_ne!(
        resumen.total_exacto_en_base.unwrap(),
        resumen.total_en_base.as_ref().unwrap().cantidad()
    );
    assert_eq!(
        resumen.subtotales_por_moneda,
        vec![SubtotalMoneda {
            codigo: "EUR".to_string(),
            simbolo: "€".to_string(),
            subtotal: "2.00".to_string(),
        }]
    );
}

fn presupuesto_prueba(
    categoria_id: &str,
    monto: &str,
    moneda: &str,
    umbral_aviso: u8,
) -> PresupuestoMensual {
    PresupuestoMensual {
        categoria_id: categoria_id.to_string(),
        categoria_nombre: "Alimentación".to_string(),
        monto: Monto::nuevo(monto.parse::<Decimal>().unwrap(), moneda).unwrap(),
        umbral_aviso,
        vigente_desde: "2026-03".to_string(),
    }
}

fn resumen_con_total_exacto(
    categoria_id: &str,
    moneda: &Moneda,
    total_exacto: Decimal,
) -> ResumenGastoMensual {
    ResumenGastoMensual {
        categoria_id: categoria_id.to_string(),
        categoria_nombre: "Alimentación".to_string(),
        mes: "2026-03".to_string(),
        moneda_base: moneda.codigo.clone(),
        total_en_base: Some(Monto {
            cantidad: total_exacto.round_dp(moneda.decimales),
            moneda: moneda.codigo.clone(),
        }),
        total_exacto_en_base: Some(total_exacto),
        subtotales_por_moneda: Vec::new(),
        cantidad_gastos: 1,
        tasas_faltantes: Vec::new(),
        detalle: Vec::new(),
    }
}

#[test]
fn evalua_cuatro_casos_especificacion_presupuesto() {
    let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
    let presupuesto = presupuesto_prueba("cat-comida", "60000.00", "VES", 80);

    let caso_33 = resumen_con_total_exacto("cat-comida", &ves, "20000.00".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&presupuesto, &caso_33, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("20000.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 33,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    let caso_78 = resumen_con_total_exacto("cat-comida", &ves, "46610.00".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&presupuesto, &caso_78, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("46610.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 78,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    let caso_86 = resumen_con_total_exacto("cat-comida", &ves, "51610.00".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&presupuesto, &caso_86, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("51610.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 86,
            estado: EstadoPresupuesto::CercaDelLimite,
            monto_excedido: None,
        }
    );

    let caso_101 = resumen_con_total_exacto("cat-comida", &ves, "60610.00".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&presupuesto, &caso_101, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("60610.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 101,
            estado: EstadoPresupuesto::Excedido,
            monto_excedido: Some(Monto::nuevo("610.00".parse().unwrap(), "VES").unwrap()),
        }
    );
}

#[test]
fn casos_borde_clasificacion_exacta_y_redondeo_presupuesto() {
    let ves = moneda_prueba("VES", "Bolívar", "Bs.", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);

    // Borde 1: 799.60 / 1000.00 -> porcentaje mostrado 80, pero estado exacto EnOrden.
    let p_1000 = presupuesto_prueba("cat-comida", "1000.00", "VES", 80);
    let r_borde_1 = resumen_con_total_exacto("cat-comida", &ves, "799.60".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&p_1000, &r_borde_1, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("799.60".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 80,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    // Borde 2: 60000.01 / 60000.00 -> porcentaje mostrado 100, pero estado Excedido.
    let p_60000 = presupuesto_prueba("cat-comida", "60000.00", "VES", 80);
    let r_borde_2 = resumen_con_total_exacto("cat-comida", &ves, "60000.01".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&p_60000, &r_borde_2, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("60000.01".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 100,
            estado: EstadoPresupuesto::Excedido,
            monto_excedido: Some(Monto::nuevo("0.01".parse().unwrap(), "VES").unwrap()),
        }
    );

    // Borde 3: 100.00 / 100.00 -> igual al límite sigue siendo CercaDelLimite.
    let p_100 = presupuesto_prueba("cat-comida", "100.00", "VES", 80);
    let r_borde_3 = resumen_con_total_exacto("cat-comida", &ves, "100.00".parse().unwrap());
    assert_eq!(
        evaluar_avance_presupuesto(&p_100, &r_borde_3, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("100.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 100,
            estado: EstadoPresupuesto::CercaDelLimite,
            monto_excedido: None,
        }
    );

    // Borde 4: total exacto 60000.004 por tasa inversa sigue siendo Excedido antes de redondear.
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let monedas = vec![ves.clone(), eur];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let tasas = vec![tasa_prueba("t-inv", "VES", "EUR", "3.00", "2026-03-01")];
    let gastos = vec![gasto_moneda_prueba(
        "m-inv",
        (2026, 3, 5),
        "cat-comida",
        "EUR",
        "180000.012",
    )];
    let resumen_inv =
        calcular_resumen_gasto_mensual(&cat, mes, &ves, &monedas, &gastos, &tasas, &HashMap::new())
            .unwrap();
    assert_eq!(
        resumen_inv.total_exacto_en_base,
        Some("60000.004".parse::<Decimal>().unwrap())
    );
    assert_eq!(
        evaluar_avance_presupuesto(&p_60000, &resumen_inv, &ves).unwrap(),
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: Monto::nuevo("60000.00".parse().unwrap(), "VES").unwrap(),
            porcentaje_mostrado: 100,
            estado: EstadoPresupuesto::Excedido,
            monto_excedido: Some(Monto::nuevo("0.00".parse().unwrap(), "VES").unwrap()),
        }
    );
}

#[test]
fn evalua_presupuesto_pendiente_cuando_faltan_tasas() {
    let cat = categoria_prueba(
        "cat-comida",
        "Alimentación",
        TipoMovimiento::Gasto,
        None,
        false,
    );
    let usd = moneda_prueba("USD", "Dólar", "$", 2);
    let eur = moneda_prueba("EUR", "Euro", "€", 2);
    let monedas = vec![usd.clone(), eur];
    let mes = MesPresupuesto::desde_str("2026-03").unwrap();
    let gastos = vec![
        gasto_moneda_prueba("m-1", (2026, 3, 5), "cat-comida", "USD", "15.00"),
        gasto_moneda_prueba("m-2", (2026, 3, 10), "cat-comida", "EUR", "25.00"),
    ];
    let resumen =
        calcular_resumen_gasto_mensual(&cat, mes, &usd, &monedas, &gastos, &[], &HashMap::new())
            .unwrap();
    let presupuesto = presupuesto_prueba("cat-comida", "100.00", "USD", 80);

    let resultado = evaluar_avance_presupuesto(&presupuesto, &resumen, &usd).unwrap();
    assert_eq!(
        resultado,
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes: resumen.tasas_faltantes,
            subtotales_por_moneda: resumen.subtotales_por_moneda,
        }
    );
}
