use crate::consultas_informes::consultar_datos_informes_locales;
use chrono::NaiveDate;
use cuentas_claras_dominio::{
    DatosComparacion, ErrorDominio, FiltroInforme,
    RepositorioEventos, calcular_comparacion_periodos,
};

pub fn consultar_comparacion_periodos<R: RepositorioEventos>(
    repo: &R,
    desde1: &str,
    hasta1: &str,
    desde2: &str,
    hasta2: &str,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<DatosComparacion, ErrorDominio> {

    let f1 = FiltroInforme::desde_opciones(Some(desde1), Some(hasta1), cuenta_id, hoy)?;
    let f2 = FiltroInforme::desde_opciones(Some(desde2), Some(hasta2), cuenta_id, hoy)?;

    // Usamos los mismos datos del libro para no tener que leerlo 2 veces
    let datos = consultar_datos_informes_locales(repo)?;

    let resp = calcular_comparacion_periodos(&datos, &f1, &f2, hoy)?;

    Ok(resp)
}