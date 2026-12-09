use cuentas_claras_dominio::{
    DatosInformes, ErrorDominio, RepositorioEventos, reconstruir_datos_informes,
};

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