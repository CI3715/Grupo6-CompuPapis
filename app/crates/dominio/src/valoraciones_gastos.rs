use crate::{
    ErrorDominio, GastoVigenteLibro, TasaAplicable, TasaCambio,
    buscar_tasa_aplicable, error_libro,
};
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
    gastos: HashMap<String, usize>,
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