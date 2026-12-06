use crate::consultas_gastos::leer_datos_gastos;
use cuentas_claras_dominio::{
    DatosConsultaGastos, ErrorDominio, EventoLibro,
    RepositorioEventos, TasaAplicadaGasto,
    reconstruir_datos_gastos, tasa_para_gasto,
};
use std::collections::HashMap;

pub trait RepositorioValoracionesGasto {
    fn obtener_valoracion(
        &self,
        movimiento_id: &str,
        moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String>;

    fn guardar_valoracion_si_no_existe(
        &mut self,
        movimiento_id: &str,
        moneda_base: &str,
        tasa: &TasaAplicadaGasto,
    ) -> Result<(), String>;

    fn actualizar(&mut self, _eventos: &[EventoLibro]) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
pub struct ValoracionesDelLibro {
    datos: Option<DatosConsultaGastos>,
    indices: HashMap<String, usize>,
}

impl ValoracionesDelLibro {
    fn cargar(&mut self, datos: DatosConsultaGastos) {
        self.indices.clear();

        for (i, gasto) in datos.gastos.iter().enumerate() {
            self.indices.insert(gasto.movimiento_id.clone(), i);
        }

        self.datos = Some(datos);
    }

    pub fn desde_repo<R: RepositorioEventos>(
        repo: &R,
    ) -> Result<Self, ErrorDominio> {
        let datos = leer_datos_gastos(repo)?;
        let mut resp = Self::default();

        resp.cargar(datos);

        Ok(resp)
    }

    pub fn consultar(
        &self,
        movimiento_id: &str,
        moneda_base: Option<&str>,
    ) -> Result<Option<TasaAplicadaGasto>, ErrorDominio> {
        let datos = self.datos.as_ref().ok_or_else(|| {
            ErrorDominio::nuevo(
                "almacenamiento", "No se ha cargado el libro."
            )
        })?;

        let pos = self.indices.get(movimiento_id).ok_or_else(|| {
            ErrorDominio::nuevo(
                "movimiento", "El gasto no existe."
            )
        })?;

        let gasto = &datos.gastos[*pos];
        let base = moneda_base.unwrap_or(&datos.moneda_base);
        let aplicada = tasa_para_gasto(gasto, base, datos)?;

        let inversa = aplicada.inversa;

        match aplicada.tasa {
            Some(t) => Ok(Some(TasaAplicadaGasto {
                tasa_id: t.id,
                origen: t.origen,
                destino: t.destino,
                valor: t.valor,
                fecha: t.fecha,
                inversa,
            })),
            None => Ok(None),
        }
    }
}

impl RepositorioValoracionesGasto for ValoracionesDelLibro {
    fn obtener_valoracion(
        &self,
        movimiento_id: &str,
        moneda_base: &str,
    ) -> Result<Option<TasaAplicadaGasto>, String> {
        match self.consultar(movimiento_id, Some(moneda_base)) {
            Ok(tasa) => Ok(tasa),
            Err(e) if e.campo == "tasa" => Ok(None),
            Err(e) => Err(e.mensaje),
        }
    }

    fn guardar_valoracion_si_no_existe(
        &mut self,
        movimiento_id: &str,
        moneda_base: &str,
        tasa: &TasaAplicadaGasto,
    ) -> Result<(), String> {
        // Buscamos la tasa de gasto
        let guardada = self.obtener_valoracion(
            movimiento_id, moneda_base,
        )?;

        // No hace falta guardar la tasa otra vez
        if guardada.as_ref() == Some(tasa) {
            return Ok(());
        }
        // No dejamos cambiar la tasa original
        Err("La tasa es distinta a la del gasto.".into())
    }

    fn actualizar(
        &mut self,
        eventos: &[EventoLibro],
      // Reconstruimos los gastos con los nuevos eventos
    ) -> Result<(), String> {
        let datos = reconstruir_datos_gastos(eventos)
            .map_err(|e| e.mensaje)?;

        self.cargar(datos);

        Ok(())
    }
}

pub fn consultar_valoracion_gasto<R: RepositorioEventos>(
    repo: &R,
    movimiento_id: &str,
    moneda_base: Option<&str>,
) -> Result<Option<TasaAplicadaGasto>, ErrorDominio> {
    let valoraciones = ValoracionesDelLibro::desde_repo(repo)?;

    valoraciones.consultar(movimiento_id, moneda_base)
}