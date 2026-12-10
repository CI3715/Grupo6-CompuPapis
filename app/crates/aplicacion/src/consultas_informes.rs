use cuentas_claras_dominio::{
    DatosEvolucionMensual, DatosGastosPorCategoria, DatosInformes, DatosPatrimonioMensual,
    ErrorDominio, FiltroInforme, RangoFechasInforme, RepositorioEventos,
    calcular_evolucion_mensual, calcular_evolucion_mensual_filtrada,
    calcular_gastos_por_categoria, calcular_saldos_mensuales,
    calcular_saldos_mensuales_filtrados, reconstruir_datos_informes,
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

pub fn consultar_gastos_por_categoria<R: RepositorioEventos>(
    repo: &R,
    rango: RangoFechasInforme,
    cuenta_id: Option<&str>,
) -> Result<DatosGastosPorCategoria, ErrorDominio> {
    let datos = consultar_datos_informes_locales(repo)?;

    calcular_gastos_por_categoria(&datos, rango, cuenta_id)
}

pub fn consultar_saldos_mensuales_filtrados<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<DatosPatrimonioMensual, ErrorDominio> {

    let filtro = FiltroInforme::desde_opciones(desde, hasta, cuenta_id, hoy)?;

    // Leemos el libro
    let datos = consultar_datos_informes_locales(repo)?;

    // Sacamos los saldos de cada mes
    let resp = calcular_saldos_mensuales_filtrados(&datos, &filtro);

    return resp;
}

pub fn consultar_evolucion_mensual_filtrada<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<DatosEvolucionMensual, ErrorDominio> {

    let filtro = FiltroInforme::desde_opciones_mensuales(desde, hasta, cuenta_id, hoy)?;
    let datos = consultar_datos_informes_locales(repo)?;

    // Sacamos los ingresos y gastos de cada mes
    let resp = calcular_evolucion_mensual_filtrada(&datos, &filtro);

    return resp;
}

pub fn consultar_gastos_por_categoria_filtrados<R: RepositorioEventos>(
    repo: &R,
    desde: Option<&str>,
    hasta: Option<&str>,
    cuenta_id: Option<&str>,
    hoy: NaiveDate,
) -> Result<DatosGastosPorCategoria, ErrorDominio> {

    let filtro = FiltroInforme::desde_opciones_mensuales(desde, hasta, cuenta_id, hoy)?;
    let datos = consultar_datos_informes_locales(repo)?;

    let rango = filtro.rango();
    let cuenta = filtro.cuenta_id();

    // Usamos la consulta de gastos que ya teniamos
    let resp = calcular_gastos_por_categoria(&datos, rango, cuenta);

    return resp;
}