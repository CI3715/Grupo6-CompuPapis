use crate::{DatosInformes, ErrorDominio, ErrorInformeGastos, RangoFechasInforme};
use chrono::{Datelike, NaiveDate};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltroInforme {
    rango: RangoFechasInforme,
    cuenta_id: Option<String>,
}

impl FiltroInforme {
    pub fn nuevo(
        rango: RangoFechasInforme,
        cuenta_id: Option<&str>,
        hoy: NaiveDate,
    ) -> Result<Self, ErrorDominio> {
        // Revisamos que las fechas sean validas
        if rango.desde > rango.hasta {
            return Err(ErrorDominio::nuevo(
                "desde",
                "La fecha inicial es mayor que la final.",
            ));
        }

        if rango.hasta > hoy {
            return Err(ErrorDominio::nuevo(
                "hasta",
                "La fecha no puede ser futura.",
            ));
        }

        if rango.desde.year() < 1 || rango.hasta.year() > 9999 {
            return Err(ErrorDominio::nuevo("fecha", "Rango de fechas no válido."));
        }

        // Si no se elige una cuenta tomamos todas
        let mut cuenta = None;

        if let Some(id) = cuenta_id {
            let id = id.trim();

            if !id.is_empty() {
                cuenta = Some(id.to_string());
            }
        }

        return Ok(Self {
            rango,
            cuenta_id: cuenta,
        });
    }

    pub fn desde_opciones(
        desde: Option<&str>,
        hasta: Option<&str>,
        cuenta_id: Option<&str>,
        hoy: NaiveDate,
    ) -> Result<Self, ErrorDominio> {
        let mut rango = RangoFechasInforme::desde_opciones(desde, hasta, hoy)?;

        // Si no nos dan fechas consultamos el mes hasta hoy
        if desde.is_none() && hasta.is_none() {
            rango.hasta = hoy;
        }

        return Self::nuevo(rango, cuenta_id, hoy);
    }

    pub fn desde_opciones_mensuales(
        desde: Option<&str>,
        hasta: Option<&str>,
        cuenta_id: Option<&str>,
        hoy: NaiveDate,
    ) -> Result<Self, ErrorDominio> {
        // Si nos pasan las fechas usamos esas
        if desde.is_some() || hasta.is_some() {
            return Self::desde_opciones(desde, hasta, cuenta_id, hoy);
        }

        let mut anio = hoy.year();
        let mut mes = hoy.month();

        // Nos devolvemos 11 meses porque tambien contamos el actual
        for _ in 0..11 {
            if mes == 1 {
                if anio == 1 {
                    break;
                }

                mes = 12;
                anio -= 1;
            } else {
                mes -= 1;
            }
        }

        // Tomamos el primer dia de ese mes
        let inicio = match NaiveDate::from_ymd_opt(anio, mes, 1) {
            Some(f) => f,
            None => return Err(ErrorDominio::nuevo("desde", "Rango de fechas no válido.")),
        };

        // Armamos el rango hasta el dia de hoy
        let rango = RangoFechasInforme {
            desde: inicio,
            hasta: hoy,
        };

        Self::nuevo(rango, cuenta_id, hoy)
    }

    pub fn rango(&self) -> RangoFechasInforme {
        return self.rango;
    }

    pub fn cuenta_id(&self) -> Option<&str> {
        return self.cuenta_id.as_deref();
    }

    pub fn incluye_cuenta(&self, id: &str) -> bool {
        if let Some(cuenta) = self.cuenta_id() {
            return cuenta == id;
        }

        return true;
    }

    pub fn incluye_fecha(&self, fecha: NaiveDate) -> bool {
        return fecha >= self.rango.desde && fecha <= self.rango.hasta;
    }

    pub fn validar_cuenta(&self, datos: &DatosInformes) -> Result<(), ErrorDominio> {
        // Buscamos la cuenta que eligio el usuario
        if let Some(id) = self.cuenta_id() {
            for cta in &datos.cuentas {
                if cta.id == id {
                    return Ok(());
                }
            }

            return Err(ErrorInformeGastos::CuentaInexistente.into());
        }

        return Ok(());
    }
}
