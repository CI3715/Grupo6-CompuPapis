//! Modelos, errores y validaciones puras para presupuestos mensuales por categoría.

use crate::{CategoriaJerarquica, ErrorDominio, Moneda, Monto, TipoMovimiento, buscar_moneda_en};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use thiserror::Error;

/// Porcentaje por defecto para avisar antes de agotar el presupuesto.
pub const UMBRAL_AVISO_POR_DEFECTO: u8 = 80;

/// Mes calendario con formato `YYYY-MM` para la vigencia de un presupuesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MesPresupuesto {
    pub anio: i32,
    pub mes: u8,
}

impl MesPresupuesto {
    /// Parsea un texto `"YYYY-MM"` validando dígitos exactos y mes válido.
    pub fn desde_str(texto: &str) -> Result<Self, ErrorPresupuesto> {
        let limpio = texto.trim();
        let (anio_str, mes_str) = limpio
            .split_once('-')
            .ok_or(ErrorPresupuesto::MesInvalido)?;

        // Exige exactamente 4 dígitos para el año y 2 para el mes.
        if anio_str.len() != 4
            || mes_str.len() != 2
            || !anio_str.bytes().all(|b| b.is_ascii_digit())
            || !mes_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(ErrorPresupuesto::MesInvalido);
        }

        let anio = anio_str
            .parse::<i32>()
            .map_err(|_| ErrorPresupuesto::MesInvalido)?;
        let mes = mes_str
            .parse::<u8>()
            .map_err(|_| ErrorPresupuesto::MesInvalido)?;

        if anio < 1 || !(1..=12).contains(&mes) {
            return Err(ErrorPresupuesto::MesInvalido);
        }

        Ok(Self { anio, mes })
    }

    /// Construye el mes de presupuesto a partir de una fecha civil.
    pub fn desde_fecha(fecha: NaiveDate) -> Self {
        Self {
            anio: fecha.year(),
            mes: fecha.month() as u8,
        }
    }

    /// Devuelve el mes formateado como texto `"YYYY-MM"`.
    pub fn como_texto(&self) -> String {
        format!("{:04}-{:02}", self.anio, self.mes)
    }
}

/// Errores de negocio posibles al validar o gestionar presupuestos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorPresupuesto {
    #[error("La categoría es obligatoria.")]
    CategoriaVacia,

    #[error("La categoría seleccionada no existe.")]
    CategoriaInexistente,

    #[error("La categoría seleccionada está archivada o eliminada.")]
    CategoriaInactiva,

    #[error("Solo se pueden presupuestar categorías de gasto.")]
    CategoriaDeIngreso,

    #[error("Falta poner el monto del presupuesto.")]
    MontoVacio,

    #[error("El monto del presupuesto debe ser un número válido.")]
    MontoNoNumerico,

    #[error("El monto del presupuesto debe ser mayor que cero.")]
    MontoNoPositivo,

    #[error("Para {moneda} puedes usar hasta {max_decimales} decimales.")]
    MontoExcesoDecimales { moneda: String, max_decimales: u32 },

    #[error("El presupuesto debe estar en la moneda base ({moneda_base}).")]
    MonedaDistintaABase { moneda_base: String },

    #[error("La moneda indicada no existe en el catálogo.")]
    MonedaInexistente,

    #[error("El umbral de aviso debe estar entre 1 y 99.")]
    UmbralFueraDeRango,

    #[error("El mes del presupuesto debe tener el formato YYYY-MM.")]
    MesInvalido,

    #[error("Ya existe un presupuesto para esta categoría en el mes indicado.")]
    PresupuestoYaExiste,

    #[error("No existe un presupuesto para esta categoría en el mes indicado.")]
    PresupuestoInexistente,
}

