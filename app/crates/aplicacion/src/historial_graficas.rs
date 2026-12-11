use crate::tasas_monedas::ejecutar_historial_tasas;
use chrono::NaiveDate;
use cuentas_claras_dominio::{ErrorDominio, RepositorioEventos, TasaCambio};
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
pub struct PuntoTasa {
    pub tasa: TasaCambio,
    pub dias: i64,
    pub altura: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct GraficaHistorialTasas {
    pub origen: String,
    pub destino: String,
    pub minimo: Option<String>,
    pub maximo: Option<String>,
    pub dias: i64,
    pub puntos: Vec<PuntoTasa>,
}

// Revisamos las fechas que puso el usuario
fn leer_fecha(texto: Option<&str>, campo: &str) -> Result<Option<NaiveDate>, ErrorDominio> {
    let texto = texto.unwrap_or("").trim();

    if texto.is_empty() {
        return Ok(None);
    }

    let fecha = match NaiveDate::parse_from_str(texto, "%Y-%m-%d") {
        Ok(f) => f,
        Err(_) => {
            return Err(ErrorDominio::nuevo(campo, "Revisa la fecha."));
        }
    };

    Ok(Some(fecha))
}

pub fn consultar_grafica_tasas<R: RepositorioEventos>(
    repo: &R,
    origen: &str,
    destino: &str,
    desde: Option<&str>,
    hasta: Option<&str>,
) -> Result<GraficaHistorialTasas, ErrorDominio> {
    let inicio = leer_fecha(desde, "desde")?;
    let fin = leer_fecha(hasta, "hasta")?;

    if let (Some(i), Some(f)) = (inicio, fin) {
        if i > f {
            return Err(ErrorDominio::nuevo(
                "hasta",
                "La fecha final no puede ser menor que la inicial.",
            ));
        }
    }

    // Sacamos las tasas del par que queremos consultar
    let mut tasas = ejecutar_historial_tasas(repo, origen, destino)?;

    // Las queremos ordenadas desde la mas vieja hasta la mas nueva
    tasas.reverse();

    let mut datos = Vec::new();

    for t in tasas {
        let fecha = match NaiveDate::parse_from_str(&t.fecha, "%Y-%m-%d") {
            Ok(f) => f,
            Err(_) => {
                return Err(ErrorDominio::nuevo(
                    "fecha",
                    "Hay una tasa con fecha invalida.",
                ));
            }
        };

        // Dejamos por fuera las tasas que no estan en el rango
        if let Some(i) = inicio {
            if fecha < i {
                continue;
            }
        }

        if let Some(f) = fin {
            if fecha > f {
                continue;
            }
        }

        datos.push((t, fecha));
    }

    let mut grafica = GraficaHistorialTasas {
        origen: origen.trim().to_uppercase(),
        destino: destino.trim().to_uppercase(),
        minimo: None,
        maximo: None,
        dias: 0,
        puntos: Vec::new(),
    };

    // Puede pasar que no haya tasas entre esas fechas
    if datos.is_empty() {
        return Ok(grafica);
    }

    let mut minimo = datos[0].0.valor;
    let mut maximo = datos[0].0.valor;

    // Buscamos el valor mas bajo y el mas alto
    for (t, _) in &datos {
        if t.valor < minimo {
            minimo = t.valor;
        }

        if t.valor > maximo {
            maximo = t.valor;
        }
    }

    let primera = datos[0].1;
    let ultima = datos[datos.len() - 1].1;

    grafica.dias = (ultima - primera).num_days();
    grafica.minimo = Some(minimo.to_string());
    grafica.maximo = Some(maximo.to_string());

    let diferencia = maximo
        .checked_sub(minimo)
        .ok_or_else(|| ErrorDominio::nuevo("valor", "No se pudo preparar la grafica."))?;

    // Sacamos la posicion de cada tasa dentro de la grafica
    for (t, fecha) in datos {
        let altura;

        if minimo == maximo {
            // Si todas valen lo mismo las ponemos en el medio
            altura = "0.5".to_string();
        } else {
            let distancia = t
                .valor
                .checked_sub(minimo)
                .ok_or_else(|| ErrorDominio::nuevo("valor", "No se pudo preparar la grafica."))?;

            altura = distancia
                .checked_div(diferencia)
                .ok_or_else(|| ErrorDominio::nuevo("valor", "No se pudo preparar la grafica."))?
                .to_string();
        }

        grafica.puntos.push(PuntoTasa {
            tasa: t,
            dias: (fecha - primera).num_days(),
            altura,
        });
    }

    Ok(grafica)
}
