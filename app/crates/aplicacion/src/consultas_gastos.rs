use cuentas_claras_dominio::{
    DatosConsultaGastos, ErrorDominio, EventoLibro, FiltroGastos, RepositorioEventos,
    consultar_datos_gastos, reconstruir_datos_gastos,
};

fn leer_libro<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    match repo.obtener_eventos() {
        Ok(datos) => Ok(datos),
        Err(_) => Err(ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer el libro.",
        )),
    }
}

pub fn leer_datos_gastos<R: RepositorioEventos>(
    repo: &R,
) -> Result<DatosConsultaGastos, ErrorDominio> {
    // Aca traemos los gastos sin aplicar los filtros
    let datos = leer_libro(repo)?;
    reconstruir_datos_gastos(&datos)
}

pub fn consultar_datos_gastos_locales<R: RepositorioEventos>(
    repo: &R,
    filtro: &FiltroGastos,
) -> Result<DatosConsultaGastos, ErrorDominio> {
    // Los ajustes pueden ser de otros meses
    let datos = leer_libro(repo)?;
    consultar_datos_gastos(&datos, filtro)
}
