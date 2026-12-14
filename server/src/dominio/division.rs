use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

const MAX_DECIMALES_MONTO: u32 = 8;
const MAX_ENTERO_MONTO: i128 = 9_999_999_999;

#[derive(Debug, Clone, Deserialize)]
pub struct Participante {
    pub usuario_id: Uuid,
    pub nombre_usuario: String,
    pub valor: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regla {
    Iguales,
    Porcentajes,
    MontosFijos,
}
#[derive(Debug, Serialize)]
pub struct Parte {
    pub usuario_id: Uuid,
    pub monto: String,
    pub recibio_residuo: bool,
}

// Representa porcentajes (o montos de 2 decimales) en centésimas enteras, sin coma flotante.
pub fn centesimas(texto: &str) -> Result<i64, String> {
    let (entero, fraccion) = texto.split_once('.').unwrap_or((texto, ""));
    if entero.is_empty()
        || !entero.bytes().all(|b| b.is_ascii_digit())
        || fraccion.len() > 2
        || !fraccion.bytes().all(|b| b.is_ascii_digit())
        || (texto.contains('.') && fraccion.is_empty())
    {
        return Err("Debe ser un decimal no negativo con hasta dos decimales.".into());
    }
    let e = entero.parse::<i64>().map_err(|_| "Monto fuera de rango.")?;
    let f = match fraccion.len() {
        0 => 0,
        1 => fraccion.parse::<i64>().unwrap() * 10,
        _ => fraccion.parse::<i64>().unwrap(),
    };
    e.checked_mul(100)
        .and_then(|v| v.checked_add(f))
        .ok_or_else(|| "Monto fuera de rango.".into())
}

pub fn formato(n: i64) -> String {
    format!("{}.{:02}", n / 100, n % 100)
}

/// Parsea un monto decimal no negativo con hasta 8 decimales sin usar coma flotante.
/// Devuelve `(unidades_en_su_escala, escala_original)`.
pub fn parsear_monto_crudo(texto: &str) -> Result<(i128, u32), String> {
    let texto = texto.trim();
    let (entero, fraccion) = texto.split_once('.').unwrap_or((texto, ""));
    if entero.is_empty()
        || !entero.bytes().all(|b| b.is_ascii_digit())
        || fraccion.len() > MAX_DECIMALES_MONTO as usize
        || !fraccion.bytes().all(|b| b.is_ascii_digit())
        || (texto.contains('.') && fraccion.is_empty())
    {
        return Err("Debe ser un decimal no negativo con hasta ocho decimales.".into());
    }
    let e = entero
        .parse::<i128>()
        .map_err(|_| "Monto fuera de rango.")?;
    if e > MAX_ENTERO_MONTO {
        return Err("El monto debe ser positivo y caber en la base de datos.".into());
    }
    let escala = fraccion.len() as u32;
    let factor = 10_i128.pow(escala);
    let f = if fraccion.is_empty() {
        0_i128
    } else {
        fraccion
            .parse::<i128>()
            .map_err(|_| "Monto fuera de rango.")?
    };
    let unidades = e
        .checked_mul(factor)
        .and_then(|v| v.checked_add(f))
        .ok_or_else(|| "Monto fuera de rango.".to_string())?;
    Ok((unidades, escala))
}

fn reescalar(valor: i128, desde: u32, hasta: u32) -> Result<i128, String> {
    if hasta <= desde {
        return Ok(valor);
    }
    let factor = 10_i128.pow(hasta - desde);
    valor
        .checked_mul(factor)
        .ok_or_else(|| "Monto fuera de rango.".into())
}

pub fn formato_escala(n: i128, escala: u32) -> String {
    if escala == 0 {
        return n.to_string();
    }
    let factor = 10_i128.pow(escala);
    let entero = n / factor;
    let fraccion = (n % factor).abs();
    format!("{entero}.{fraccion:0>width$}", width = escala as usize)
}

pub fn dividir(
    total: &str,
    regla: &Regla,
    participantes: &[Participante],
) -> Result<Vec<Parte>, String> {
    let (total_crudo, escala_total) = parsear_monto_crudo(total)?;
    if total_crudo <= 0 {
        return Err("El monto debe ser positivo y caber en la base de datos.".into());
    }
    if participantes.is_empty() {
        return Err("Debe existir al menos un participante.".into());
    }
    let mut ids = HashSet::new();
    if participantes
        .iter()
        .any(|p| !ids.insert(p.usuario_id) || p.nombre_usuario.is_empty())
    {
        return Err("Los participantes deben ser únicos.".into());
    }
    let mut orden: Vec<_> = participantes.iter().collect();
    orden.sort_by(|a, b| {
        a.nombre_usuario
            .cmp(&b.nombre_usuario)
            .then(a.usuario_id.cmp(&b.usuario_id))
    });

    let (escala, total_u, valores): (u32, i128, Vec<i128>) = match regla {
        Regla::Iguales => {
            let escala = escala_total.max(2);
            let total_u = reescalar(total_crudo, escala_total, escala)?;
            (escala, total_u, vec![1; orden.len()])
        }
        Regla::Porcentajes => {
            let escala = escala_total.max(2);
            let total_u = reescalar(total_crudo, escala_total, escala)?;
            let pcts: Vec<i128> = orden
                .iter()
                .map(|p| {
                    centesimas(
                        p.valor
                            .as_deref()
                            .ok_or_else(|| "Falta un valor de división.".to_string())?,
                    )
                    .map(i128::from)
                })
                .collect::<Result<_, _>>()?;
            (escala, total_u, pcts)
        }
        Regla::MontosFijos => {
            let mut crudos = Vec::with_capacity(orden.len());
            let mut max_escala = escala_total.max(2);
            for p in &orden {
                let txt = p
                    .valor
                    .as_deref()
                    .ok_or_else(|| "Falta un valor de división.".to_string())?;
                let (v, esc) = parsear_monto_crudo(txt)?;
                max_escala = max_escala.max(esc);
                crudos.push((v, esc));
            }
            let total_u = reescalar(total_crudo, escala_total, max_escala)?;
            let vals = crudos
                .into_iter()
                .map(|(v, esc)| reescalar(v, esc, max_escala))
                .collect::<Result<Vec<_>, _>>()?;
            (max_escala, total_u, vals)
        }
    };

    let factor_escala = 10_i128.pow(escala);
    let max_total = (MAX_ENTERO_MONTO + 1) * factor_escala - 1;
    if total_u <= 0 || total_u > max_total {
        return Err("El monto debe ser positivo y caber en la base de datos.".into());
    }

    if !matches!(regla, Regla::Iguales) && valores.iter().any(|v| *v <= 0) {
        return Err(match regla {
            Regla::Porcentajes => {
                "Cada participante incluido debe tener un porcentaje mayor a 0 %.".into()
            }
            Regla::MontosFijos => format!(
                "Cada participante incluido debe tener un monto mayor a {}.",
                formato_escala(0, escala)
            ),
            Regla::Iguales => unreachable!(),
        });
    }

    let suma = valores
        .iter()
        .try_fold(0_i128, |a, b| a.checked_add(*b))
        .ok_or("Suma fuera de rango.")?;

    match regla {
        Regla::Porcentajes if suma != 10000 => {
            return Err(format!(
                "Los porcentajes suman {}; {} {}.",
                formato(suma as i64),
                if suma < 10000 { "faltan" } else { "sobran" },
                formato((10000 - suma).abs() as i64)
            ));
        }
        Regla::MontosFijos if suma != total_u => {
            return Err(format!(
                "Los montos suman {}; {} {}.",
                formato_escala(suma, escala),
                if suma < total_u { "faltan" } else { "sobran" },
                formato_escala((total_u - suma).abs(), escala)
            ));
        }
        _ => (),
    }

    let denominador = match regla {
        Regla::Iguales => orden.len() as i128,
        Regla::Porcentajes => 10000,
        Regla::MontosFijos => 1,
    };

    let mut partes: Vec<i128> = valores
        .iter()
        .map(|v| match regla {
            Regla::MontosFijos => *v,
            _ => (total_u * *v) / denominador,
        })
        .collect();

    let residuo = total_u - partes.iter().sum::<i128>();
    let mut recibieron_residuo = vec![false; orden.len()];

    for i in (0..orden.len()).take(residuo as usize) {
        partes[i] += 1;
        recibieron_residuo[i] = true;
    }

    let mut result = Vec::with_capacity(orden.len());

    for (i, p) in orden.iter().enumerate() {
        result.push(Parte {
            usuario_id: p.usuario_id,
            monto: formato_escala(partes[i], escala),
            recibio_residuo: recibieron_residuo[i],
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: &str, v: Option<&str>) -> Participante {
        Participante {
            usuario_id: Uuid::new_v4(),
            nombre_usuario: n.into(),
            valor: v.map(str::to_owned),
        }
    }
    #[test]
    fn rechaza_porcentaje_y_monto_fijo_cero() {
        let err_pct = dividir(
            "10.00",
            &Regla::Porcentajes,
            &[p("ana", Some("0")), p("beto", Some("100"))],
        )
        .unwrap_err();
        assert!(err_pct.contains("mayor a 0 %"));

        let err_fijo = dividir(
            "10.00",
            &Regla::MontosFijos,
            &[p("ana", Some("0.00")), p("beto", Some("10.00"))],
        )
        .unwrap_err();
        assert!(err_fijo.contains("mayor a 0.00"));
    }
    #[test]
    fn rechaza_precision_no_permitida_en_porcentajes() {
        for valor in ["0.00001", "33.333"] {
            let err = dividir(
                "10.00",
                &Regla::Porcentajes,
                &[p("ana", Some(valor)), p("beto", Some("66.67"))],
            )
            .unwrap_err();
            assert!(err.contains("hasta dos decimales"));
        }
    }
    #[test]
    fn ejemplos_y_residuos() {
        let x = dividir(
            "100.00",
            &Regla::Iguales,
            &[p("carla", None), p("ana", None), p("beto", None)],
        )
        .unwrap();
        assert_eq!(
            x.iter().map(|p| p.monto.as_str()).collect::<Vec<_>>(),
            vec!["33.34", "33.33", "33.33"]
        );
        assert!(x[0].recibio_residuo);
        let x = dividir(
            "10.00",
            &Regla::Porcentajes,
            &[
                p("ana", Some("33.33")),
                p("beto", Some("33.33")),
                p("carla", Some("33.34")),
            ],
        )
        .unwrap();
        assert_eq!(
            x.iter().map(|p| p.monto.as_str()).collect::<Vec<_>>(),
            vec!["3.34", "3.33", "3.33"]
        );
        assert!(
            dividir("10", &Regla::Porcentajes, &[p("ana", Some("95"))])
                .unwrap_err()
                .contains("faltan 5.00")
        );
    }
    #[test]
    fn divide_monedas_de_tres_y_ocho_decimales_con_suma_exacta() {
        // 3 decimales (ej. KWD / moneda personalizada)
        let partes_3 = dividir(
            "10.000",
            &Regla::Iguales,
            &[p("carla", None), p("ana", None), p("beto", None)],
        )
        .unwrap();
        assert_eq!(
            partes_3
                .iter()
                .map(|p| p.monto.as_str())
                .collect::<Vec<_>>(),
            vec!["3.334", "3.333", "3.333"]
        );
        assert!(partes_3[0].recibio_residuo);
        assert!(!partes_3[1].recibio_residuo);

        // 8 decimales en partes iguales (ej. BTC / satoshis)
        let partes_8 = dividir(
            "0.00000010",
            &Regla::Iguales,
            &[p("carla", None), p("ana", None), p("beto", None)],
        )
        .unwrap();
        assert_eq!(
            partes_8
                .iter()
                .map(|p| p.monto.as_str())
                .collect::<Vec<_>>(),
            vec!["0.00000004", "0.00000003", "0.00000003"]
        );
        assert!(partes_8[0].recibio_residuo);

        // 8 decimales por porcentajes
        let partes_pct_8 = dividir(
            "1.00000000",
            &Regla::Porcentajes,
            &[
                p("ana", Some("33.33")),
                p("beto", Some("33.33")),
                p("carla", Some("33.34")),
            ],
        )
        .unwrap();
        assert_eq!(
            partes_pct_8
                .iter()
                .map(|p| p.monto.as_str())
                .collect::<Vec<_>>(),
            vec!["0.33330000", "0.33330000", "0.33340000"]
        );

        // 8 decimales por montos fijos
        let partes_fijos_8 = dividir(
            "0.12345678",
            &Regla::MontosFijos,
            &[p("ana", Some("0.10000000")), p("beto", Some("0.02345678"))],
        )
        .unwrap();
        assert_eq!(
            partes_fijos_8
                .iter()
                .map(|p| p.monto.as_str())
                .collect::<Vec<_>>(),
            vec!["0.10000000", "0.02345678"]
        );

        // 9 decimales rechazados
        assert!(
            dividir("0.123456789", &Regla::Iguales, &[p("ana", None)])
                .unwrap_err()
                .contains("hasta ocho decimales")
        );
    }
    #[test]
    fn conserva_total_en_multiples_escenarios() {
        for n in 1..20 {
            for total in 1..500 {
                let ps: Vec<_> = (0..n).map(|i| p(&format!("u{i:02}"), None)).collect();
                let x = dividir(&formato(total), &Regla::Iguales, &ps).unwrap();
                assert_eq!(
                    x.iter().map(|p| centesimas(&p.monto).unwrap()).sum::<i64>(),
                    total
                );
            }
        }
    }
    #[test]
    fn porcentajes_y_balances_conservan_total_en_multiples_casos() {
        for monto in [1_i64, 10, 99, 100, 10001, 999_999_999_999] {
            for a in (1_i64..10000).step_by(137) {
                let b = (10000 - a) / 3;
                let c = 10000 - a - b;
                if b <= 0 || c <= 0 {
                    continue;
                }
                let datos = [
                    p("ana", Some(&formato(a))),
                    p("beto", Some(&formato(b))),
                    p("carla", Some(&formato(c))),
                ];
                let partes = dividir(&formato(monto), &Regla::Porcentajes, &datos).unwrap();
                let suma = partes
                    .iter()
                    .map(|parte| centesimas(&parte.monto).unwrap())
                    .sum::<i64>();
                assert_eq!(suma, monto);
                let balance_total = monto - suma;
                assert_eq!(balance_total, 0);
            }
        }
    }

    #[test]
    fn montos_grandes_y_fijos() {
        let x = dividir(
            "9999999999.99",
            &Regla::MontosFijos,
            &[p("ana", Some("9999999999.99"))],
        )
        .unwrap();
        assert_eq!(x[0].monto, "9999999999.99");
        assert!(
            dividir("10", &Regla::MontosFijos, &[p("ana", Some("11"))])
                .unwrap_err()
                .contains("sobran 1.00")
        );
    }
}
