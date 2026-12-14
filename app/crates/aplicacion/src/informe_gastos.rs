//! Caso de uso para consultar el informe jerárquico de gastos por categoría.

use crate::consultas_informes::consultar_gastos_por_categoria;
use crate::gasto_mensual::RepositorioValoracionesGasto;
use chrono::Local;
use cuentas_claras_dominio::{
    Cuenta, ErrorDominio, ErrorGastoMensual, ErrorInformeGastos, EventoLibro, GastoVigenteLibro,
    InformeGastosPorCategoria, Moneda, RangoFechasInforme, Reloj, RepositorioEventos,
    TasaAplicadaGasto, TasaCambio, buscar_moneda_en, construir_informe_gastos_por_categoria,
    ejecutar_listar_cuentas, ejecutar_listar_monedas, ejecutar_listar_tasas,
    ejecutar_obtener_moneda_base, extraer_gastos_vigentes_del_libro, proyectar_categorias,
    proyectar_presupuestos_en_mes, valorar_gasto_en_fecha,
};
use std::collections::HashMap;

/// Instantánea en memoria para proyectar todo el libro con una sola lectura.
struct InstantaneaEventos {
    eventos: Vec<EventoLibro>,
}

impl RepositorioEventos for InstantaneaEventos {
    fn guardar_evento(&mut self, _evento: &EventoLibro) -> Result<(), String> {
        Err("La instantánea de lectura no permite guardar eventos.".to_string())
    }

    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
        Ok(self.eventos.clone())
    }
}

/// Valida el filtro opcional de cuenta y obtiene su nombre si existe.
fn resolver_cuenta_filtro(
    cuenta_id_opt: Option<&str>,
    cuentas: &[Cuenta],
) -> Result<(Option<String>, Option<String>), ErrorDominio> {
    let cuenta_id = match cuenta_id_opt {
        Some(texto) => texto.trim(),
        None => return Ok((None, None)),
    };

    if cuenta_id.is_empty() {
        return Ok((None, None));
    }

    for cuenta in cuentas {
        if cuenta.id() == cuenta_id {
            return Ok((
                Some(cuenta.id().to_string()),
                Some(cuenta.nombre().to_string()),
            ));
        }
    }

    Err(ErrorInformeGastos::CuentaInexistente.into())
}

/// Consulta y conserva las tasas aplicadas para gastos vigentes del rango.
fn cargar_y_conservar_valoraciones<V: RepositorioValoracionesGasto>(
    gastos_libro: &[GastoVigenteLibro],
    rango: RangoFechasInforme,
    cuenta_id_filtro: Option<&str>,
    moneda_base: &Moneda,
    tasas: &[TasaCambio],
    valoraciones: &mut V,
) -> Result<HashMap<String, TasaAplicadaGasto>, ErrorDominio> {
    let mut tasas_conservadas = HashMap::new();
    let codigo_base = moneda_base.codigo.trim().to_uppercase();

    for gasto in gastos_libro {
        if gasto.fecha < rango.desde || gasto.fecha > rango.hasta {
            continue;
        }
        if gasto.monto_vigente.is_zero() || gasto.monto_vigente.is_sign_negative() {
            continue;
        }
        if let Some(filtro_cuenta) = cuenta_id_filtro
            && gasto.cuenta_id != filtro_cuenta
        {
            continue;
        }

        let encontrada = valoraciones
            .obtener_valoracion(&gasto.movimiento_id, &moneda_base.codigo)
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "almacenamiento",
                    "No se pudo consultar la valoración conservada del gasto.",
                )
            })?;

        if let Some(tasa) = encontrada {
            tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
            continue;
        }

        if gasto.moneda.trim().to_uppercase() == codigo_base {
            continue;
        }

        match valorar_gasto_en_fecha(gasto, &moneda_base.codigo, tasas, None) {
            Ok(valorado) => {
                if let Some(tasa) = valorado.tasa_aplicada {
                    // Guarda la tasa solo la primera vez que se valora el movimiento.
                    valoraciones
                        .guardar_valoracion_si_no_existe(
                            &gasto.movimiento_id,
                            &moneda_base.codigo,
                            &tasa,
                        )
                        .map_err(|_| {
                            ErrorDominio::nuevo(
                                "almacenamiento",
                                "No se pudo guardar la valoración del gasto.",
                            )
                        })?;
                    tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
                }
            }
            // Deja que el dominio reporte las tasas faltantes sin fallar.
            Err(ErrorGastoMensual::TasaFaltante { .. }) => {}
            Err(err) => return Err(err.into()),
        }
    }

    Ok(tasas_conservadas)
}

/// Consulta el informe jerárquico de gastos coordinando tasas conservadas.
pub fn consultar_informe_gastos_por_categoria_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    desde_opt: Option<&str>,
    hasta_opt: Option<&str>,
    cuenta_id_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<InformeGastosPorCategoria, ErrorDominio> {
    let hoy = reloj.ahora().with_timezone(&Local).date_naive();
    let rango = RangoFechasInforme::desde_opciones(desde_opt, hasta_opt, hoy)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))?;
    let snapshot = InstantaneaEventos { eventos };

    let resumen_cuentas = ejecutar_listar_cuentas(&snapshot)?;
    let monedas = ejecutar_listar_monedas(&snapshot)?;
    let moneda_base_codigo = ejecutar_obtener_moneda_base(&snapshot)?;
    let moneda_base = buscar_moneda_en(&moneda_base_codigo, &monedas)?;
    let mut tasas = ejecutar_listar_tasas(&snapshot)?;
    // Invierte el orden descendente para conservar la última tasa del día.
    tasas.reverse();

    let categorias = proyectar_categorias(&snapshot.eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&snapshot.eventos)?;

    let (cuenta_id_filtro, cuenta_nombre) =
        resolver_cuenta_filtro(cuenta_id_opt, &resumen_cuentas.cuentas)?;

    let presupuestos_mes = if cuenta_id_filtro.is_none()
        && let Some(mes) = rango.mes_calendario_completo()
    {
        proyectar_presupuestos_en_mes(&snapshot.eventos, mes)?
    } else {
        Vec::new()
    };

    let tasas_conservadas = cargar_y_conservar_valoraciones(
        &gastos_libro,
        rango,
        cuenta_id_filtro.as_deref(),
        &moneda_base,
        &tasas,
        valoraciones,
    )?;

    let informe = construir_informe_gastos_por_categoria(
        rango,
        cuenta_id_filtro.as_deref(),
        cuenta_nombre.as_deref(),
        &moneda_base,
        &monedas,
        &categorias,
        &gastos_libro,
        &tasas,
        &tasas_conservadas,
        &presupuestos_mes,
    )?;

    Ok(informe)
}

/// Consulta el informe jerárquico de gastos usando solo tasas históricas.
pub fn consultar_informe_gastos_por_categoria<R: RepositorioEventos>(
    repo: &R,
    desde_opt: Option<&str>,
    hasta_opt: Option<&str>,
    cuenta_id_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<InformeGastosPorCategoria, ErrorDominio> {
    let hoy = reloj.ahora().with_timezone(&Local).date_naive();
    let rango = RangoFechasInforme::desde_opciones(desde_opt, hasta_opt, hoy)?;

    let datos = consultar_gastos_por_categoria(repo, rango, cuenta_id_opt)?;

    Ok(datos.informe)
}

#[cfg(test)]
mod pruebas;
