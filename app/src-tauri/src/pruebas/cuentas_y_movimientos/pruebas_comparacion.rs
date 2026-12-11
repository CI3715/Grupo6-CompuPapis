use super::*;
use cuentas_claras_aplicacion::comparacion_periodos::consultar_comparacion_periodos;

fn valor(dato: &Option<String>) -> Decimal {
    let texto = dato.as_ref().unwrap();

    texto.parse::<Decimal>().unwrap()
}

#[test]
fn comparar_ingresos_gastos_y_patrimonio() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    // Movimientos de Octubre
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "100.00",
        "2026-10-10",
        "Salario",
        "Pago octubre",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.00",
        "2026-10-15",
        "Alimentación",
        "Comida octubre",
    );

    // Movimientos de Noviembre
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "150.00",
        "2026-11-10",
        "Salario",
        "Pago noviembre",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "50.00",
        "2026-11-15",
        "Alimentación",
        "Comida noviembre",
    );

    let antes = repo.obtener_eventos().unwrap();
    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        Some(&banco),
        hoy,
    )
    .unwrap();

    let ing = &resp.resumen[0];
    let gas = &resp.resumen[1];
    let neto = &resp.resumen[2];
    let pat = &resp.resumen[3];

    // Vemos cuanto cambio de un mes al otro
    assert_eq!(valor(&ing.diferencia), Decimal::from(50));
    assert_eq!(valor(&ing.porcentaje), Decimal::from(50));
    assert_eq!(valor(&gas.diferencia), Decimal::from(30));
    assert_eq!(valor(&neto.diferencia), Decimal::from(20));

    // Hay que contar los 100 que ya tenia la cuenta
    assert_eq!(valor(&pat.primero), Decimal::from(180));
    assert_eq!(valor(&pat.segundo), Decimal::from(280));

    assert_eq!(resp.barras.len(), 2);
    assert_eq!(resp.periodo1.movimientos, 2);
    assert_eq!(resp.periodo2.movimientos, 2);

    let despues = repo.obtener_eventos().unwrap();

    assert_eq!(antes, despues);

    let memoria = RepoMemoria {
        eventos: Ok(antes),
        lecturas: Cell::new(0),
    };

    // Hacemos lo mismo pero con el repo en memoria
    let otra = consultar_comparacion_periodos(
        &memoria,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        Some(&banco),
        hoy,
    )
    .unwrap();

    assert_eq!(resp, otra);
    assert_eq!(memoria.lecturas.get(), 1);
}

#[test]
fn comparar_periodos_con_tasas_faltantes() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let euros = cuenta(&mut repo, "Euros", "EUR");
    let banco = cuenta(&mut repo, "Banco", "USD");

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "5.00",
        "2026-10-15",
        "Alimentación",
        "Comida",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "10.00",
        "2026-11-15",
        "Alimentación",
        "Comida",
    );

    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        None,
        hoy,
    )
    .unwrap();

    let gasto = &resp.resumen[1];

    // Como no tenemos la tasa no podemos comparar esos montos
    assert!(gasto.primero.is_none());
    assert!(gasto.diferencia.is_none());
    assert!(gasto.porcentaje.is_none());

    assert!(resp.barras.is_empty());
    assert!(!resp.periodo1.faltantes.is_empty());

    // Buscamos donde quedo el gasto en euros
    let gasto = resp
        .por_moneda
        .iter()
        .find(|f| f.moneda == "EUR" && f.nombre == "Gastos")
        .unwrap();

    assert_eq!(valor(&gasto.primero), Decimal::from(5));

    // Ahora probamos solo con la cuenta en dolares
    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        Some(&banco),
        hoy,
    )
    .unwrap();

    assert!(resp.periodo1.faltantes.is_empty());
    assert!(resp.periodo2.faltantes.is_empty());

    let gasto = &resp.resumen[1];

    assert_eq!(valor(&gasto.segundo), Decimal::from(10));
}

