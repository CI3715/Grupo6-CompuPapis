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
    fin: Option<NaiveDate>,
    alta: usize,
    baja: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct HistorialValoraciones {
    tasas: Vec<RegistroTasa>,
    indices: HashMap<String, usize>,
    por_par: HashMap<String, HashMap<String, Vec<usize>>>,
    movimientos: HashMap<String, usize>,
    fijas: HashMap<String, HashMap<String, String>>,
}

impl HistorialValoraciones {
    pub(crate) fn registrar_tasa(
        &mut self,
        tasa: &TasaCambio,
        orden: usize,
    ) -> Result<(), ErrorDominio> {
        let (fecha, fin) = tasa.periodo().map_err(|_| error_libro())?;

        self.indices.insert(tasa.id.clone(), self.tasas.len());
        // Guardamos donde queda cada tasa segun sus monedas
        self.por_par
            .entry(tasa.origen.clone())
            .or_default()
            .entry(tasa.destino.clone())
            .or_default()
            .push(self.tasas.len());

        self.tasas.push(RegistroTasa {
            tasa: tasa.clone(),
            fecha,
            fin,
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

            return buscar_tasa_aplicable(moneda, base, fecha, std::slice::from_ref(tasa));
        }

        let mut primera: Option<&RegistroTasa> = None;

        // Buscamos la tasa directa y si no la tenemos buscamos la inversa
        for (origen, destino) in [(moneda, base), (base, moneda)] {
            let pares = match self.por_par.get(origen) {
                Some(p) => p,
                None => continue,
            };

            let indices = match pares.get(destino) {
                Some(i) => i,
                None => continue,
            };

            let mut mejor: Option<&RegistroTasa> = None;

            for &i in indices {
                let r = &self.tasas[i];

                // La fecha del movimiento debe estar dentro del periodo
                if r.fecha > fecha || r.fin.is_some_and(|f| fecha > f) {
                    continue;
                }

                if r.alta <= pos {
                    // Vemos si la tasa ya se habia quitado
                    if let Some(baja) = r.baja
                        && baja <= pos
                    {
                        continue;
                    }

                    // Nos quedamos con la tasa mas reciente
                    match mejor {
                        None => mejor = Some(r),
                        Some(t) => {
                            if r.fecha >= t.fecha {
                                mejor = Some(r);
                            }
                        }
                    }
                } else {
                    // Guardamos la primera tasa que se registro despues
                    match primera {
                        None => primera = Some(r),
                        Some(t) => {
                            if r.alta < t.alta {
                                primera = Some(r);
                            }
                        }
                    }
                }
            }

            if let Some(t) = mejor {
                return buscar_tasa_aplicable(moneda, base, fecha, std::slice::from_ref(&t.tasa));
            }
        }

        // Si antes no habia ninguna tasa usamos la primera que conseguimos despues
        if let Some(t) = primera {
            return buscar_tasa_aplicable(moneda, base, fecha, std::slice::from_ref(&t.tasa));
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
            let resultado =
                buscar_tasa_aplicable(moneda, &d.moneda_base, dia, std::slice::from_ref(tasa));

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
    if !eventos.iter().any(|e| {
        matches!(
            e.tipo.as_str(),
            "TasaRegistrada" | "ValoracionGastoFijada" | "ValoracionIngresoFijada"
        )
    }) {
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

#[cfg(test)]
mod pruebas_busqueda_tasas {
    use super::*;

    fn tasa(id: &str, origen: &str, destino: &str, fecha: &str) -> TasaCambio {
        TasaCambio {
            id: id.into(),
            origen: origen.into(),
            destino: destino.into(),
            fecha: fecha.into(),
            valor: Decimal::ONE,
            vigente_hasta: None,
            fuente: "prueba".into(),
        }
    }

    #[test]
    fn conserva_el_orden_de_las_tasas() {
        let mut h = HistorialValoraciones::default();
        let fecha = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();

        h.registrar_movimiento("antes", 1);
        h.registrar_tasa(&tasa("inversa", "USD", "EUR", "2026-10-18"), 2)
            .unwrap();
        h.registrar_tasa(&tasa("directa", "EUR", "USD", "2026-10-15"), 3)
            .unwrap();
        h.registrar_tasa(&tasa("otra", "EUR", "VES", "2026-10-20"), 4)
            .unwrap();
        h.registrar_tasa(&tasa("directa2", "EUR", "USD", "2026-10-15"), 5)
            .unwrap();
        h.registrar_tasa(&tasa("posterior", "EUR", "USD", "2026-10-21"), 6)
            .unwrap();
        h.registrar_movimiento("durante", 7);
        h.retirar_tasa("directa2", 8).unwrap();
        h.retirar_tasa("directa", 9).unwrap();
        h.registrar_movimiento("despues", 10);

        // Si no habia tasa tomamos la primera que se registro despues
        let t = h.buscar_movimiento("antes", "EUR", fecha, "USD").unwrap();
        assert_eq!(t.tasa.unwrap().id, "inversa");
        assert!(t.inversa);

        // La directa tiene mas prioridad y si llegan a empatar usamos la ultima
        let t = h.buscar_movimiento("durante", "EUR", fecha, "USD").unwrap();
        assert_eq!(t.tasa.unwrap().id, "directa2");
        assert!(!t.inversa);

        // Cuando se quitan las directas podemos usar la inversa
        let t = h.buscar_movimiento("despues", "EUR", fecha, "USD").unwrap();
        assert_eq!(t.tasa.unwrap().id, "inversa");
        assert!(t.inversa);

        // Si no hay tasa para el par entonces seguimos avisando que falta
        let e = h
            .buscar_movimiento("despues", "EUR", fecha, "GBP")
            .unwrap_err();
        assert_eq!(e.campo, "tasa");
    }
    #[test]
    fn busca_tasas_dentro_de_su_periodo() {
        let a = tasa("a", "EUR", "USD", "2026-10-10")
            .con_fin_vigencia(Some("2026-10-20"))
            .unwrap();

        let b = tasa("b", "EUR", "USD", "2026-10-15")
            .con_fin_vigencia(Some("2026-10-25"))
            .unwrap();

        let c = tasa("c", "USD", "EUR", "2026-10-26")
            .con_fin_vigencia(Some("2026-10-28"))
            .unwrap();

        let tasas = vec![a, b, c];

        // Guardamos los dias que queremos revisar
        let casos = [
            (10, "a", false),
            (14, "a", false),
            (15, "b", false),
            (20, "b", false),
            (25, "b", false),
            (26, "c", true),
            (28, "c", true),
        ];

        // Vemos que tasa nos sale para cada dia
        for dato in casos {
            let dia = dato.0;
            let fecha = NaiveDate::from_ymd_opt(2026, 10, dia).unwrap();

            let resp = buscar_tasa_aplicable("EUR", "USD", fecha, &tasas).unwrap();
            let encontrada = resp.tasa.unwrap();

            assert_eq!(encontrada.id, dato.1);
            assert_eq!(resp.inversa, dato.2);
        }

        // En estos dias no hay ninguna tasa que nos sirva
        let dias = [9, 29];

        for dia in dias {
            let fecha = NaiveDate::from_ymd_opt(2026, 10, dia).unwrap();
            let resp = buscar_tasa_aplicable("EUR", "USD", fecha, &tasas);

            assert_eq!(resp.unwrap_err().campo, "tasa");
        }
    }

    #[test]
    fn historial_no_usa_tasas_vencidas() {
        let mut h = HistorialValoraciones::default();
        let fecha = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();

        let a = tasa("a", "EUR", "USD", "2026-10-01")
            .con_fin_vigencia(Some("2026-10-10"))
            .unwrap();

        let b = tasa("b", "EUR", "USD", "2026-10-15")
            .con_fin_vigencia(Some("2026-10-19"))
            .unwrap();

        let c = tasa("c", "EUR", "USD", "2026-10-15")
            .con_fin_vigencia(Some("2026-10-25"))
            .unwrap();

        // Guardamos las primeras tasas y el gasto
        h.registrar_tasa(&a, 1).unwrap();
        h.registrar_movimiento("gasto", 2);
        h.registrar_tasa(&b, 3).unwrap();

        // Las 2 tasas ya vencieron para el dia del gasto
        let resp = h.buscar_movimiento("gasto", "EUR", fecha, "USD");

        assert_eq!(resp.unwrap_err().campo, "tasa");

        // Agregamos otra tasa que si nos sirve
        h.registrar_tasa(&c, 4).unwrap();

        let resp = h.buscar_movimiento("gasto", "EUR", fecha, "USD").unwrap();
        let encontrada = resp.tasa.unwrap();

        assert_eq!(encontrada.id, "c");
    }
}
