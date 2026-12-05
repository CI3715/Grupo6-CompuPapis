//! Casos de uso de presupuestos mensuales por categoría, independientes de Tauri y SQLite.

use chrono::Local;
use cuentas_claras_dominio::{
    DatosPresupuestoCambiado, DatosPresupuestoDefinido, DatosPresupuestoQuitado, ErrorDominio,
    ErrorPresupuesto, EventoLibro, GeneradorId, MesPresupuesto, PresupuestoMensual, Reloj,
    RepositorioEventos, ejecutar_listar_monedas, ejecutar_obtener_moneda_base, momento_causal,
    proyectar_categorias, proyectar_presupuesto_categoria_en_mes, proyectar_presupuestos_en_mes,
    validar_categoria_gasto_para_presupuesto, validar_monto_presupuesto,
    validar_proyeccion_eventos, validar_umbral_aviso,
};
use serde::Serialize;

/// Calcula el mes calendario actual a partir del reloj inyectado.
fn mes_actual(reloj: &impl Reloj) -> MesPresupuesto {
    MesPresupuesto::desde_fecha(reloj.ahora().with_timezone(&Local).date_naive())
}

/// Lee los eventos actuales del repositorio convirtiendo fallos a `ErrorDominio`.
fn leer_eventos<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    repo.obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))
}

/// Valida el libro proyectado y persiste un nuevo evento de presupuesto.
fn guardar_evento_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    tipo: &str,
    datos: impl Serialize,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let mut eventos = leer_eventos(repo)?;
    let momento = momento_causal(reloj.ahora(), &eventos)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo ordenar el evento."))?;
    let datos_json = serde_json::to_string(&datos).map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo preparar el evento de presupuesto.",
        )
    })?;

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: tipo.to_string(),
        momento_registro: momento,
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json,
    };

    // Verifica toda la proyección antes de persistir para evitar un libro inválido.
    eventos.push(evento.clone());
    validar_proyeccion_eventos(&eventos)?;

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo guardar el presupuesto."))
}

/// Define un nuevo presupuesto mensual para una categoría de gasto activa.
#[allow(clippy::too_many_arguments)]
pub fn definir_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    monto_str: &str,
    moneda_str: &str,
    umbral_aviso: Option<u8>,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<PresupuestoMensual, ErrorDominio> {
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base = ejecutar_obtener_moneda_base(repo)?;
    let categorias = proyectar_categorias(&eventos)?;

    let categoria = validar_categoria_gasto_para_presupuesto(categoria_id, &categorias)?;
    let monto = validar_monto_presupuesto(monto_str, moneda_str, &moneda_base, &monedas)?;
    let umbral = validar_umbral_aviso(umbral_aviso)?;
    let mes = mes_actual(reloj);

    if proyectar_presupuesto_categoria_en_mes(&eventos, &categoria.id, mes)?.is_some() {
        return Err(ErrorDominio::nuevo(
            "presupuesto",
            "Ya existe un presupuesto activo para esta categoría; usa la opción de cambiar.",
        ));
    }

    let mes_vigencia = mes.como_texto();
    let datos = DatosPresupuestoDefinido {
        categoria_id: categoria.id.clone(),
        monto: monto.clone(),
        umbral_aviso: umbral,
        mes_vigencia: mes_vigencia.clone(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoDefinido",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )?;

    Ok(PresupuestoMensual {
        categoria_id: categoria.id,
        categoria_nombre: categoria.nombre,
        monto,
        umbral_aviso: umbral,
        vigente_desde: mes_vigencia,
    })
}

/// Cambia monto o umbral de un presupuesto vigente desde el mes actual.
#[allow(clippy::too_many_arguments)]
pub fn cambiar_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    monto_str: &str,
    moneda_str: &str,
    umbral_aviso: Option<u8>,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<PresupuestoMensual, ErrorDominio> {
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base = ejecutar_obtener_moneda_base(repo)?;
    let categorias = proyectar_categorias(&eventos)?;

    let categoria = validar_categoria_gasto_para_presupuesto(categoria_id, &categorias)?;
    let mes = mes_actual(reloj);
    let actual = proyectar_presupuesto_categoria_en_mes(&eventos, &categoria.id, mes)?
        .ok_or(ErrorPresupuesto::PresupuestoInexistente)?;

    // Conserva el umbral vigente cuando el usuario no envía uno nuevo.
    let umbral = match umbral_aviso {
        Some(valor) => validar_umbral_aviso(Some(valor))?,
        None => actual.umbral_aviso,
    };
    let monto = validar_monto_presupuesto(monto_str, moneda_str, &moneda_base, &monedas)?;

    let mes_vigencia = mes.como_texto();
    let datos = DatosPresupuestoCambiado {
        categoria_id: categoria.id.clone(),
        monto: monto.clone(),
        umbral_aviso: umbral,
        mes_vigencia: mes_vigencia.clone(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoCambiado",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )?;

    Ok(PresupuestoMensual {
        categoria_id: categoria.id,
        categoria_nombre: categoria.nombre,
        monto,
        umbral_aviso: umbral,
        vigente_desde: mes_vigencia,
    })
}

/// Quita la vigencia de un presupuesto desde el mes actual conservando su historial.
pub fn quitar_presupuesto<R: RepositorioEventos>(
    repo: &mut R,
    categoria_id: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<(), ErrorDominio> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Err(ErrorPresupuesto::CategoriaVacia.into());
    }

    let eventos = leer_eventos(repo)?;
    let mes = mes_actual(reloj);
    // Consulta solo vigencia activa para permitir quitar presupuestos de categorías archivadas.
    let actual = proyectar_presupuesto_categoria_en_mes(&eventos, id, mes)?
        .ok_or(ErrorPresupuesto::PresupuestoInexistente)?;

    let datos = DatosPresupuestoQuitado {
        categoria_id: actual.categoria_id,
        mes_vigencia: mes.como_texto(),
    };

    guardar_evento_presupuesto(
        repo,
        "PresupuestoQuitado",
        datos,
        dispositivo_id,
        reloj,
        ids,
    )
}

/// Lista los presupuestos activos para el mes indicado o el mes actual.
pub fn listar_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<PresupuestoMensual>, ErrorDominio> {
    let mes = match mes_opt {
        Some(texto) => MesPresupuesto::desde_str(texto)?,
        None => mes_actual(reloj),
    };
    let eventos = leer_eventos(repo)?;
    proyectar_presupuestos_en_mes(&eventos, mes)
}