#[test]
fn comparar_periodos_con_promedios() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "90.00",
        "2026-10-15",
        "Salario",
        "Pago octubre",
    );

    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "110.00",
        "2026-11-15",
        "Salario",
        "Pago noviembre",
    );

    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-11-30",
        "2026-11-01",
        "2026-11-30",
        Some(&banco),
        hoy,
    )
    .unwrap();

    assert_eq!(resp.periodo1.meses, 2);
    assert_eq!(resp.periodo2.meses, 1);

    let p = &resp.promedios[0];

    // En el primero contamos los 2 meses y en el otro solo Noviembre
    assert_eq!(valor(&p.primero), Decimal::from(100));
    assert_eq!(valor(&p.segundo), Decimal::from(110));
}

#[test]
fn comparar_categorias_por_aumento() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    let comida = crear_categoria_jerarquica(
        &mut repo,
        "Comida prueba",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    let transporte = crear_categoria_jerarquica(
        &mut repo,
        "Transporte prueba",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    // Ponemos 2 gastos en cada categoria
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "10.00",
        "2026-10-10",
        &comida,
        "Comida 1",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "30.00",
        "2026-11-10",
        &comida,
        "Comida 2",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "5.00",
        "2026-10-15",
        &transporte,
        "Transporte 1",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "8.00",
        "2026-11-15",
        &transporte,
        "Transporte 2",
    );

    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        None,
        hoy,
    )
    .unwrap();

    let n = resp.categorias.len();

    assert_eq!(n, 2);

    let c1 = &resp.categorias[0];
    let c2 = &resp.categorias[1];

    // El gasto de comida aumento mas
    assert_eq!(c1.nombre, "Comida prueba");
    assert_eq!(valor(&c1.diferencia), Decimal::from(20));

    assert_eq!(c2.nombre, "Transporte prueba");
    assert_eq!(valor(&c2.diferencia), Decimal::from(3));
}

#[test]
fn comparar_periodos_sin_movimientos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");
    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        Some(&banco),
        hoy,
    )
    .unwrap();

    assert_eq!(resp.periodo1.movimientos, 0);
    assert_eq!(resp.periodo2.movimientos, 0);
    assert!(resp.categorias.is_empty());

    let ing = &resp.resumen[0];
    let pat = &resp.resumen[3];

    // No podemos dividir entre 0 para sacar el porcentaje
    assert!(ing.porcentaje.is_none());
    assert_eq!(valor(&ing.diferencia), Decimal::ZERO);

    // La cuenta sigue teniendo el saldo que tenia al principio
    assert_eq!(valor(&pat.segundo), Decimal::from(100));
}

#[test]
fn comparar_periodos_con_fechas_invalidas() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let hoy = dia_cierre("2026-12-01");

    // Fechas al reves
    let r1 = consultar_comparacion_periodos(
        &repo,
        "2026-10-31",
        "2026-10-01",
        "2026-11-01",
        "2026-11-30",
        None,
        hoy,
    );

    assert!(r1.is_err());

    // Fechas que todavia no han pasado
    let r2 = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-12-01",
        "2026-12-31",
        None,
        hoy,
    );

    assert!(r2.is_err());

    // El 30 de febrero no existe
    let r3 = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-02-30",
        "2026-03-01",
        None,
        hoy,
    );

    assert!(r3.is_err());

    // Probamos con una cuenta que no existe
    let r4 = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        Some("cuenta-inexistente"),
        hoy,
    );

    assert!(r4.is_err());
}

#[test]
fn comparar_periodos_sin_cuentas() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let hoy = dia_cierre("2026-12-01");

    let resp = consultar_comparacion_periodos(
        &repo,
        "2026-10-01",
        "2026-10-31",
        "2026-11-01",
        "2026-11-30",
        None,
        hoy,
    )
    .unwrap();

    assert_eq!(resp.periodo1.cuentas, 0);
    assert_eq!(resp.periodo2.cuentas, 0);

    let pat = &resp.resumen[3];

    // Si no tenemos cuentas no hay patrimonio que mostrar
    assert!(pat.primero.is_none());
    assert!(pat.segundo.is_none());

    assert!(resp.por_moneda.is_empty());
    assert!(resp.categorias.is_empty());
}
