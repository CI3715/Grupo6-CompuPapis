use chrono::Local;
use cuentas_claras_dominio::{
    CambioPresupuesto, ErrorDominio, EventoLibro, PresupuestoMensual, Reloj, RepositorioEventos,
    cambios_de_presupuestos, presupuestos_del_mes,
};

fn leer_eventos<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    match repo.obtener_eventos_historial_presupuestos() {
        Ok(datos) => Ok(datos),
        Err(_) => Err(ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer el historial.",
        )),
    }
}

pub fn listar_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<PresupuestoMensual>, ErrorDominio> {
    let fecha = match mes {
        Some(m) => m.to_string(),
        None => {
            let hoy = reloj.ahora().with_timezone(&Local);
            hoy.format("%Y-%m").to_string()
        }
    };

    // El limite puede ser de otro mes
    let datos = leer_eventos(repo)?;

    presupuestos_del_mes(&datos, &fecha)
}

pub fn consultar_historial_presupuestos<R: RepositorioEventos>(
    repo: &R,
    categoria_id: Option<&str>,
    desde: Option<&str>,
    hasta: Option<&str>,
) -> Result<Vec<CambioPresupuesto>, ErrorDominio> {
    let datos = leer_eventos(repo)?;
    // Buscamos que cambios hubo entre esos meses
    cambios_de_presupuestos(&datos, categoria_id, desde, hasta)
}
