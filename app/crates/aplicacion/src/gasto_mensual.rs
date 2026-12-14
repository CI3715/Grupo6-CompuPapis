//! Casos de uso de gasto mensual por categoría y avance de presupuestos.

use chrono::Local;
use cuentas_claras_dominio::{
    CategoriaJerarquica, ErrorDominio, ErrorGastoMensual, EventoLibro, GastoVigenteLibro,
    MesPresupuesto, Moneda, PresupuestoMensual, Reloj, RepositorioEventos,
    ResultadoAvancePresupuesto, ResumenGastoMensual, TasaAplicadaGasto, TasaCambio,
    buscar_moneda_en, calcular_resumen_gasto_mensual, ejecutar_listar_monedas,
    ejecutar_listar_tasas, ejecutar_obtener_moneda_base, evaluar_avance_presupuesto,
    extraer_gastos_vigentes_del_libro, filtrar_gastos_de_categoria_en_mes,
    ids_categoria_con_subcategorias, proyectar_categorias, proyectar_presupuestos_en_mes,
};
use cuentas_claras_dominio::{
    DatosConsultaGastos, reconstruir_datos_gastos, tasa_para_gasto,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Puerto de persistencia para conservar la tasa aplicada a cada gasto.
pub trait RepositorioValoracionesGasto {
    /// Obtiene la tasa conservada para un movimiento y moneda base si existe.
    fn obtener_valoracion(
        &self,
        movimiento_id: &str,
        moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String>;

    /// Guarda la tasa aplicada a un movimiento solo si aún no existía.
    fn guardar_valoracion_si_no_existe(
        &mut self,
        movimiento_id: &str,
        moneda_base: &str,
        tasa: &TasaAplicadaGasto,
    ) -> Result<(), String>;
}

/// Adaptador por defecto que no persiste valoraciones y delega en tasas del libro.
#[derive(Debug, Default, Clone, Copy)]
pub struct SinPersistenciaValoraciones;

impl RepositorioValoracionesGasto for SinPersistenciaValoraciones {
    fn obtener_valoracion(
        &self,
        _movimiento_id: &str,
        _moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String> {
        Ok(None)
    }

    fn guardar_valoracion_si_no_existe(
        &mut self,
        _movimiento_id: &str,
        _moneda_base: &str,
        _tasa: &TasaAplicadaGasto,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// Vista mensual del presupuesto con su gasto acumulado y resultado de avance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvancePresupuestoMensual {
    pub presupuesto: PresupuestoMensual,
    pub gasto: ResumenGastoMensual,
    pub resultado: ResultadoAvancePresupuesto,
}

/// Calcula el mes calendario indicado o el mes actual desde el reloj.
fn resolver_mes(mes_opt: Option<&str>, reloj: &impl Reloj) -> Result<MesPresupuesto, ErrorDominio> {
    match mes_opt {
        Some(texto) => {
            MesPresupuesto::desde_str(texto).map_err(|_| ErrorGastoMensual::MesInvalido.into())
        }
        None => Ok(MesPresupuesto::desde_fecha(
            reloj.ahora().with_timezone(&Local).date_naive(),
        )),
    }
}

/// Lee los eventos del repositorio convirtiendo fallos a error de dominio.
fn leer_eventos<R: RepositorioEventos>(repo: &R) -> Result<Vec<EventoLibro>, ErrorDominio> {
    repo.obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("almacenamiento", "No se pudo consultar el libro."))
}

/// Obtiene las tasas vigentes respetando el orden ascendente e inserción del libro.
fn obtener_tasas_ordenadas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let mut tasas = ejecutar_listar_tasas(repo)?;
    // Revierte el orden descendente para que la última tasa del día prevalezca.
    tasas.reverse();
    Ok(tasas)
}

/// Calcula el resumen mensual de una categoría coordinando tasas conservadas.
#[allow(clippy::too_many_arguments)]
fn valorar_categoria_en_mes<V: RepositorioValoracionesGasto>(
    categoria_id: &str,
    mes: MesPresupuesto,
    moneda_objetivo: &Moneda,
    monedas: &[Moneda],
    categorias: &[CategoriaJerarquica],
    gastos_libro: &[GastoVigenteLibro],
    tasas: &[TasaCambio],
    valoraciones: &mut V,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let (categoria, ids) = ids_categoria_con_subcategorias(categoria_id, categorias)?;
    let gastos_mes = filtrar_gastos_de_categoria_en_mes(gastos_libro, mes, &ids);

    let mut tasas_conservadas: HashMap<String, TasaAplicadaGasto> = HashMap::new();
    for gasto in &gastos_mes {
        let encontrada = valoraciones
            .obtener_valoracion(&gasto.movimiento_id, &moneda_objetivo.codigo)
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "almacenamiento",
                    "No se pudo consultar la valoración conservada del gasto.",
                )
            })?;
        if let Some(tasa) = encontrada {
            tasas_conservadas.insert(gasto.movimiento_id.clone(), tasa);
        }
    }

    let resumen = calcular_resumen_gasto_mensual(
        &categoria,
        mes,
        moneda_objetivo,
        monedas,
        &gastos_mes,
        tasas,
        &tasas_conservadas,
    )?;

    for valorado in &resumen.detalle {
        if !tasas_conservadas.contains_key(&valorado.movimiento_id)
            && let Some(tasa) = &valorado.tasa_aplicada
        {
            // Guarda la tasa solo la primera vez que se valora el movimiento.
            valoraciones
                .guardar_valoracion_si_no_existe(
                    &valorado.movimiento_id,
                    &moneda_objetivo.codigo,
                    tasa,
                )
                .map_err(|_| {
                    ErrorDominio::nuevo(
                        "almacenamiento",
                        "No se pudo guardar la valoración del gasto.",
                    )
                })?;
        }
    }

    Ok(resumen)
}

