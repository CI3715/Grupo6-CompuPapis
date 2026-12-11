use super::super::*;

fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
}

#[test]
fn mes_por_defecto_usa_mes_en_curso() {
    let rango = RangoFechasInforme::desde_opciones(None, None, fecha(2026, 5, 18)).unwrap();
    assert_eq!(rango.desde, fecha(2026, 5, 1));
    assert_eq!(rango.hasta, fecha(2026, 5, 31));
}

#[test]
fn mes_en_curso_cubre_28_29_30_y_31_dias() {
    let feb_no_bisiesto = RangoFechasInforme::mes_en_curso(fecha(2026, 2, 10));
    assert_eq!(feb_no_bisiesto.desde, fecha(2026, 2, 1));
    assert_eq!(feb_no_bisiesto.hasta, fecha(2026, 2, 28));

    let feb_bisiesto = RangoFechasInforme::mes_en_curso(fecha(2024, 2, 15));
    assert_eq!(feb_bisiesto.desde, fecha(2024, 2, 1));
    assert_eq!(feb_bisiesto.hasta, fecha(2024, 2, 29));

    let abril = RangoFechasInforme::mes_en_curso(fecha(2026, 4, 1));
    assert_eq!(abril.desde, fecha(2026, 4, 1));
    assert_eq!(abril.hasta, fecha(2026, 4, 30));

    let diciembre = RangoFechasInforme::mes_en_curso(fecha(2026, 12, 31));
    assert_eq!(diciembre.desde, fecha(2026, 12, 1));
    assert_eq!(diciembre.hasta, fecha(2026, 12, 31));
}

#[test]
fn desde_opciones_rechaza_rango_incompleto_y_formatos_invalidos() {
    let hoy = fecha(2026, 5, 18);

    assert_eq!(
        RangoFechasInforme::desde_opciones(Some("2026-05-01"), None, hoy),
        Err(ErrorInformeGastos::RangoIncompleto)
    );
    assert_eq!(
        RangoFechasInforme::desde_opciones(None, Some("2026-05-31"), hoy),
        Err(ErrorInformeGastos::RangoIncompleto)
    );

    for invalida in ["", "2026-5-01", "2026-02-30", "2026/05/01", "no-es-fecha"] {
        assert_eq!(
            RangoFechasInforme::desde_opciones(Some(invalida), Some("2026-05-31"), hoy),
            Err(ErrorInformeGastos::FechaDesdeInvalida)
        );
        assert_eq!(
            RangoFechasInforme::desde_opciones(Some("2026-05-01"), Some(invalida), hoy),
            Err(ErrorInformeGastos::FechaHastaInvalida)
        );
    }
}

#[test]
fn desde_opciones_rechaza_rango_invertido_y_acepta_mismo_dia() {
    let hoy = fecha(2026, 5, 18);

    assert_eq!(
        RangoFechasInforme::desde_opciones(Some("2026-05-20"), Some("2026-05-10"), hoy),
        Err(ErrorInformeGastos::RangoInvertido)
    );

    let mismo_dia =
        RangoFechasInforme::desde_opciones(Some("2026-05-10"), Some("2026-05-10"), hoy).unwrap();
    assert_eq!(mismo_dia.desde, fecha(2026, 5, 10));
    assert_eq!(mismo_dia.hasta, fecha(2026, 5, 10));
}

#[test]
fn mes_calendario_completo_distingue_mes_completo_parcial_y_varios_meses() {
    let completo = RangoFechasInforme {
        desde: fecha(2026, 4, 1),
        hasta: fecha(2026, 4, 30),
    };
    assert_eq!(
        completo.mes_calendario_completo(),
        Some(MesPresupuesto::desde_str("2026-04").unwrap())
    );

    let bisiesto_completo = RangoFechasInforme {
        desde: fecha(2024, 2, 1),
        hasta: fecha(2024, 2, 29),
    };
    assert_eq!(
        bisiesto_completo.mes_calendario_completo(),
        Some(MesPresupuesto::desde_str("2024-02").unwrap())
    );

    let bisiesto_hasta_28 = RangoFechasInforme {
        desde: fecha(2024, 2, 1),
        hasta: fecha(2024, 2, 28),
    };
    assert_eq!(bisiesto_hasta_28.mes_calendario_completo(), None);

    let inicio_parcial = RangoFechasInforme {
        desde: fecha(2026, 4, 2),
        hasta: fecha(2026, 4, 30),
    };
    assert_eq!(inicio_parcial.mes_calendario_completo(), None);

    let fin_parcial = RangoFechasInforme {
        desde: fecha(2026, 4, 1),
        hasta: fecha(2026, 4, 29),
    };
    assert_eq!(fin_parcial.mes_calendario_completo(), None);

    let dos_meses = RangoFechasInforme {
        desde: fecha(2026, 3, 1),
        hasta: fecha(2026, 4, 30),
    };
    assert_eq!(dos_meses.mes_calendario_completo(), None);

    let distinto_anio = RangoFechasInforme {
        desde: fecha(2025, 3, 1),
        hasta: fecha(2026, 3, 31),
    };
    assert_eq!(distinto_anio.mes_calendario_completo(), None);
}

#[test]
fn error_informe_se_convierte_en_error_dominio_con_campo_exacto() {
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::FechaDesdeInvalida).campo,
        "desde"
    );
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::FechaHastaInvalida).campo,
        "hasta"
    );
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::RangoIncompleto).campo,
        "desde"
    );
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::RangoInvertido).campo,
        "desde"
    );
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::CuentaInexistente).campo,
        "cuenta"
    );
    assert_eq!(
        ErrorDominio::from(ErrorInformeGastos::DesbordamientoDecimal).campo,
        "monto"
    );
}