impl From<ErrorPresupuesto> for ErrorDominio {
    /// Convierte el error de presupuesto en `ErrorDominio` con su campo exacto.
    fn from(error: ErrorPresupuesto) -> Self {
        let campo = match error {
            ErrorPresupuesto::CategoriaVacia
            | ErrorPresupuesto::CategoriaInexistente
            | ErrorPresupuesto::CategoriaInactiva
            | ErrorPresupuesto::CategoriaDeIngreso => "categoria",
            ErrorPresupuesto::MontoVacio
            | ErrorPresupuesto::MontoNoNumerico
            | ErrorPresupuesto::MontoNoPositivo
            | ErrorPresupuesto::MontoExcesoDecimales { .. } => "monto",
            ErrorPresupuesto::MonedaDistintaABase { .. } | ErrorPresupuesto::MonedaInexistente => {
                "moneda"
            }
            ErrorPresupuesto::UmbralFueraDeRango => "umbral",
            ErrorPresupuesto::MesInvalido => "mes",
            ErrorPresupuesto::PresupuestoYaExiste | ErrorPresupuesto::PresupuestoInexistente => {
                "presupuesto"
            }
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Evento inmutable cuando se define un presupuesto inicial para una categoría.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosPresupuestoDefinido {
    pub categoria_id: String,
    pub monto: Monto,
    pub umbral_aviso: u8,
    pub mes_vigencia: String,
}

/// Evento inmutable cuando se actualiza el monto o umbral de un presupuesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosPresupuestoCambiado {
    pub categoria_id: String,
    pub monto: Monto,
    pub umbral_aviso: u8,
    pub mes_vigencia: String,
}

/// Evento inmutable cuando se retira la vigencia de un presupuesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosPresupuestoQuitado {
    pub categoria_id: String,
    pub mes_vigencia: String,
}

/// Vista proyectada de un presupuesto mensual activo para una categoría.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresupuestoMensual {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub monto: Monto,
    pub umbral_aviso: u8,
    pub vigente_desde: String,
}

/// Valida el umbral opcional devolviendo 80 si falta o exigiendo `1..=99`.
pub fn validar_umbral_aviso(umbral: Option<u8>) -> Result<u8, ErrorPresupuesto> {
    match umbral {
        None => Ok(UMBRAL_AVISO_POR_DEFECTO),
        Some(valor) if (1..=99).contains(&valor) => Ok(valor),
        Some(_) => Err(ErrorPresupuesto::UmbralFueraDeRango),
    }
}

/// Verifica que la categoría exista, esté activa y corresponda a un gasto.
pub fn validar_categoria_gasto_para_presupuesto(
    categoria_id: &str,
    categorias: &[CategoriaJerarquica],
) -> Result<CategoriaJerarquica, ErrorPresupuesto> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Err(ErrorPresupuesto::CategoriaVacia);
    }

    let categoria = categorias
        .iter()
        .find(|c| c.id == id)
        .ok_or(ErrorPresupuesto::CategoriaInexistente)?;

    if categoria.eliminada || categoria.archivada {
        return Err(ErrorPresupuesto::CategoriaInactiva);
    }

    // Si es subcategoría, revisa también el estado y tipo del padre.
    if let Some(padre_id) = &categoria.padre_id {
        let padre = categorias
            .iter()
            .find(|c| c.id == *padre_id)
            .ok_or(ErrorPresupuesto::CategoriaInexistente)?;

        if padre.eliminada || padre.archivada {
            return Err(ErrorPresupuesto::CategoriaInactiva);
        }

        if padre.tipo == TipoMovimiento::Ingreso {
            return Err(ErrorPresupuesto::CategoriaDeIngreso);
        }
    }

    if categoria.tipo == TipoMovimiento::Ingreso {
        return Err(ErrorPresupuesto::CategoriaDeIngreso);
    }

    Ok(categoria.clone())
}

