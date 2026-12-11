use super::super::*;

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
}

fn moneda_prueba(codigo: &str, nombre: &str, simbolo: &str) -> Moneda {
    Moneda {
        codigo: codigo.to_string(),
        nombre: nombre.to_string(),
        simbolo: simbolo.to_string(),
        decimales: 2,
    }
}

fn monto_prueba(cantidad: &str, moneda: &str) -> Monto {
    Monto::nuevo(cantidad.parse::<Decimal>().unwrap(), moneda).unwrap()
}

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
    id: &str,
    cuenta_id: &str,
    fecha_gasto: NaiveDate,
    categoria_id: &str,
    moneda: &str,
    monto: &str,
) -> GastoVigenteLibro {
    GastoVigenteLibro {
        movimiento_id: id.to_string(),
        cuenta_id: cuenta_id.to_string(),
        fecha: fecha_gasto,
        categoria_id: categoria_id.to_string(),
        moneda: moneda.to_string(),
        monto_vigente: monto.parse().unwrap(),
        es_gasto_de_grupo: false,
    }
}

fn presupuesto_prueba(
    categoria_id: &str,
    categoria_nombre: &str,
    monto: &str,
    umbral: u8,
) -> PresupuestoMensual {
    PresupuestoMensual {
        categoria_id: categoria_id.to_string(),
        categoria_nombre: categoria_nombre.to_string(),
        monto: monto_prueba(monto, "USD"),
        umbral_aviso: umbral,
        vigente_desde: "2026-03".to_string(),
    }
}

#[test]
fn desglose_jerarquico_suma_subcategorias_al_total_del_padre() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let monedas = vec![usd.clone()];
    let categorias = vec![
        categoria_prueba("cat-comida", "Comida", TipoMovimiento::Gasto, None, false),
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
            false,
        ),
        categoria_prueba("cat-ing", "Salario", TipoMovimiento::Ingreso, None, false),
    ];
    let gastos = vec![
        gasto_prueba(
            "g-1",
            "cta-1",
            fecha(2026, 3, 5),
            "cat-comida",
            "USD",
            "20.00",
        ),
        gasto_prueba(
            "g-2",
            "cta-1",
            fecha(2026, 3, 10),
            "sub-super",
            "USD",
            "45.50",
        ),
        gasto_prueba(
            "g-3",
            "cta-1",
            fecha(2026, 3, 12),
            "sub-rest",
            "USD",
            "15.00",
        ),
        gasto_prueba(
            "g-fuera",
            "cta-1",
            fecha(2026, 4, 1),
            "cat-comida",
            "USD",
            "99.00",
        ),
    ];
    let rango = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));

    let informe = construir_informe_gastos_por_categoria(
        rango,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &[],
    )
    .unwrap();

    assert_eq!(informe.cantidad_gastos, 3);
    assert_eq!(
        informe.total_general_en_base,
        Some(monto_prueba("80.50", "USD"))
    );
    assert_eq!(informe.categorias.len(), 1);
    let padre = &informe.categorias[0];
    assert_eq!(padre.categoria_id, "cat-comida");
    assert_eq!(padre.cantidad_gastos, 3);
    assert_eq!(padre.total_en_base, Some(monto_prueba("80.50", "USD")));
    assert_eq!(padre.subcategorias.len(), 2);
    assert_eq!(padre.subcategorias[0].categoria_id, "sub-super");
    assert_eq!(
        padre.subcategorias[0].total_en_base,
        Some(monto_prueba("45.50", "USD"))
    );
    assert_eq!(padre.subcategorias[1].categoria_id, "sub-rest");
    assert_eq!(
        padre.subcategorias[1].total_en_base,
        Some(monto_prueba("15.00", "USD"))
    );
}

#[test]
fn filtra_gastos_por_cuenta_id() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let monedas = vec![usd.clone()];
    let categorias = vec![
        categoria_prueba("cat-comida", "Comida", TipoMovimiento::Gasto, None, false),
        categoria_prueba(
            "cat-transporte",
            "Transporte",
            TipoMovimiento::Gasto,
            None,
            false,
        ),
    ];
    let gastos = vec![
        gasto_prueba(
            "g-1",
            "cta-1",
            fecha(2026, 3, 5),
            "cat-comida",
            "USD",
            "25.00",
        ),
        gasto_prueba(
            "g-2",
            "cta-2",
            fecha(2026, 3, 6),
            "cat-comida",
            "USD",
            "60.00",
        ),
        gasto_prueba(
            "g-3",
            "cta-2",
            fecha(2026, 3, 8),
            "cat-transporte",
            "USD",
            "12.00",
        ),
    ];
    let rango = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));

    let informe = construir_informe_gastos_por_categoria(
        rango,
        Some("cta-1"),
        Some("Efectivo"),
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &[],
    )
    .unwrap();

    assert_eq!(informe.cuenta_id, Some("cta-1".to_string()));
    assert_eq!(informe.cuenta_nombre, Some("Efectivo".to_string()));
    assert_eq!(informe.cantidad_gastos, 1);
    assert_eq!(
        informe.total_general_en_base,
        Some(monto_prueba("25.00", "USD"))
    );
    assert_eq!(informe.categorias.len(), 1);
    assert_eq!(informe.categorias[0].categoria_id, "cat-comida");
}

