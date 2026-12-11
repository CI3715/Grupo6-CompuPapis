
use super::{LibroPrueba, cuenta, movimiento};
use crate::domain::RepositorioEventos;
use chrono::NaiveDate;
use cuentas_claras_aplicacion::exportar_informes_csv::generar_csv;
use rust_decimal::Decimal;

fn buscar_fila(csv: &str, tipo: &str) -> Vec<String> {
    for linea in csv.lines().skip(1) {
        let campos: Vec<String> = linea.split(';')
            .map(|s| s.trim_matches('"').to_string())
            .collect();

        if campos.get(4).is_some_and(|v| v == tipo) {
            return campos;
        }
    }

    panic!("No se encontro la fila {tipo}");
}

fn monto(texto: &str) -> Decimal {
    Decimal::from_str_exact(texto).unwrap()
}

#[test]
fn exportar_los_tres_informes_csv() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco CSV", "USD");
    let euros = cuenta(&mut repo, "Euros CSV", "EUR");

    movimiento(
        &mut repo, &banco, "ingreso", "30.00",
        "2026-10-15", "Salario", "Pago",
    );

    movimiento(
        &mut repo, &banco, "gasto", "10.00",
        "2026-10-20", "Alimentación", "Comida",
    );

    movimiento(
        &mut repo, &euros, "gasto", "5.00",
        "2026-10-21", "Alimentación", "Otra comida",
    );

    let antes = repo.obtener_eventos().unwrap();

    let desde = "2026-10-01";
    let hasta = "2026-10-31";
    let hoy = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

    // Primero exportamos solo la cuenta en dolares
    let patrimonio = generar_csv(
        &repo, "patrimonio", desde, hasta, Some(&banco), hoy,
    ).unwrap();

    let fila = buscar_fila(&patrimonio, "total");

    assert_eq!(monto(&fila[10]), Decimal::from(120));
    assert!(patrimonio.starts_with('\u{feff}'));
    assert!(patrimonio.contains("Banco CSV"));
    assert!(!patrimonio.contains("Euros CSV"));

    let gastos = generar_csv(
        &repo, "gastos", desde, hasta, Some(&banco), hoy,
    ).unwrap();

    let fila = buscar_fila(&gastos, "total");

    assert_eq!(monto(&fila[11]), Decimal::from(10));
    assert!(gastos.contains("Alimentación"));

    let evolucion = generar_csv(
        &repo, "evolucion", desde, hasta, Some(&banco), hoy,
    ).unwrap();

    let fila = buscar_fila(&evolucion, "total");

    assert_eq!(monto(&fila[9]), Decimal::from(30));
    assert_eq!(monto(&fila[10]), Decimal::from(10));
    assert_eq!(monto(&fila[11]), Decimal::from(20));

    // Si incluimos los euros tiene que salir el aviso de la tasa que falta
    for (tipo, columna, estado) in [
        ("patrimonio", 10, 14),
        ("gastos", 11, 16),
        ("evolucion", 11, 13),
    ] {
        let csv = generar_csv(
            &repo, tipo, desde, hasta, None, hoy,
        ).unwrap();

        let fila = buscar_fila(&csv, "total");

        assert!(fila[columna].is_empty());
        assert_eq!(fila[estado], "tasa_faltante");
        assert!(csv.contains("EUR -> USD"));
    }

    // Exportar un informe no puede modificar lo que tenemos guardado
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn exportar_csv_sin_datos_y_con_fechas_invalidas() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let hoy = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

    for tipo in ["patrimonio", "gastos", "evolucion"] {
        let csv = generar_csv(
            &repo,
            tipo,
            "2026-10-01",
            "2026-10-31",
            None,
            hoy,
        ).unwrap();

        // Un libro vacio tambien se puede exportar
        assert!(csv.contains("sin_datos"));

        assert!(generar_csv(
            &repo,
            tipo,
            "2026-10-31",
            "2026-10-01",
            None,
            hoy,
        ).is_err());
    }

    assert!(repo.obtener_eventos().unwrap().is_empty());
}
