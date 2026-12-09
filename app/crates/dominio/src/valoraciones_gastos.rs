use crate::proyeccion::EstadoCuentaInterno;
use crate::{
    ErrorDominio, GastoVigenteLibro, TasaAplicable, TasaCambio, buscar_tasa_aplicable, error_libro,
};
use crate::{EventoLibro, TipoMovimiento, id_derivado_evento_servidor, proyectar_libro};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TasaAplicadaGasto {
    pub tasa_id: String,
    pub origen: String,
    pub destino: String,
    pub valor: Decimal,
    pub fecha: String,
    pub inversa: bool,
}

#[derive(Debug, Clone)]
struct RegistroTasa {
    tasa: TasaCambio,
    fecha: NaiveDate,
    alta: usize,
    baja: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct HistorialValoraciones {
    tasas: Vec<RegistroTasa>,
    indices: HashMap<String, usize>,
    movimientos: HashMap<String, usize>,
    fijas: HashMap<String, HashMap<String, String>>,
}

impl HistorialValoraciones {
    pub(crate) fn registrar_tasa(
        &mut self,
        tasa: &TasaCambio,
        orden: usize,
    ) -> Result<(), ErrorDominio> {
        let fecha =
            NaiveDate::parse_from_str(&tasa.fecha, "%Y-%m-%d").map_err(|_| error_libro())?;

        self.indices.insert(tasa.id.clone(), self.tasas.len());

        self.tasas.push(RegistroTasa {
            tasa: tasa.clone(),
            fecha,
            alta: orden,
            baja: None,
        });

        Ok(())
    }

    pub(crate) fn retirar_tasa(&mut self, id: &str, orden: usize) -> Result<(), ErrorDominio> {
        let pos = self.indices.get(id).ok_or_else(error_libro)?;

        // Dejamos la tasa en el historial aunque ya no este activa
        self.tasas[*pos].baja = Some(orden);

        Ok(())
    }


    pub(crate) fn registrar_movimiento(&mut self, id: &str, orden: usize) {
        self.movimientos.insert(id.to_string(), orden);
    }

    pub(crate) fn buscar(
        &self,
        gasto: &GastoVigenteLibro,
        base: &str,
    ) -> Result<TasaAplicable, ErrorDominio> {
        self.buscar_movimiento(&gasto.movimiento_id, &gasto.moneda, gasto.fecha, base)
    }

