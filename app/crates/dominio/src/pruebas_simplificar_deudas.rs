use super::*;
use std::collections::BTreeMap;

fn balances(datos: &[(&str, &str)]) -> Vec<BalanceDeuda> {

    let mut resp = Vec::new();

    for (id, monto) in datos {

        resp.push(BalanceDeuda {
            usuario_id: id.to_string(),
            balance: monto.to_string(),
        });
    }

    resp
}

fn revisar_pagos(datos: &[BalanceDeuda], resp: &PropuestaDeudas) {

    let mut saldos = BTreeMap::new();

    // Guardamos los balances que teniamos al principio
    for b in datos {

        let monto = b.balance.parse::<Decimal>().unwrap();

        saldos.insert(b.usuario_id.clone(), monto);
    }

    // Vamos aplicando cada pago para ver si al final todo queda en 0
    for p in &resp.pagos {

        let monto = p.monto.parse::<Decimal>().unwrap();

        assert!(monto > Decimal::ZERO);
        assert_ne!(p.deudor_id, p.acreedor_id);

        let debe = saldos.get(&p.deudor_id).copied().unwrap();
        let recibe = saldos.get(&p.acreedor_id).copied().unwrap();

        assert!(debe < Decimal::ZERO);
        assert!(recibe > Decimal::ZERO);

        assert!(monto <= -debe);
        assert!(monto <= recibe);

        saldos.insert(
            p.deudor_id.clone(),
            sumar(debe, monto).unwrap(),
        );

        saldos.insert(
            p.acreedor_id.clone(),
            sumar(recibe, -monto).unwrap(),
        );
    }

    for monto in saldos.values() {
        assert_eq!(*monto, Decimal::ZERO);
    }
}

#[test]
fn simplificar_un_solo_pago() {

    let datos = balances(&[
        ("ana", "-20.00"),
        ("beto", "0.00"),
        ("carla", "20.00"),
    ]);

    let resp = simplificar_deudas(&datos).unwrap();

    assert_eq!(resp.pagos.len(), 1);
    assert!(resp.minimo_comprobado);

    let p = &resp.pagos[0];

    assert_eq!(p.deudor_id, "ana");
    assert_eq!(p.acreedor_id, "carla");
    assert_eq!(p.monto, "20.00");

    revisar_pagos(&datos, &resp);
}

#[test]
fn simplificar_ejemplo_entrega6() {

    let datos = balances(&[
        ("ana", "36.66"),
        ("beto", "11.67"),
        ("carla", "-48.33"),
    ]);

    let resp = simplificar_deudas(&datos).unwrap();

    // Carla tiene que pagarle a Ana y a Beto
    assert_eq!(resp.pagos.len(), 2);
    assert!(resp.minimo_comprobado);

    revisar_pagos(&datos, &resp);
}

#[test]
fn simplificar_busca_menos_pagos() {

    let datos = balances(&[
        ("a", "-8.00"),
        ("b", "-7.00"),
        ("c", "-6.00"),
        ("d", "9.00"),
        ("e", "8.00"),
        ("f", "4.00"),
    ]);

    let resp = simplificar_deudas(&datos).unwrap();

    // Podemos separar a y e del resto de los miembros
    assert_eq!(resp.pagos.len(), 4);
    assert!(resp.minimo_comprobado);

    revisar_pagos(&datos, &resp);
}

#[test]
fn simplificar_centavos() {

    let datos = balances(&[
        ("ana", "-0.01"),
        ("beto", "-0.02"),
        ("carla", "0.03"),
    ]);

    let resp = simplificar_deudas(&datos).unwrap();

    assert_eq!(resp.pagos.len(), 2);

    revisar_pagos(&datos, &resp);
}

#[test]
fn simplificar_sin_deudas() {

    let datos = balances(&[
        ("ana", "0.00"),
        ("beto", "0.00"),
        ("carla", "0.00"),
    ]);

    let resp = simplificar_deudas(&datos).unwrap();

    assert!(resp.pagos.is_empty());
    assert!(resp.minimo_comprobado);

    let resp = simplificar_deudas(&[]).unwrap();

    assert!(resp.pagos.is_empty());
}

#[test]
fn simplificar_balances_invalidos() {

    // La suma de estos balances no da 0
    let datos = balances(&[
        ("ana", "-10.00"),
        ("beto", "5.00"),
    ]);

    assert!(simplificar_deudas(&datos).is_err());

    // Tenemos 2 balances del mismo miembro
    let datos = balances(&[
        ("ana", "-10.00"),
        ("ana", "10.00"),
    ]);

    assert!(simplificar_deudas(&datos).is_err());

    let datos = balances(&[
        ("ana", "texto"),
        ("beto", "10.00"),
    ]);

    assert!(simplificar_deudas(&datos).is_err());

    // Los montos del grupo no pueden tener mas de 2 decimales
    let datos = balances(&[
        ("ana", "-1.123"),
        ("beto", "1.123"),
    ]);

    assert!(simplificar_deudas(&datos).is_err());
}

#[test]
fn simplificar_en_otro_orden() {

    let mut datos = balances(&[
        ("ana", "-10.00"),
        ("beto", "5.00"),
        ("carla", "5.00"),
    ]);

    let r1 = simplificar_deudas(&datos).unwrap();

    // Cambiamos el orden en el que recibimos los balances
    datos.reverse();

    let r2 = simplificar_deudas(&datos).unwrap();

    assert_eq!(r1, r2);
}

#[test]
fn simplificar_grupo_grande() {

    let mut datos = Vec::new();

    // Ponemos 20 miembros que deben y otros 20 que reciben
    for i in 0..20 {

        datos.push(BalanceDeuda {
            usuario_id: format!("debe{}", i),
            balance: "-10.00".to_string(),
        });

        datos.push(BalanceDeuda {
            usuario_id: format!("recibe{}", i),
            balance: "10.00".to_string(),
        });
    }

    let resp = simplificar_deudas(&datos).unwrap();

    assert_eq!(resp.pagos.len(), 20);
    assert!(!resp.minimo_comprobado);

    revisar_pagos(&datos, &resp);
}