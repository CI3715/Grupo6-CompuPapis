use crate::{
    ErrorDominio, GastoVigenteLibro, TasaAplicable, TasaCambio,
    buscar_tasa_aplicable, error_libro,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::proyeccion::EstadoCuentaInterno;
use crate::{
    EventoLibro, TipoMovimiento, id_derivado_evento_servidor,
    reconstruir_datos_gastos,
};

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
    gastos: HashMap<String, usize>,
    fijas: HashMap<String, HashMap<String, String>>,
}

impl HistorialValoraciones {
    pub(crate) fn registrar_tasa(
        &mut self,
        tasa: &TasaCambio,
        orden: usize,
    ) -> Result<(), ErrorDominio> {
        let fecha = NaiveDate::parse_from_str(
            &tasa.fecha, "%Y-%m-%d"
        ).map_err(|_| error_libro())?;

        self.indices.insert(tasa.id.clone(), self.tasas.len());

        self.tasas.push(RegistroTasa {
            tasa: tasa.clone(),
            fecha,
            alta: orden,
            baja: None,
        });

        Ok(())
    }

    pub(crate) fn retirar_tasa(
        &mut self,
        id: &str,
        orden: usize,
    ) -> Result<(), ErrorDominio> {
        let pos = self.indices.get(id).ok_or_else(error_libro)?;

        // Dejamos la tasa en el historial aunque ya no este activa
        self.tasas[*pos].baja = Some(orden);

        Ok(())
    }

    pub(crate) fn registrar_gasto(
        &mut self,
        id: &str,
        orden: usize,
    ) {
        self.gastos.insert(id.to_string(), orden);
    }

    pub(crate) fn buscar(
        &self,
        gasto: &GastoVigenteLibro,
        base: &str,
    ) -> Result<TasaAplicable, ErrorDominio> {
        if gasto.moneda == base {
            return Ok(TasaAplicable {
                tasa: None,
                inversa: false,
            });
        }

        let pos = *self.gastos.get(&gasto.movimiento_id)
            .ok_or_else(error_libro)?;
        if let Some(id) = self.fijada(&gasto.movimiento_id, base) {
            let pos = self.indices.get(id).ok_or_else(error_libro)?;
            let tasa = &self.tasas[*pos].tasa;

            return buscar_tasa_aplicable(
                &gasto.moneda, base, gasto.fecha,
                std::slice::from_ref(tasa),
            );
        }
        let mut disponibles = Vec::new();
        let mut primera = None;

        for r in &self.tasas {
            let t = &r.tasa;

            let directa = t.origen == gasto.moneda
                && t.destino == base;

            let inversa = t.destino == gasto.moneda
                && t.origen == base;

            if !directa && !inversa {
                continue;
            }

            if r.fecha > gasto.fecha {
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
            return buscar_tasa_aplicable(
                &gasto.moneda, base, gasto.fecha, &disponibles,
            );
        }

        // Si no habia tasa, tomamos la primera que sirva
        if let Some(t) = primera {
            return buscar_tasa_aplicable(
                &gasto.moneda,
                base,
                gasto.fecha,
                std::slice::from_ref(t),
            );
        }

        buscar_tasa_aplicable(
            &gasto.moneda, base, gasto.fecha, &[],
        )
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
        "La valoracion no coincide con el gasto o la tasa del libro."
    )
}

fn id_fijacion(movimiento: &str, base: &str) -> String {
    // El ID depende del gasto y la moneda base
    let clave = format!("{}:{movimiento}:{base}", movimiento.len());

    id_derivado_evento_servidor(
        "cuentas-claras:valoracion-gasto", &clave
    )
}

pub(crate) fn leer_fijacion(
    datos: &str,
) -> Result<DatosValoracionFijada, ErrorDominio> {
    let d: DatosValoracionFijada = serde_json::from_str(datos)
        .map_err(|_| error_valoracion())?;

    if d.movimiento_id.trim().is_empty()
        || d.moneda_base.trim().is_empty()
        || d.moneda_base != d.moneda_base.trim().to_uppercase()
        || d.tasa_id.trim().is_empty()
    {
        return Err(error_valoracion());
    }

    Ok(d)
}

pub(crate) fn validar_evento_fijacion(
    ev: &EventoLibro,
) -> Result<(), ErrorDominio> {
    let d = leer_fijacion(&ev.datos_json)?;

    if ev.id != id_fijacion(&d.movimiento_id, &d.moneda_base)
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
        if !eventos.iter().any(|e| e.tipo == "ValoracionGastoFijada") {
            return Ok(());
        }

        let mut gastos = HashMap::new();
        // Guardamos la moneda y fecha de cada gastos
        for cta in cuentas.values() {
            for (id, (tipo, _, _, fecha)) in &cta.originales {
                if tipo == &TipoMovimiento::Gasto {
                    gastos.insert(
                        id.as_str(),
                        (cta.moneda.as_str(), fecha.as_str()),
                    );
                }
            }
        }

        let fuentes: HashMap<_, _> = eventos.iter()
            .map(|e| (e.id.as_str(), e))
            .collect();

        for ev in eventos {
            if ev.tipo != "ValoracionGastoFijada" {
                continue;
            }

            validar_evento_fijacion(ev)?;
            let d = leer_fijacion(&ev.datos_json)?;

            let (moneda, fecha) = gastos.get(d.movimiento_id.as_str())
                .copied().ok_or_else(error_valoracion)?;

            let dia = NaiveDate::parse_from_str(fecha, "%Y-%m-%d")
                .map_err(|_| error_valoracion())?;

            let pos = self.indices.get(&d.tasa_id)
                .ok_or_else(error_valoracion)?;

            let tasa = &self.tasas[*pos].tasa;

            let origen = fuentes.get(d.tasa_id.as_str())
                .ok_or_else(error_valoracion)?;

            if moneda == d.moneda_base.as_str()
                || ev.momento_registro != origen.momento_registro
                || ev.dispositivo_origen != origen.dispositivo_origen
            {
                return Err(error_valoracion());
            }

            // Revisamos el par y la fecha aunque la tasa fue eliminada
            buscar_tasa_aplicable(
                moneda,
                &d.moneda_base,
                dia,
                std::slice::from_ref(tasa),
            ).map_err(|_| error_valoracion())?;

            self.fijas.entry(d.movimiento_id).or_default()
                .insert(d.moneda_base, d.tasa_id);
        }

        Ok(())
    }
}