    pub(crate) fn buscar_movimiento(
        &self,
        movimiento_id: &str,
        moneda: &str,
        fecha: NaiveDate,
        base: &str,
    ) -> Result<TasaAplicable, ErrorDominio> {
        if moneda == base {
            return Ok(TasaAplicable {
                tasa: None,
                inversa: false,
            });
        }

        let pos = *self
            .movimientos
            .get(movimiento_id)
            .ok_or_else(error_libro)?;
        if let Some(id) = self.fijada(movimiento_id, base) {
            let pos = self.indices.get(id).ok_or_else(error_libro)?;
            let tasa = &self.tasas[*pos].tasa;

            return buscar_tasa_aplicable(
                moneda,
                base,
                fecha,
                std::slice::from_ref(tasa),
            );
        }
        let mut disponibles = Vec::new();
        let mut primera = None;

        for r in &self.tasas {
            let t = &r.tasa;

            let directa = t.origen == moneda && t.destino == base;

            let inversa = t.destino == moneda && t.origen == base;

            if !directa && !inversa {
                continue;
            }

            if r.fecha > fecha {
                continue;
            }

            // Revisamos las tasas que habia en ese momento
            if r.alta <= pos {
                let activa = match r.baja {
                    Some(b) => b > pos,
                    None => true,
                };

                if activa {
                    disponibles.push(t.clone());
                }
            } else if primera.is_none() {
                primera = Some(t);
            }
        }

        if !disponibles.is_empty() {
            return buscar_tasa_aplicable(moneda, base, fecha, &disponibles);
        }

        // Si no habia tasa, tomamos la primera que sirva
        if let Some(t) = primera {
            return buscar_tasa_aplicable(
                moneda,
                base,
                fecha,
                std::slice::from_ref(t),
            );
        }

        buscar_tasa_aplicable(moneda, base, fecha, &[])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DatosValoracionFijada {
    movimiento_id: String,
    moneda_base: String,
    tasa_id: String,
}

fn error_valoracion() -> ErrorDominio {
    ErrorDominio::nuevo(
        "valoracion",
        "La valoracion no coincide con el movimiento o la tasa del libro.",
    )
}

fn tipo_fijacion(tipo: &TipoMovimiento) -> &str {
    match tipo {
        TipoMovimiento::Ingreso => "ValoracionIngresoFijada",
        TipoMovimiento::Gasto => "ValoracionGastoFijada",
    }
}

fn id_fijacion(tipo: &str, movimiento: &str, base: &str) -> String {
    let clave = format!("{}:{movimiento}:{base}", movimiento.len());

    // Conservamos los ids de las valoraciones de gastos anteriores
    let prefijo = if tipo == "ValoracionIngresoFijada" {
        "cuentas-claras:valoracion-ingreso"
    } else {
        "cuentas-claras:valoracion-gasto"
    };

    id_derivado_evento_servidor(prefijo, &clave)
}

pub(crate) fn leer_fijacion(datos: &str) -> Result<DatosValoracionFijada, ErrorDominio> {
    let d: DatosValoracionFijada = serde_json::from_str(datos).map_err(|_| error_valoracion())?;

    if d.movimiento_id.trim().is_empty()
        || d.moneda_base.trim().is_empty()
        || d.moneda_base != d.moneda_base.trim().to_uppercase()
        || d.tasa_id.trim().is_empty()
    {
        return Err(error_valoracion());
    }

    Ok(d)
}

pub(crate) fn validar_evento_fijacion(ev: &EventoLibro) -> Result<(), ErrorDominio> {
    let d = leer_fijacion(&ev.datos_json)?;

    if ev.id != id_fijacion(&ev.tipo, &d.movimiento_id, &d.moneda_base)
        || ev.dispositivo_origen.trim().is_empty()
    {
        return Err(error_valoracion());
    }

    Ok(())
}

impl HistorialValoraciones {
    fn fijada(&self, movimiento: &str, base: &str) -> Option<&str> {
        self.fijas.get(movimiento)?.get(base).map(String::as_str)
    }

    pub(crate) fn cargar_fijaciones(
        &mut self,
        eventos: &[EventoLibro],
        cuentas: &HashMap<String, EstadoCuentaInterno>,
    ) -> Result<(), ErrorDominio> {

        let mut hay_valoraciones = false;

        for ev in eventos {
            if ev.tipo == "ValoracionGastoFijada" || ev.tipo == "ValoracionIngresoFijada" {
                hay_valoraciones = true;
                break;
            }
        }

        if !hay_valoraciones {
            return Ok(());
        }

        let mut movs = HashMap::new();

        // Guardamos los datos de los movimientos originales
        for cta in cuentas.values() {
            for (id, (tipo, _, _, fecha)) in &cta.originales {
                movs.insert(id.as_str(), (cta.moneda.as_str(), fecha.as_str(), tipo));
            }
        }

        let mut fuentes = HashMap::new();

        for ev in eventos {
            fuentes.insert(ev.id.as_str(), ev);
        }

        // Revisamos las valoraciones que hay en el libro
        for ev in eventos {
            if ev.tipo != "ValoracionGastoFijada" && ev.tipo != "ValoracionIngresoFijada" {
                continue;
            }

            validar_evento_fijacion(ev)?;

            let d = leer_fijacion(&ev.datos_json)?;

            let (moneda, fecha, tipo) = match movs.get(d.movimiento_id.as_str()) {
                Some(dato) => *dato,
                None => return Err(error_valoracion()),
            };

            // Revisamos si corresponde a un ingreso o a un gasto
            if ev.tipo != tipo_fijacion(tipo) {
                return Err(error_valoracion());
            }

            let dia = match NaiveDate::parse_from_str(fecha, "%Y-%m-%d") {
                Ok(f) => f,
                Err(_) => return Err(error_valoracion()),
            };

            let pos = match self.indices.get(&d.tasa_id) {
                Some(i) => *i,
                None => return Err(error_valoracion()),
            };

            let tasa = &self.tasas[pos].tasa;

            let origen = match fuentes.get(d.tasa_id.as_str()) {
                Some(e) => e,
                None => return Err(error_valoracion()),
            };

            // Comprobamos que se mantengan los datos de la tasa
            if moneda == d.moneda_base.as_str()
                || ev.momento_registro != origen.momento_registro
                || ev.dispositivo_origen != origen.dispositivo_origen
            {
                return Err(error_valoracion());
            }

            // La tasa puede haber sido eliminada pero igual debemos conservarla
            let resultado = buscar_tasa_aplicable(
                moneda, &d.moneda_base, dia, std::slice::from_ref(tasa),
            );

            if resultado.is_err() {
                return Err(error_valoracion());
            }

            self.fijas
                .entry(d.movimiento_id)
                .or_default()
                .insert(d.moneda_base, d.tasa_id);
        }

        Ok(())
    }
}

// Creamos las valoraciones que aun no tienen su evento
pub fn fijaciones_faltantes(eventos: &[EventoLibro]) -> Result<Vec<EventoLibro>, ErrorDominio> {
    if !eventos
        .iter()
        .any(|e| matches!(e.tipo.as_str(), "TasaRegistrada" | "ValoracionGastoFijada" | "ValoracionIngresoFijada"))
    {
        return Ok(Vec::new());
    }

    let libro = proyectar_libro(eventos)?;
    let historial = &libro.historial_valoraciones;

    let fuentes: HashMap<_, _> = eventos.iter().map(|e| (e.id.as_str(), e)).collect();

    let mut resp = Vec::new();

    // Recorremos los ingresos y gastos sin tomar los ajustes por separado
    for cta in libro.cuentas.values() {
        for (id, (tipo, _, _, fecha)) in &cta.originales {
            let dia = NaiveDate::parse_from_str(fecha, "%Y-%m-%d").map_err(|_| error_libro())?;
            let tipo_evento = tipo_fijacion(tipo);

            for moneda in &libro.monedas {
                let base = moneda.codigo.as_str();

                // Si ya tiene una tasa guardada no la cambiamos
                if cta.moneda == base || historial.fijada(id, base).is_some() {
                    continue;
                }

                // Si falta una tasa dejamos pendiente la valoracion
                let tasa = match historial.buscar_movimiento(id, &cta.moneda, dia, base) {
                    Ok(r) => match r.tasa {
                        Some(t) => t,
                        None => continue,
                    },
                    Err(e) if e.campo == "tasa" => continue,
                    Err(e) => return Err(e),
                };

                let origen = fuentes.get(tasa.id.as_str()).ok_or_else(error_valoracion)?;

                let d = DatosValoracionFijada {
                    movimiento_id: id.clone(),
                    moneda_base: base.to_string(),
                    tasa_id: tasa.id,
                };

                // Usamos los datos de la tasa para que el evento sea el mismo
                resp.push(EventoLibro {
                    id: id_fijacion(tipo_evento, id, base),
                    tipo: tipo_evento.to_string(),
                    momento_registro: origen.momento_registro,
                    dispositivo_origen: origen.dispositivo_origen.clone(),
                    datos_json: serde_json::to_string(&d).map_err(|_| error_valoracion())?,
                });
            }
        }
    }

    resp.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(resp)
}