/// Consulta el gasto mensual de una categoría coordinando tasas conservadas.
pub fn consultar_gasto_mensual_categoria_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    categoria_id: &str,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let monedas = ejecutar_listar_monedas(repo)?;
    let moneda_base_codigo = ejecutar_obtener_moneda_base(repo)?;
    let moneda_base = buscar_moneda_en(&moneda_base_codigo, &monedas)?;
    let categorias = proyectar_categorias(&eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&eventos)?;
    let tasas = obtener_tasas_ordenadas(repo)?;

    valorar_categoria_en_mes(
        categoria_id,
        mes,
        &moneda_base,
        &monedas,
        &categorias,
        &gastos_libro,
        &tasas,
        valoraciones,
    )
}

pub(crate) fn valorar_categoria_del_libro(
    categoria_id: &str,
    mes: MesPresupuesto,
    moneda: &Moneda,
    datos: &DatosConsultaGastos,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let (categoria, ids) =
        ids_categoria_con_subcategorias(categoria_id, &datos.categorias)?;

    // Nos quedamos con los gastos de la categoria y sus subcategorias
    let gastos = filtrar_gastos_de_categoria_en_mes(&datos.gastos, mes, &ids);
    let mut tasas = HashMap::new();

    for gasto in &gastos {
        // Buscamos la tasa que corresponde a la fecha de este gasto
        let resp = match tasa_para_gasto(gasto, &moneda.codigo, datos) {
            Ok(t) => t,
            Err(e) => {
                // Si falta una tasa seguimos revisando los demas gastos
                if e.campo == "tasa" {
                    continue;
                }

                return Err(e);
            }
        };

        if let Some(t) = resp.tasa {
            let aplicada = TasaAplicadaGasto {
                tasa_id: t.id,
                origen: t.origen,
                destino: t.destino,
                valor: t.valor,
                fecha: t.fecha,
                inversa: resp.inversa,
            };

            tasas.insert(gasto.movimiento_id.clone(), aplicada);
        }
    }

    // No buscamos otras tasas porque podriamos cambiar el valor de un gasto viejo
    let resp = calcular_resumen_gasto_mensual(
        &categoria,
        mes,
        moneda,
        &datos.monedas,
        &gastos,
        &[],
        &tasas,
    )?;

    Ok(resp)
}

