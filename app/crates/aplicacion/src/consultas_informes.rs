use cuentas_claras_dominio::{
    DatosEvolucionMensual, DatosInformes, DatosPatrimonioMensual, ErrorDominio,
    RepositorioEventos, calcular_evolucion_mensual, calcular_saldos_mensuales,
    reconstruir_datos_informes,
};
use chrono::NaiveDate;
pub fn consultar_datos_informes_locales<R: RepositorioEventos>(
    repo: &R,
) -> Result<DatosInformes, ErrorDominio> {

    // Leemos todo el libro
    let eventos = match repo.obtener_eventos() {
        Ok(datos) => datos,
        Err(e) => {
            return Err(ErrorDominio::nuevo("almacenamiento", &e));
        }
    };

    let datos = reconstruir_datos_informes(&eventos);

    return datos;
}

pub fn consultar_saldos_mensuales<R: RepositorioEventos>(
    repo: &R,
    desde: NaiveDate,
    hasta: NaiveDate,
    hoy: NaiveDate,
) -> Result<DatosPatrimonioMensual, ErrorDominio> {
    let datos = consultar_datos_informes_locales(repo)?;

    calcular_saldos_mensuales(&datos, desde, hasta, hoy)
}

pub fn consultar_evolucion_mensual<R: RepositorioEventos>(
    repo: &R,
    desde: NaiveDate,
    hasta: NaiveDate,
    hoy: NaiveDate,
) -> Result<DatosEvolucionMensual, ErrorDominio> {
    let datos = consultar_datos_informes_locales(repo)?;

    calcular_evolucion_mensual(&datos, desde, hasta, hoy)
}