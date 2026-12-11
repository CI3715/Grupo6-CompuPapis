use cuentas_claras_dominio::{
    DatosTransferenciaRegistrada, ErrorDominio, EventoLibro, GeneradorId, Reloj,
    RepositorioEventos, momento_causal, validar_proyeccion_eventos,
};

pub fn registrar_transferencia_local<R: RepositorioEventos>(
    repo: &mut R,
    datos: DatosTransferenciaRegistrada,
    dispositivo: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<String, ErrorDominio> {
    // Chequeamos que la fecha no sea futura antes de guardar
    let hoy = reloj.ahora().with_timezone(&chrono::Local).date_naive();
    cuentas_claras_dominio::validar_fecha_movimiento(&datos.fecha, hoy)?;
    let mut eventos = repo
        .obtener_eventos()
        .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;

    let momento = momento_causal(reloj.ahora(), &eventos)
        .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "TransferenciaRegistrada".into(),
        momento_registro: momento,
        dispositivo_origen: dispositivo.to_string(),
        datos_json: serde_json::to_string(&datos).map_err(|_| {
            ErrorDominio::nuevo("transferencia", "No se pudo armar la transferencia.")
        })?,
    };

    // Revisamos las 2 cuentas antes de guardar el evento
    eventos.push(evento.clone());

    validar_proyeccion_eventos(&eventos)?;

    repo.guardar_evento_local(&evento)
        .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;

    Ok(evento.id)
}