#[test]
fn categoria_y_subcategoria_archivada_se_muestra_solo_con_gastos() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let monedas = vec![usd.clone()];
    let categorias = vec![
        categoria_prueba("cat-comida", "Comida", TipoMovimiento::Gasto, None, false),
        categoria_prueba(
            "sub-arch-con-gasto",
            "Café antiguo",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            true,
        ),
        categoria_prueba(
            "sub-arch-sin-gasto",
            "Otro antiguo",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            true,
        ),
        categoria_prueba(
            "cat-arch-con-gasto",
            "Viaje pasado",
            TipoMovimiento::Gasto,
            None,
            true,
        ),
        categoria_prueba(
            "cat-arch-sin-gasto",
            "Hobby archivado",
            TipoMovimiento::Gasto,
            None,
            true,
        ),
    ];
    let gastos = vec![
        gasto_prueba(
            "g-1",
            "cta-1",
            fecha(2026, 3, 5),
            "sub-arch-con-gasto",
            "USD",
            "10.00",
        ),
        gasto_prueba(
            "g-2",
            "cta-1",
            fecha(2026, 3, 6),
            "cat-arch-con-gasto",
            "USD",
            "30.00",
        ),
    ];
    let rango = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));

    let informe = construir_informe_gastos_por_categoria(
        rango,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &[],
    )
    .unwrap();

    assert_eq!(informe.categorias.len(), 2);
    assert_eq!(informe.categorias[0].categoria_id, "cat-arch-con-gasto");
    assert!(informe.categorias[0].archivada);
    assert_eq!(informe.categorias[1].categoria_id, "cat-comida");
    assert_eq!(informe.categorias[1].subcategorias.len(), 1);
    assert_eq!(
        informe.categorias[1].subcategorias[0].categoria_id,
        "sub-arch-con-gasto"
    );
    assert!(informe.categorias[1].subcategorias[0].archivada);
}

#[test]
fn tasas_faltantes_dejan_totales_en_none_con_subtotales_y_avisos_ordenados() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let eur = moneda_prueba("EUR", "Euro", "€");
    let ves = moneda_prueba("VES", "Bolívar", "Bs.");
    let monedas = vec![usd.clone(), eur, ves];
    let categorias = vec![
        categoria_prueba("cat-comida", "Comida", TipoMovimiento::Gasto, None, false),
        categoria_prueba(
            "sub-super",
            "Supermercado",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            false,
        ),
    ];
    let gastos = vec![
        gasto_prueba(
            "g-1",
            "cta-1",
            fecha(2026, 3, 15),
            "sub-super",
            "VES",
            "500.00",
        ),
        gasto_prueba(
            "g-2",
            "cta-1",
            fecha(2026, 3, 10),
            "sub-super",
            "EUR",
            "20.00",
        ),
        gasto_prueba(
            "g-3",
            "cta-1",
            fecha(2026, 3, 10),
            "sub-super",
            "EUR",
            "15.00",
        ),
        gasto_prueba(
            "g-4",
            "cta-1",
            fecha(2026, 3, 12),
            "cat-comida",
            "USD",
            "40.00",
        ),
    ];
    let rango = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));

    let informe = construir_informe_gastos_por_categoria(
        rango,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &[],
    )
    .unwrap();

    assert_eq!(informe.total_general_en_base, None);
    assert_eq!(informe.categorias[0].total_en_base, None);
    assert_eq!(informe.categorias[0].subcategorias[0].total_en_base, None);
    assert_eq!(informe.tasas_faltantes.len(), 2);
    assert_eq!(informe.tasas_faltantes[0].fecha, "2026-03-10");
    assert_eq!(informe.tasas_faltantes[0].origen, "EUR");
    assert_eq!(informe.tasas_faltantes[1].fecha, "2026-03-15");
    assert_eq!(informe.tasas_faltantes[1].origen, "VES");

    assert_eq!(
        informe.subtotales_generales_por_moneda,
        vec![
            SubtotalMoneda {
                codigo: "EUR".to_string(),
                simbolo: "€".to_string(),
                subtotal: "35.00".to_string(),
            },
            SubtotalMoneda {
                codigo: "USD".to_string(),
                simbolo: "$".to_string(),
                subtotal: "40.00".to_string(),
            },
            SubtotalMoneda {
                codigo: "VES".to_string(),
                simbolo: "Bs.".to_string(),
                subtotal: "500.00".to_string(),
            },
        ]
    );
}