/// Consulta el gasto mensual de una categoría usando solo tasas históricas.
pub fn consultar_gasto_mensual_categoria<R: RepositorioEventos>(
    repo: &R,
    categoria_id: &str,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<ResumenGastoMensual, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;

    // Leemos los gastos junto a las tasas que ya tenian
    let eventos = leer_eventos(repo)?;
    let datos = reconstruir_datos_gastos(&eventos)?;

    let moneda = buscar_moneda_en(&datos.moneda_base, &datos.monedas)?;

    valorar_categoria_del_libro(categoria_id, mes, &moneda, &datos)
}

/// Consulta el avance mensual de los presupuestos coordinando tasas conservadas.
pub fn consultar_avance_presupuestos_mes_con_valoraciones<
    R: RepositorioEventos,
    V: RepositorioValoracionesGasto,
>(
    repo: &R,
    valoraciones: &mut V,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<AvancePresupuestoMensual>, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let presupuestos = proyectar_presupuestos_en_mes(&eventos, mes)?;
    if presupuestos.is_empty() {
        return Ok(Vec::new());
    }

    let monedas = ejecutar_listar_monedas(repo)?;
    let categorias = proyectar_categorias(&eventos)?;
    let gastos_libro = extraer_gastos_vigentes_del_libro(&eventos)?;
    let tasas = obtener_tasas_ordenadas(repo)?;

    let mut avances = Vec::new();
    for presupuesto in presupuestos {
        let moneda_presupuesto = buscar_moneda_en(presupuesto.monto.moneda(), &monedas)?;
        let gasto = valorar_categoria_en_mes(
            &presupuesto.categoria_id,
            mes,
            &moneda_presupuesto,
            &monedas,
            &categorias,
            &gastos_libro,
            &tasas,
            valoraciones,
        )?;

        // Delega la clasificación exacta y el manejo de tasas faltantes al dominio.
        let resultado = evaluar_avance_presupuesto(&presupuesto, &gasto, &moneda_presupuesto)?;

        avances.push(AvancePresupuestoMensual {
            presupuesto,
            gasto,
            resultado,
        });
    }

    Ok(avances)
}

/// Revisa el avance mensual de los presupuestos usando solo tasas históricas.
pub fn consultar_avance_presupuestos_mes<R: RepositorioEventos>(
    repo: &R,
    mes_opt: Option<&str>,
    reloj: &impl Reloj,
) -> Result<Vec<AvancePresupuestoMensual>, ErrorDominio> {
    let mes = resolver_mes(mes_opt, reloj)?;
    let eventos = leer_eventos(repo)?;
    let presupuestos = proyectar_presupuestos_en_mes(&eventos, mes)?;

    // Si no tenemos presupuestos salimos de una vez
    if presupuestos.is_empty() {
        return Ok(Vec::new());
    }

    // Sacamos los datos de los gastos
    let datos = reconstruir_datos_gastos(&eventos)?;
    let mut resp = Vec::new();

    for p in presupuestos {
        // Buscamos la moneda que se uso para ese presupuesto
        let moneda = buscar_moneda_en(p.monto.moneda(), &datos.monedas)?;
        let gasto = valorar_categoria_del_libro(&p.categoria_id, mes, &moneda, &datos)?;

        // Vemos cuanto se ha gastado hasta ahora
        let avance = evaluar_avance_presupuesto(&p, &gasto, &moneda)?;

        let resultado = AvancePresupuestoMensual {
            presupuesto: p,
            gasto,
            resultado: avance,
        };

        resp.push(resultado);
    }

    Ok(resp)
}

#[cfg(test)]
mod pruebas;
