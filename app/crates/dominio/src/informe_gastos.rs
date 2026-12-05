//! Modelos y validaciones de rangos de fechas y errores para el informe de gastos.

use crate::{ErrorDominio, MesPresupuesto};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errores posibles al validar parámetros o calcular el informe de gastos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorInformeGastos {
    #[error("La fecha inicial debe tener el formato YYYY-MM-DD.")]
    FechaDesdeInvalida,

    #[error("La fecha final debe tener el formato YYYY-MM-DD.")]
    FechaHastaInvalida,

    #[error("Debes indicar tanto la fecha inicial como la fecha final.")]
    RangoIncompleto,

    #[error("La fecha inicial no puede ser posterior a la fecha final.")]
    RangoInvertido,

    #[error("La cuenta seleccionada no existe.")]
    CuentaInexistente,

    #[error("El monto calculado excede el rango decimal permitido.")]
    DesbordamientoDecimal,
}

impl From<ErrorInformeGastos> for ErrorDominio {
    /// Convierte el error del informe en `ErrorDominio` asignando su campo correspondiente.
    fn from(error: ErrorInformeGastos) -> Self {
        let campo = match error {
            ErrorInformeGastos::FechaDesdeInvalida
            | ErrorInformeGastos::RangoIncompleto
            | ErrorInformeGastos::RangoInvertido => "desde",
            ErrorInformeGastos::FechaHastaInvalida => "hasta",
            ErrorInformeGastos::CuentaInexistente => "cuenta",
            ErrorInformeGastos::DesbordamientoDecimal => "monto",
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Rango cerrado de fechas válido para filtrar movimientos del informe de gastos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangoFechasInforme {
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
}

/// Calcula el último día calendario del mes y año indicados.
fn ultimo_dia_del_mes(anio: i32, mes: u32) -> NaiveDate {
    let (siguiente_anio, siguiente_mes) = if mes == 12 {
        (anio + 1, 1)
    } else {
        (anio, mes + 1)
    };
    let primer_dia_siguiente = NaiveDate::from_ymd_opt(siguiente_anio, siguiente_mes, 1)
        .expect("fecha válida para el primer día del mes siguiente");
    primer_dia_siguiente
        .pred_opt()
        .expect("fecha válida para el último día del mes")
}

/// Parsea una fecha estricta con formato `YYYY-MM-DD`.
fn parsear_fecha_iso(texto: &str) -> Option<NaiveDate> {
    let limpio = texto.trim();
    let bytes = limpio.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }

    for (indice, byte) in bytes.iter().enumerate() {
        if indice == 4 || indice == 7 {
            continue;
        }
        if !byte.is_ascii_digit() {
            return None;
        }
    }

    NaiveDate::parse_from_str(limpio, "%Y-%m-%d").ok()
}

impl RangoFechasInforme {
    /// Devuelve el rango del mes en curso según la fecha actual.
    pub fn mes_en_curso(hoy: NaiveDate) -> Self {
        let desde =
            NaiveDate::from_ymd_opt(hoy.year(), hoy.month(), 1).expect("primer día de mes válido");
        let hasta = ultimo_dia_del_mes(hoy.year(), hoy.month());
        Self { desde, hasta }
    }

    /// Construye y valida el rango de fechas desde entradas opcionales o usa el mes actual.
    pub fn desde_opciones(
        desde_opt: Option<&str>,
        hasta_opt: Option<&str>,
        hoy: NaiveDate,
    ) -> Result<Self, ErrorInformeGastos> {
        let (desde_texto, hasta_texto) = match (desde_opt, hasta_opt) {
            (None, None) => return Ok(Self::mes_en_curso(hoy)),
            (Some(_), None) | (None, Some(_)) => {
                return Err(ErrorInformeGastos::RangoIncompleto);
            }
            (Some(desde_str), Some(hasta_str)) => (desde_str, hasta_str),
        };

        let desde =
            parsear_fecha_iso(desde_texto).ok_or(ErrorInformeGastos::FechaDesdeInvalida)?;
        let hasta =
            parsear_fecha_iso(hasta_texto).ok_or(ErrorInformeGastos::FechaHastaInvalida)?;

        if desde > hasta {
            return Err(ErrorInformeGastos::RangoInvertido);
        }

        Ok(Self { desde, hasta })
    }

    /// Devuelve el mes del presupuesto solo si el rango cubre ese mes completo.
    pub fn mes_calendario_completo(&self) -> Option<MesPresupuesto> {
        if self.desde.day() != 1 {
            return None;
        }
        if self.desde.year() != self.hasta.year() || self.desde.month() != self.hasta.month() {
            return None;
        }
        let ultimo = ultimo_dia_del_mes(self.desde.year(), self.desde.month());
        if self.hasta == ultimo {
            Some(MesPresupuesto::desde_fecha(self.desde))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    #[test]
    fn mes_por_defecto_usa_mes_en_curso() {
        let rango = RangoFechasInforme::desde_opciones(None, None, fecha(2026, 5, 18)).unwrap();
        assert_eq!(rango.desde, fecha(2026, 5, 1));
        assert_eq!(rango.hasta, fecha(2026, 5, 31));
    }

    #[test]
    fn mes_en_curso_cubre_28_29_30_y_31_dias() {
        let feb_no_bisiesto = RangoFechasInforme::mes_en_curso(fecha(2026, 2, 10));
        assert_eq!(feb_no_bisiesto.desde, fecha(2026, 2, 1));
        assert_eq!(feb_no_bisiesto.hasta, fecha(2026, 2, 28));

        let feb_bisiesto = RangoFechasInforme::mes_en_curso(fecha(2024, 2, 15));
        assert_eq!(feb_bisiesto.desde, fecha(2024, 2, 1));
        assert_eq!(feb_bisiesto.hasta, fecha(2024, 2, 29));

        let abril = RangoFechasInforme::mes_en_curso(fecha(2026, 4, 1));
        assert_eq!(abril.desde, fecha(2026, 4, 1));
        assert_eq!(abril.hasta, fecha(2026, 4, 30));

        let diciembre = RangoFechasInforme::mes_en_curso(fecha(2026, 12, 31));
        assert_eq!(diciembre.desde, fecha(2026, 12, 1));
        assert_eq!(diciembre.hasta, fecha(2026, 12, 31));
    }

    #[test]
    fn desde_opciones_rechaza_rango_incompleto_y_formatos_invalidos() {
        let hoy = fecha(2026, 5, 18);

        assert_eq!(
            RangoFechasInforme::desde_opciones(Some("2026-05-01"), None, hoy),
            Err(ErrorInformeGastos::RangoIncompleto)
        );
        assert_eq!(
            RangoFechasInforme::desde_opciones(None, Some("2026-05-31"), hoy),
            Err(ErrorInformeGastos::RangoIncompleto)
        );

        for invalida in ["", "2026-5-01", "2026-02-30", "2026/05/01", "no-es-fecha"] {
            assert_eq!(
                RangoFechasInforme::desde_opciones(Some(invalida), Some("2026-05-31"), hoy),
                Err(ErrorInformeGastos::FechaDesdeInvalida)
            );
            assert_eq!(
                RangoFechasInforme::desde_opciones(Some("2026-05-01"), Some(invalida), hoy),
                Err(ErrorInformeGastos::FechaHastaInvalida)
            );
        }
    }

    #[test]
    fn desde_opciones_rechaza_rango_invertido_y_acepta_mismo_dia() {
        let hoy = fecha(2026, 5, 18);

        assert_eq!(
            RangoFechasInforme::desde_opciones(Some("2026-05-20"), Some("2026-05-10"), hoy),
            Err(ErrorInformeGastos::RangoInvertido)
        );

        let mismo_dia =
            RangoFechasInforme::desde_opciones(Some("2026-05-10"), Some("2026-05-10"), hoy).unwrap();
        assert_eq!(mismo_dia.desde, fecha(2026, 5, 10));
        assert_eq!(mismo_dia.hasta, fecha(2026, 5, 10));
    }

    #[test]
    fn mes_calendario_completo_distingue_mes_completo_parcial_y_varios_meses() {
        let completo = RangoFechasInforme {
            desde: fecha(2026, 4, 1),
            hasta: fecha(2026, 4, 30),
        };
        assert_eq!(
            completo.mes_calendario_completo(),
            Some(MesPresupuesto::desde_str("2026-04").unwrap())
        );

        let bisiesto_completo = RangoFechasInforme {
            desde: fecha(2024, 2, 1),
            hasta: fecha(2024, 2, 29),
        };
        assert_eq!(
            bisiesto_completo.mes_calendario_completo(),
            Some(MesPresupuesto::desde_str("2024-02").unwrap())
        );

        let bisiesto_hasta_28 = RangoFechasInforme {
            desde: fecha(2024, 2, 1),
            hasta: fecha(2024, 2, 28),
        };
        assert_eq!(bisiesto_hasta_28.mes_calendario_completo(), None);

        let inicio_parcial = RangoFechasInforme {
            desde: fecha(2026, 4, 2),
            hasta: fecha(2026, 4, 30),
        };
        assert_eq!(inicio_parcial.mes_calendario_completo(), None);

        let fin_parcial = RangoFechasInforme {
            desde: fecha(2026, 4, 1),
            hasta: fecha(2026, 4, 29),
        };
        assert_eq!(fin_parcial.mes_calendario_completo(), None);

        let dos_meses = RangoFechasInforme {
            desde: fecha(2026, 3, 1),
            hasta: fecha(2026, 4, 30),
        };
        assert_eq!(dos_meses.mes_calendario_completo(), None);

        let distinto_anio = RangoFechasInforme {
            desde: fecha(2025, 3, 1),
            hasta: fecha(2026, 3, 31),
        };
        assert_eq!(distinto_anio.mes_calendario_completo(), None);
    }

    #[test]
    fn error_informe_se_convierte_en_error_dominio_con_campo_exacto() {
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::FechaDesdeInvalida).campo,
            "desde"
        );
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::FechaHastaInvalida).campo,
            "hasta"
        );
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::RangoIncompleto).campo,
            "desde"
        );
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::RangoInvertido).campo,
            "desde"
        );
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::CuentaInexistente).campo,
            "cuenta"
        );
        assert_eq!(
            ErrorDominio::from(ErrorInformeGastos::DesbordamientoDecimal).campo,
            "monto"
        );
    }
}