/// Valida que el monto sea positivo, use la moneda base y respete decimales.
pub fn validar_monto_presupuesto(
    monto_str: &str,
    moneda_str: &str,
    moneda_base: &str,
    monedas: &[Moneda],
) -> Result<Monto, ErrorPresupuesto> {
    let moneda_limpia = moneda_str.trim().to_uppercase();
    let base_limpia = moneda_base.trim().to_uppercase();

    if moneda_limpia != base_limpia {
        return Err(ErrorPresupuesto::MonedaDistintaABase {
            moneda_base: base_limpia,
        });
    }

    let moneda =
        buscar_moneda_en(&base_limpia, monedas).map_err(|_| ErrorPresupuesto::MonedaInexistente)?;

    let texto = monto_str.trim().replace(',', ".");
    if texto.is_empty() {
        return Err(ErrorPresupuesto::MontoVacio);
    }

    let valor = Decimal::from_str(&texto).map_err(|_| ErrorPresupuesto::MontoNoNumerico)?;

    if valor <= Decimal::ZERO {
        return Err(ErrorPresupuesto::MontoNoPositivo);
    }

    if valor.scale() > moneda.decimales {
        return Err(ErrorPresupuesto::MontoExcesoDecimales {
            moneda: moneda.codigo.clone(),
            max_decimales: moneda.decimales,
        });
    }

    Monto::desde_str_con_moneda(monto_str, &moneda, "monto", false)
        .map_err(|_| ErrorPresupuesto::MontoNoNumerico)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogo_monedas;

    fn crear_categoria(
        id: &str,
        nombre: &str,
        tipo: TipoMovimiento,
        padre_id: Option<&str>,
        archivada: bool,
        eliminada: bool,
    ) -> CategoriaJerarquica {
        CategoriaJerarquica {
            id: id.to_string(),
            nombre: nombre.to_string(),
            tipo,
            padre_id: padre_id.map(str::to_string),
            archivada,
            eliminada,
            duplicada: false,
        }
    }

    #[test]
    fn validar_monto_presupuesto_casos_validos_e_invalidos() {
        let monedas = catalogo_monedas();

        let ok_punto = validar_monto_presupuesto("150.50", "USD", "USD", &monedas).unwrap();
        assert_eq!(ok_punto.cantidad(), Decimal::new(15050, 2));
        assert_eq!(ok_punto.moneda(), "USD");

        let ok_coma = validar_monto_presupuesto("200,25", " usd ", "usd", &monedas).unwrap();
        assert_eq!(ok_coma.cantidad(), Decimal::new(20025, 2));
        assert_eq!(ok_coma.moneda(), "USD");

        assert_eq!(
            validar_monto_presupuesto("0", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoNoPositivo)
        );
        assert_eq!(
            validar_monto_presupuesto("-10", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoNoPositivo)
        );
        assert_eq!(
            validar_monto_presupuesto("", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoVacio)
        );
        assert_eq!(
            validar_monto_presupuesto("   ", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoVacio)
        );
        assert_eq!(
            validar_monto_presupuesto("abc", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoNoNumerico)
        );
        assert_eq!(
            validar_monto_presupuesto("10.123", "USD", "USD", &monedas),
            Err(ErrorPresupuesto::MontoExcesoDecimales {
                moneda: "USD".to_string(),
                max_decimales: 2,
            })
        );
    }

    #[test]
    fn validar_monto_rechaza_moneda_distinta_a_base_o_inexistente() {
        let monedas = catalogo_monedas();

        assert_eq!(
            validar_monto_presupuesto("100", "EUR", "USD", &monedas),
            Err(ErrorPresupuesto::MonedaDistintaABase {
                moneda_base: "USD".to_string(),
            })
        );
        assert_eq!(
            validar_monto_presupuesto("100", "XYZ", "XYZ", &monedas),
            Err(ErrorPresupuesto::MonedaInexistente)
        );
    }

    #[test]
    fn validar_umbral_aviso_cubre_limites_y_valor_por_defecto() {
        assert_eq!(validar_umbral_aviso(None), Ok(80));
        assert_eq!(validar_umbral_aviso(Some(1)), Ok(1));
        assert_eq!(validar_umbral_aviso(Some(99)), Ok(99));
        assert_eq!(
            validar_umbral_aviso(Some(0)),
            Err(ErrorPresupuesto::UmbralFueraDeRango)
        );
        assert_eq!(
            validar_umbral_aviso(Some(100)),
            Err(ErrorPresupuesto::UmbralFueraDeRango)
        );
    }

    #[test]
    fn validar_categoria_gasto_rechaza_ingreso_padre_ingreso_archivada_e_inexistente() {
        let categorias = vec![
            crear_categoria(
                "cat-gasto",
                "Alimentación",
                TipoMovimiento::Gasto,
                None,
                false,
                false,
            ),
            crear_categoria(
                "cat-sub-gasto",
                "Supermercado",
                TipoMovimiento::Gasto,
                Some("cat-gasto"),
                false,
                false,
            ),
            crear_categoria(
                "cat-archivada",
                "Antigua",
                TipoMovimiento::Gasto,
                None,
                true,
                false,
            ),
            crear_categoria(
                "cat-eliminada",
                "Borrada",
                TipoMovimiento::Gasto,
                None,
                false,
                true,
            ),
            crear_categoria(
                "cat-ingreso",
                "Salario",
                TipoMovimiento::Ingreso,
                None,
                false,
                false,
            ),
            crear_categoria(
                "cat-sub-de-ingreso",
                "Bono",
                TipoMovimiento::Gasto,
                Some("cat-ingreso"),
                false,
                false,
            ),
            crear_categoria(
                "cat-sub-padre-archivado",
                "Hija",
                TipoMovimiento::Gasto,
                Some("cat-archivada"),
                false,
                false,
            ),
        ];

        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-gasto", &categorias)
                .unwrap()
                .id,
            "cat-gasto"
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-sub-gasto", &categorias)
                .unwrap()
                .id,
            "cat-sub-gasto"
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("   ", &categorias),
            Err(ErrorPresupuesto::CategoriaVacia)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("no-existe", &categorias),
            Err(ErrorPresupuesto::CategoriaInexistente)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-archivada", &categorias),
            Err(ErrorPresupuesto::CategoriaInactiva)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-eliminada", &categorias),
            Err(ErrorPresupuesto::CategoriaInactiva)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-ingreso", &categorias),
            Err(ErrorPresupuesto::CategoriaDeIngreso)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-sub-de-ingreso", &categorias),
            Err(ErrorPresupuesto::CategoriaDeIngreso)
        );
        assert_eq!(
            validar_categoria_gasto_para_presupuesto("cat-sub-padre-archivado", &categorias),
            Err(ErrorPresupuesto::CategoriaInactiva)
        );
    }

    #[test]
    fn mes_presupuesto_valida_formato_fecha_y_orden() {
        let enero = MesPresupuesto::desde_str("2026-01").unwrap();
        let diciembre = MesPresupuesto::desde_str(" 2026-12 ").unwrap();
        assert_eq!(enero.como_texto(), "2026-01");
        assert_eq!(diciembre.como_texto(), "2026-12");
        assert!(enero < diciembre);

        let desde_fecha =
            MesPresupuesto::desde_fecha(NaiveDate::from_ymd_opt(2026, 5, 19).unwrap());
        assert_eq!(desde_fecha.como_texto(), "2026-05");

        for invalido in [
            "",
            "2026-00",
            "2026-13",
            "2026-5",
            "26-05",
            "2026-05-01",
            "abcd-05",
            "0000-01",
            "2026/05",
        ] {
            assert_eq!(
                MesPresupuesto::desde_str(invalido),
                Err(ErrorPresupuesto::MesInvalido),
                "debió fallar para {invalido}"
            );
        }
    }

    #[test]
    fn error_presupuesto_se_convierte_en_error_dominio_con_campo_exacto() {
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::CategoriaInexistente).campo,
            "categoria"
        );
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::MontoNoPositivo).campo,
            "monto"
        );
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::MonedaDistintaABase {
                moneda_base: "USD".to_string(),
            })
            .campo,
            "moneda"
        );
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::UmbralFueraDeRango).campo,
            "umbral"
        );
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::MesInvalido).campo,
            "mes"
        );
        assert_eq!(
            ErrorDominio::from(ErrorPresupuesto::PresupuestoYaExiste).campo,
            "presupuesto"
        );
    }

    #[test]
    fn eventos_presupuesto_conservan_campo_categoria_id_en_json() {
        let monto = Monto::nuevo(Decimal::new(5000, 2), "USD").unwrap();

        let definido = serde_json::to_string(&DatosPresupuestoDefinido {
            categoria_id: "cat-1".to_string(),
            monto: monto.clone(),
            umbral_aviso: 80,
            mes_vigencia: "2026-05".to_string(),
        })
        .unwrap();
        assert!(definido.contains("\"categoria_id\":\"cat-1\""));

        let cambiado = serde_json::to_string(&DatosPresupuestoCambiado {
            categoria_id: "cat-1".to_string(),
            monto,
            umbral_aviso: 90,
            mes_vigencia: "2026-06".to_string(),
        })
        .unwrap();
        assert!(cambiado.contains("\"categoria_id\":\"cat-1\""));

        let quitado = serde_json::to_string(&DatosPresupuestoQuitado {
            categoria_id: "cat-1".to_string(),
            mes_vigencia: "2026-07".to_string(),
        })
        .unwrap();
        assert!(quitado.contains("\"categoria_id\":\"cat-1\""));
    }
}
