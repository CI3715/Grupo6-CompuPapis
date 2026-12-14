use super::*;

// ==========================================
// CASOS DE USO
// ==========================================
#[allow(clippy::too_many_arguments)]
pub fn ejecutar_crear_cuenta_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    moneda_str: &str,
    saldo_inicial_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<Cuenta, ErrorDominio> {
    let nombre_limpio = nombre.trim();
    if nombre_limpio.is_empty() {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "El nombre de la cuenta no puede estar vacío.",
        ));
    }

    let tipo = TipoCuenta::desde_str(tipo_str)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el almacenamiento local."))?;

    let proyeccion = proyectar_libro(&eventos)?;

    // Busca en el catálogo proyectado para permitir cuentas con monedas propias
    let moneda = buscar_moneda_en(moneda_str, &proyeccion.monedas)?;

    let monto_inicial =
        Monto::desde_str_con_moneda(saldo_inicial_str, &moneda, "saldo_inicial", true)?;

    if proyeccion
        .cuentas
        .values()
        .any(|c| c.nombre.to_lowercase() == nombre_limpio.to_lowercase())
    {
        return Err(ErrorDominio::nuevo(
            "nombre",
            "Ya existe una cuenta con ese nombre.",
        ));
    }

    validar_efecto_subtotal(
        &proyeccion,
        monto_inicial.moneda(),
        monto_inicial.cantidad(),
    )?;
    let cuenta_id = ids.nuevo_id();
    // Guardamos el instante y el dia en el que se creo la cuenta
    let ahora = reloj.ahora();
    let datos = DatosCuentaCreada {
        cuenta_id: cuenta_id.clone(),
        nombre: nombre_limpio.to_string(),
        tipo: tipo.clone(),
        saldo_inicial: monto_inicial.clone(),
        fecha_creacion: Some(ahora.with_timezone(&Local).date_naive()),
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "CuentaCreada".to_string(),
        momento_registro: ahora,
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento).map_err(|_| {
        ErrorDominio::nuevo("general", "No se pudo guardar la cuenta en el dispositivo.")
    })?;

    Ok(Cuenta::nueva(
        cuenta_id,
        nombre_limpio.to_string(),
        tipo,
        monto_inicial.moneda().to_string(),
        monto_inicial,
    ))
}

pub fn ejecutar_crear_cuenta<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    moneda_str: &str,
    saldo_inicial_str: &str,
    dispositivo_id: &str,
) -> Result<Cuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_crear_cuenta_con_puertos(
        repo,
        nombre,
        tipo_str,
        moneda_str,
        saldo_inicial_str,
        dispositivo_id,
        &reloj,
        &ids,
    )
}
// Devuelve el catálogo completo de monedas de fábrica y propias
