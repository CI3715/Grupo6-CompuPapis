use crate::{ErrorDominio, sumar_exacto};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize)]
pub struct BalanceDeuda {
    pub usuario_id: String,
    pub balance: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PagoSugerido {
    pub deudor_id: String,
    pub acreedor_id: String,
    pub monto: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PropuestaDeudas {
    pub pagos: Vec<PagoSugerido>,
    pub minimo_comprobado: bool,
}

#[derive(Clone)]
struct Saldo {
    id: String,
    monto: Decimal,
}

fn error_balance() -> ErrorDominio {
    ErrorDominio::nuevo("balance", "Los balances del grupo no cuadran.")
}

fn unidades(monto: Decimal) -> i128 {
    let n = monto.scale();
    let mut valor = monto.mantissa();

    // Pasamos todo a 8 decimales
    for _ in n..8 {
        valor = valor * 10;
    }

    valor
}

fn formato_pago(monto: Decimal) -> String {
    // Quitamos los ceros que sobran
    let monto = monto.normalize();
    let mut resp = monto.to_string();

    // Dejamos al menos 2 decimales
    if monto.scale() == 0 {
        resp.push_str(".00");
    } else if monto.scale() == 1 {
        resp.push('0');
    }

    resp
}

fn sumar(a: Decimal, b: Decimal) -> Result<Decimal, ErrorDominio> {
    if a.scale() > 8 || b.scale() > 8 {
        return Err(error_balance());
    }

    let resp = sumar_exacto(a, b)?;

    if resp.scale() > 8 {
        return Err(error_balance());
    }

    // Vemos si se perdio algo al sumar
    let total = unidades(a) + unidades(b);

    if unidades(resp) != total {
        return Err(error_balance());
    }

    Ok(resp)
}

fn sacar_saldos(balances: &[BalanceDeuda]) -> Result<Vec<Saldo>, ErrorDominio> {
    let mut saldos = Vec::new();
    let mut ids = HashSet::new();

    let mut pos = Decimal::ZERO;
    let mut neg = Decimal::ZERO;

    // Revisamos los balances que tenemos
    for b in balances {
        if b.usuario_id.trim().is_empty() || ids.contains(&b.usuario_id) {
            return Err(error_balance());
        }

        ids.insert(b.usuario_id.clone());

        let monto = match Decimal::from_str_exact(&b.balance) {
            Ok(m) => m,
            Err(_) => return Err(error_balance()),
        };

        if monto.scale() > 8 {
            return Err(error_balance());
        }

        if monto == Decimal::ZERO {
            continue;
        }

        if monto > Decimal::ZERO {
            pos = sumar(pos, monto)?;
        } else {
            neg = sumar(neg, monto)?;
        }

        saldos.push(Saldo {
            id: b.usuario_id.clone(),
            monto,
        });
    }

    // La suma de todos los balances tiene que dar 0
    let total = sumar(pos, neg)?;

    if total != Decimal::ZERO {
        return Err(error_balance());
    }

    saldos.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(saldos)
}

fn repartir_pagos(saldos: &[Saldo], pagos: &mut Vec<PagoSugerido>) -> Result<(), ErrorDominio> {
    let mut deben = Vec::new();
    let mut reciben = Vec::new();

    // Separamos a los que deben de los que reciben
    for s in saldos {
        if s.monto < Decimal::ZERO {
            deben.push(Saldo {
                id: s.id.clone(),
                monto: -s.monto,
            });
        } else if s.monto > Decimal::ZERO {
            reciben.push(s.clone());
        }
    }

    deben.sort_by(|a, b| b.monto.cmp(&a.monto).then(a.id.cmp(&b.id)));
    reciben.sort_by(|a, b| b.monto.cmp(&a.monto).then(a.id.cmp(&b.id)));

    let mut i = 0;
    let mut j = 0;

    while i < deben.len() && j < reciben.len() {
        let mut monto = deben[i].monto;

        // Tomamos el menor de los 2 montos
        if reciben[j].monto < monto {
            monto = reciben[j].monto;
        }

        pagos.push(PagoSugerido {
            deudor_id: deben[i].id.clone(),
            acreedor_id: reciben[j].id.clone(),
            monto: formato_pago(monto),
        });

        deben[i].monto = sumar(deben[i].monto, -monto)?;
        reciben[j].monto = sumar(reciben[j].monto, -monto)?;

        // Pasamos al siguiente cuando el saldo quede en 0
        if deben[i].monto == Decimal::ZERO {
            i += 1;
        }

        if reciben[j].monto == Decimal::ZERO {
            j += 1;
        }
    }

    if i < deben.len() || j < reciben.len() {
        return Err(error_balance());
    }

    Ok(())
}

fn orden_minimo(saldos: &[Saldo]) -> Result<Vec<usize>, ErrorDominio> {
    let n = saldos.len();
    let total = 1_usize << n;

    let mut sumas = vec![Decimal::ZERO; total];
    let mut mejor = vec![0_usize; total];
    let mut ultimo = vec![0_usize; total];

    // Buscamos los grupos de miembros que sumen 0
    for m in 1..total {
        let mut pos = n;
        let mut cant = 0;

        for i in 0..n {
            let bit = 1_usize << i;

            if m & bit == 0 {
                continue;
            }

            let resto = m - bit;

            if pos == n || mejor[resto] > cant {
                pos = i;
                cant = mejor[resto];
            }
        }

        let resto = m - (1_usize << pos);

        sumas[m] = sumar(sumas[resto], saldos[pos].monto)?;

        if sumas[m] == Decimal::ZERO {
            cant += 1;
        }

        mejor[m] = cant;
        ultimo[m] = pos;
    }

    let mut orden = Vec::new();
    let mut m = total - 1;

    // Recuperamos el orden que conseguimos
    while m > 0 {
        let pos = ultimo[m];

        orden.push(pos);

        m -= 1_usize << pos;
    }

    orden.reverse();

    Ok(orden)
}

fn buscar_pagos(
    saldos: &mut [Saldo],
    actuales: &mut Vec<PagoSugerido>,
    mejor: &mut Vec<PagoSugerido>,
    vistos: &mut std::collections::HashMap<Vec<i128>, usize>,
) -> Result<(), ErrorDominio> {
    let n = saldos.len();
    let mut deben = Vec::new();
    let mut reciben = Vec::new();
    let mut montos = Vec::new();

    // Separamos a los miembros segun su balance
    for (i, saldo) in saldos.iter().enumerate() {
        let m = saldo.monto;

        if m == Decimal::ZERO {
            continue;
        }

        montos.push(unidades(m));
        if m < Decimal::ZERO {
            deben.push(i);
        } else {
            reciben.push(i);
        }
    }

    let mut cant = deben.len();
    if reciben.len() > cant {
        cant = reciben.len();
    }

    // Si no podemos conseguir menos pagos no seguimos
    if actuales.len() + cant >= mejor.len() {
        return Ok(());
    }

    if montos.is_empty() {
        *mejor = actuales.clone();
        return Ok(());
    }

    // Vemos si ya habiamos pasado por estos balances
    montos.sort();
    if let Some(k) = vistos.get(&montos)
        && *k <= actuales.len()
    {
        return Ok(());
    }
    vistos.insert(montos, actuales.len());

    let mut d = n;
    let mut r = n;

    // Vemos si podemos resolver 2 deudas con un solo pago
    for &i in &deben {
        for &j in &reciben {
            if -saldos[i].monto == saldos[j].monto {
                d = i;
                r = j;
                break;
            }
        }
        if d != n {
            break;
        }
    }

    if d != n {
        deben = vec![d];
        reciben = vec![r];
    }

    for &i in &deben {
        for &j in &reciben {
            let a = saldos[i].monto;
            let b = saldos[j].monto;
            let mut monto = -a;

            if b < monto {
                monto = b;
            }

            saldos[i].monto = sumar(a, monto)?;
            saldos[j].monto = sumar(b, -monto)?;

            actuales.push(PagoSugerido {
                deudor_id: saldos[i].id.clone(),
                acreedor_id: saldos[j].id.clone(),
                monto: formato_pago(monto),
            });

            buscar_pagos(saldos, actuales, mejor, vistos)?;

            // Dejamos los balances como estaban para probar otro pago
            actuales.pop();
            saldos[i].monto = a;
            saldos[j].monto = b;
        }
    }

    Ok(())
}

pub fn simplificar_deudas(balances: &[BalanceDeuda]) -> Result<PropuestaDeudas, ErrorDominio> {
    let saldos = sacar_saldos(balances)?;
    let n = saldos.len();

    let mut pagos = Vec::new();

    // Para los grupos grandes vemos si podemos hacer menos pagos
    if n > 16 {
        repartir_pagos(&saldos, &mut pagos)?;

        let mut restantes = saldos.clone();
        let mut actuales = Vec::new();
        let mut vistos = std::collections::HashMap::new();

        buscar_pagos(&mut restantes, &mut actuales, &mut pagos, &mut vistos)?;

        return Ok(PropuestaDeudas {
            pagos,
            minimo_comprobado: true,
        });
    }

    let orden = orden_minimo(&saldos)?;

    let mut grupo = Vec::new();
    let mut suma = Decimal::ZERO;

    // Armamos los grupos y resolvemos los pagos de cada uno
    for i in orden {
        let s = &saldos[i];

        suma = sumar(suma, s.monto)?;
        grupo.push(s.clone());

        if suma == Decimal::ZERO {
            repartir_pagos(&grupo, &mut pagos)?;

            grupo.clear();
        }
    }

    if !grupo.is_empty() {
        return Err(error_balance());
    }

    Ok(PropuestaDeudas {
        pagos,
        minimo_comprobado: true,
    })
}

#[cfg(test)]
#[path = "pruebas_simplificar_deudas.rs"]
mod pruebas;
