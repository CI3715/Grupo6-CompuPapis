use cuentas_claras_dominio::{
    ErrorDominio, FiltroMovimientos, RepositorioEventos, ResultadoMovimientos, filtrar_movimientos,
};

pub fn consultar_movimientos_locales<R: RepositorioEventos>(
    repo: &R,
    filtro: &FiltroMovimientos,
) -> Result<ResultadoMovimientos, ErrorDominio> {
    let libro = repo.obtener_eventos();

    match libro {
        Err(_) => Err(ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer el libro.",
        )),
        Ok(eventos) => {
            // Tambien leemos los ajustes
            filtrar_movimientos(&eventos, filtro)
        }
    }
}