// Creamos las valoraciones que aun no tienen su evento
pub fn fijaciones_faltantes(
    eventos: &[EventoLibro],
) -> Result<Vec<EventoLibro>, ErrorDominio> {
    if !eventos.iter().any(|e| matches!(
        e.tipo.as_str(), "TasaRegistrada" | "ValoracionGastoFijada"
    )) {
        return Ok(Vec::new());
    }

    let datos = reconstruir_datos_gastos(eventos)?;
    let historial = &datos.historial_valoraciones;

    let fuentes: HashMap<_, _> = eventos.iter()
        .map(|e| (e.id.as_str(), e))
        .collect();

    let mut resp = Vec::new();

    for gasto in &datos.gastos {
        for moneda in &datos.monedas {
            let base = moneda.codigo.as_str();

            if gasto.moneda == base
                || historial.fijada(&gasto.movimiento_id, base).is_some()
            {
                continue;
            }

            let tasa = match historial.buscar(gasto, base) {
                Ok(r) => match r.tasa {
                    Some(t) => t,
                    None => continue,
                },
                Err(e) if e.campo == "tasa" => continue,
                Err(e) => return Err(e),
            };

            let origen = fuentes.get(tasa.id.as_str())
                .ok_or_else(error_valoracion)?;

            let d = DatosValoracionFijada {
                movimiento_id: gasto.movimiento_id.clone(),
                moneda_base: base.to_string(),
                tasa_id: tasa.id,
            };

            resp.push(EventoLibro {
                id: id_fijacion(&d.movimiento_id, base),
                tipo: "ValoracionGastoFijada".into(),
                // Usamos los datos de la tasa para no generar eventos distintos
                momento_registro: origen.momento_registro,
                dispositivo_origen: origen.dispositivo_origen.clone(),
                datos_json: serde_json::to_string(&d)
                    .map_err(|_| error_valoracion())?,
            });
        }
    }

    resp.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(resp)
}