#[test]
fn presupuestos_solo_en_mes_completo_y_sin_filtro_de_cuenta() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let monedas = vec![usd.clone()];
    let categorias = vec![
        categoria_prueba("cat-comida", "Comida", TipoMovimiento::Gasto, None, false),
        categoria_prueba(
            "sub-super",
            "Supermercado",
            TipoMovimiento::Gasto,
            Some("cat-comida"),
            false,
        ),
        categoria_prueba(
            "cat-sin-gasto",
            "Educación",
            TipoMovimiento::Gasto,
            None,
            false,
        ),
    ];
    let gastos = vec![gasto_prueba(
        "g-1",
        "cta-1",
        fecha(2026, 3, 10),
        "sub-super",
        "USD",
        "85.00",
    )];
    let presupuestos = vec![
        presupuesto_prueba("cat-comida", "Comida", "100.00", 80),
        presupuesto_prueba("cat-sin-gasto", "Educación", "50.00", 80),
    ];

    let rango_completo = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));
    let con_presupuestos = construir_informe_gastos_por_categoria(
        rango_completo,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &presupuestos,
    )
    .unwrap();
    assert!(con_presupuestos.presupuestos_aplicables);
    assert_eq!(con_presupuestos.categorias.len(), 2);
    assert!(con_presupuestos.categorias[0].presupuesto.is_some());
    assert!(con_presupuestos.categorias[1].presupuesto.is_some());

    let con_cuenta = construir_informe_gastos_por_categoria(
        rango_completo,
        Some("cta-1"),
        Some("Efectivo"),
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &presupuestos,
    )
    .unwrap();
    assert!(!con_cuenta.presupuestos_aplicables);
    assert_eq!(con_cuenta.categorias.len(), 1);
    assert_eq!(con_cuenta.categorias[0].presupuesto, None);

    let rango_parcial = RangoFechasInforme {
        desde: fecha(2026, 3, 1),
        hasta: fecha(2026, 3, 20),
    };
    let parcial = construir_informe_gastos_por_categoria(
        rango_parcial,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &presupuestos,
    )
    .unwrap();
    assert!(!parcial.presupuestos_aplicables);
    assert_eq!(parcial.categorias.len(), 1);
    assert_eq!(parcial.categorias[0].presupuesto, None);
}

#[test]
fn ordena_categorias_de_mayor_a_menor_gasto_con_desempate_alfabetico() {
    let usd = moneda_prueba("USD", "Dólar", "$");
    let eur = moneda_prueba("EUR", "Euro", "€");
    let monedas = vec![usd.clone(), eur];
    let categorias = vec![
        categoria_prueba("cat-b", "Beta", TipoMovimiento::Gasto, None, false),
        categoria_prueba("cat-a", "Alfa", TipoMovimiento::Gasto, None, false),
        categoria_prueba("cat-mayor", "Mayor", TipoMovimiento::Gasto, None, false),
        categoria_prueba("cat-pend", "Pendiente", TipoMovimiento::Gasto, None, false),
    ];
    let gastos = vec![
        gasto_prueba("g-1", "cta-1", fecha(2026, 3, 5), "cat-b", "USD", "30.00"),
        gasto_prueba("g-2", "cta-1", fecha(2026, 3, 6), "cat-a", "USD", "30.00"),
        gasto_prueba(
            "g-3",
            "cta-1",
            fecha(2026, 3, 7),
            "cat-mayor",
            "USD",
            "75.00",
        ),
        gasto_prueba(
            "g-4",
            "cta-1",
            fecha(2026, 3, 8),
            "cat-pend",
            "EUR",
            "50.00",
        ),
    ];
    let rango = RangoFechasInforme::mes_en_curso(fecha(2026, 3, 15));

    let informe = construir_informe_gastos_por_categoria(
        rango,
        None,
        None,
        &usd,
        &monedas,
        &categorias,
        &gastos,
        &[],
        &HashMap::new(),
        &[],
    )
    .unwrap();

    let ids_ordenados: Vec<&str> = informe
        .categorias
        .iter()
        .map(|c| c.categoria_id.as_str())
        .collect();
    assert_eq!(
        ids_ordenados,
        vec!["cat-mayor", "cat-a", "cat-b", "cat-pend"]
    );
}
