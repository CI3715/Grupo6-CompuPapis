//! Modelos, errores y validaciones para presupuestos mensuales por categoría.

use crate::{
    CategoriaJerarquica, ErrorDominio, EventoLibro, Moneda, Monto, TipoMovimiento,
    buscar_moneda_en, error_libro, eventos_equivalentes, ordenar_eventos_determinista,
    proyectar_categorias,
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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
        let campo =
            match error {
                ErrorPresupuesto::CategoriaVacia
                | ErrorPresupuesto::CategoriaInexistente
                | ErrorPresupuesto::CategoriaInactiva
                | ErrorPresupuesto::CategoriaDeIngreso => "categoria",
                ErrorPresupuesto::MontoVacio
                | ErrorPresupuesto::MontoNoNumerico
                | ErrorPresupuesto::MontoNoPositivo
                | ErrorPresupuesto::MontoExcesoDecimales { .. } => "monto",
                ErrorPresupuesto::MonedaDistintaABase { .. }
                | ErrorPresupuesto::MonedaInexistente => "moneda",
                ErrorPresupuesto::UmbralFueraDeRango => "umbral",
                ErrorPresupuesto::MesInvalido => "mes",
                ErrorPresupuesto::PresupuestoYaExiste
                | ErrorPresupuesto::PresupuestoInexistente => "presupuesto",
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

/// Verifica que la categoría exista y sea de gasto, permitiendo archivadas históricas.
pub(crate) fn validar_categoria_gasto_historica(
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

    // Revisa el tipo del padre por si la subcategoría hereda restricción de ingreso.
    if let Some(padre_id) = &categoria.padre_id {
        let padre = categorias
            .iter()
            .find(|c| c.id == *padre_id)
            .ok_or(ErrorPresupuesto::CategoriaInexistente)?;

        if padre.tipo == TipoMovimiento::Ingreso {
            return Err(ErrorPresupuesto::CategoriaDeIngreso);
        }
    }

    if categoria.tipo == TipoMovimiento::Ingreso {
        return Err(ErrorPresupuesto::CategoriaDeIngreso);
    }

    Ok(categoria.clone())
}

/// Estado mensual posible de un presupuesto dentro del historial por categoría.
#[derive(Debug, Clone, PartialEq, Eq)]
enum EstadoMesPresupuesto {
    Activo {
        monto: Monto,
        umbral_aviso: u8,
        vigente_desde: MesPresupuesto,
    },
    Quitado,
}

/// Reconstruye el historial temporal de presupuestos por categoría desde eventos ordenados.
fn construir_historial_presupuestos(
    eventos: &[EventoLibro],
) -> Result<HashMap<String, BTreeMap<MesPresupuesto, EstadoMesPresupuesto>>, ErrorDominio> {
    let mut eventos_aplicados = HashMap::new();
    let mut historial: HashMap<String, BTreeMap<MesPresupuesto, EstadoMesPresupuesto>> =
        HashMap::new();

    for ev in ordenar_eventos_determinista(eventos) {
        if let Some(anterior) = eventos_aplicados.insert(ev.id.clone(), ev) {
            if !eventos_equivalentes(anterior, ev) {
                return Err(error_libro());
            }
            continue;
        }

        match ev.tipo.as_str() {
            "PresupuestoDefinido" => {
                let d: DatosPresupuestoDefinido =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let mes_vigencia =
                    MesPresupuesto::desde_str(&d.mes_vigencia).map_err(|_| error_libro())?;
                let umbral_aviso =
                    validar_umbral_aviso(Some(d.umbral_aviso)).map_err(|_| error_libro())?;
                historial.entry(d.categoria_id).or_default().insert(
                    mes_vigencia,
                    EstadoMesPresupuesto::Activo {
                        monto: d.monto,
                        umbral_aviso,
                        vigente_desde: mes_vigencia,
                    },
                );
            }
            "PresupuestoCambiado" => {
                let d: DatosPresupuestoCambiado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let mes_vigencia =
                    MesPresupuesto::desde_str(&d.mes_vigencia).map_err(|_| error_libro())?;
                let umbral_aviso =
                    validar_umbral_aviso(Some(d.umbral_aviso)).map_err(|_| error_libro())?;
                historial.entry(d.categoria_id).or_default().insert(
                    mes_vigencia,
                    EstadoMesPresupuesto::Activo {
                        monto: d.monto,
                        umbral_aviso,
                        vigente_desde: mes_vigencia,
                    },
                );
            }
            "PresupuestoQuitado" => {
                let d: DatosPresupuestoQuitado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                let mes_vigencia =
                    MesPresupuesto::desde_str(&d.mes_vigencia).map_err(|_| error_libro())?;
                historial
                    .entry(d.categoria_id)
                    .or_default()
                    .insert(mes_vigencia, EstadoMesPresupuesto::Quitado);
            }
            _ => {}
        }
    }

    Ok(historial)
}

/// Obtiene el presupuesto activo de una categoría consultando el último cambio hasta `mes`.
fn presupuesto_en_mes_desde_mapa(
    categoria_id: &str,
    mapa: &BTreeMap<MesPresupuesto, EstadoMesPresupuesto>,
    mes: MesPresupuesto,
    nombres: &HashMap<String, String>,
) -> Option<PresupuestoMensual> {
    let (_, estado) = mapa.range(..=mes).next_back()?;
    match estado {
        EstadoMesPresupuesto::Activo {
            monto,
            umbral_aviso,
            vigente_desde,
        } => {
            let categoria_nombre = nombres
                .get(categoria_id)
                .cloned()
                .unwrap_or_else(|| categoria_id.to_string());
            Some(PresupuestoMensual {
                categoria_id: categoria_id.to_string(),
                categoria_nombre,
                monto: monto.clone(),
                umbral_aviso: *umbral_aviso,
                vigente_desde: vigente_desde.como_texto(),
            })
        }
        EstadoMesPresupuesto::Quitado => None,
    }
}

/// Proyecta el presupuesto vigente de una categoría en el mes consultado.
pub fn proyectar_presupuesto_categoria_en_mes(
    eventos: &[EventoLibro],
    categoria_id: &str,
    mes: MesPresupuesto,
) -> Result<Option<PresupuestoMensual>, ErrorDominio> {
    let nombres: HashMap<String, String> = proyectar_categorias(eventos)?
        .into_iter()
        .map(|c| (c.id, c.nombre))
        .collect();
    let historial = construir_historial_presupuestos(eventos)?;
    let id = categoria_id.trim();

    Ok(historial
        .get(id)
        .and_then(|mapa| presupuesto_en_mes_desde_mapa(id, mapa, mes, &nombres)))
}

/// Proyecta todos los presupuestos activos en un mes, ordenados alfabéticamente por categoría.
pub fn proyectar_presupuestos_en_mes(
    eventos: &[EventoLibro],
    mes: MesPresupuesto,
) -> Result<Vec<PresupuestoMensual>, ErrorDominio> {
    let nombres: HashMap<String, String> = proyectar_categorias(eventos)?
        .into_iter()
        .map(|c| (c.id, c.nombre))
        .collect();
    let historial = construir_historial_presupuestos(eventos)?;

    let mut resultado = Vec::new();
    for (categoria_id, mapa) in &historial {
        if let Some(presupuesto) = presupuesto_en_mes_desde_mapa(categoria_id, mapa, mes, &nombres)
        {
            resultado.push(presupuesto);
        }
    }

    resultado.sort_by(|a, b| {
        a.categoria_nombre
            .to_lowercase()
            .cmp(&b.categoria_nombre.to_lowercase())
            .then_with(|| a.categoria_id.cmp(&b.categoria_id))
    });

    Ok(resultado)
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

    fn crear_evento_prueba(
        id: &str,
        segundo: i64,
        tipo: &str,
        datos: impl Serialize,
    ) -> EventoLibro {
        let base = chrono::DateTime::parse_from_rfc3339("2026-01-01T12:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        EventoLibro {
            id: id.to_string(),
            tipo: tipo.to_string(),
            momento_registro: base + chrono::Duration::seconds(segundo),
            dispositivo_origen: "disp-test".to_string(),
            datos_json: serde_json::to_string(&datos).unwrap(),
        }
    }

    fn evento_crear_categoria(id: &str, segundo: i64, cat_id: &str, nombre: &str) -> EventoLibro {
        crear_evento_prueba(
            id,
            segundo,
            "CategoriaJerarquicaCreada",
            crate::CategoriaCreadaV2 {
                categoria_id: cat_id.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoMovimiento::Gasto,
                padre_id: None,
            },
        )
    }

    #[test]
    fn proyeccion_respeta_vigencia_mensual_y_repeticion_automatica() {
        let eventos = vec![
            evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
            crear_evento_prueba(
                "ev-2",
                2,
                "PresupuestoDefinido",
                DatosPresupuestoDefinido {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(25000, 2), "USD").unwrap(),
                    umbral_aviso: 80,
                    mes_vigencia: "2026-05".to_string(),
                },
            ),
        ];

        let abril = MesPresupuesto::desde_str("2026-04").unwrap();
        let mayo = MesPresupuesto::desde_str("2026-05").unwrap();
        let junio = MesPresupuesto::desde_str("2026-06").unwrap();
        let diciembre = MesPresupuesto::desde_str("2026-12").unwrap();

        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", abril).unwrap(),
            None
        );
        assert!(
            proyectar_presupuestos_en_mes(&eventos, abril)
                .unwrap()
                .is_empty()
        );

        let esperado = PresupuestoMensual {
            categoria_id: "cat-comida".to_string(),
            categoria_nombre: "Comida".to_string(),
            monto: Monto::nuevo(Decimal::new(25000, 2), "USD").unwrap(),
            umbral_aviso: 80,
            vigente_desde: "2026-05".to_string(),
        };

        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", mayo).unwrap(),
            Some(esperado.clone())
        );
        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", junio).unwrap(),
            Some(esperado.clone())
        );
        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", diciembre).unwrap(),
            Some(esperado.clone())
        );
        assert_eq!(
            proyectar_presupuestos_en_mes(&eventos, diciembre).unwrap(),
            vec![esperado]
        );
    }

    #[test]
    fn proyeccion_conserva_historial_al_cambiar_o_quitar_en_mes_posterior() {
        let eventos = vec![
            evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
            crear_evento_prueba(
                "ev-2",
                2,
                "PresupuestoDefinido",
                DatosPresupuestoDefinido {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(20000, 2), "USD").unwrap(),
                    umbral_aviso: 75,
                    mes_vigencia: "2026-05".to_string(),
                },
            ),
            crear_evento_prueba(
                "ev-3",
                3,
                "PresupuestoCambiado",
                DatosPresupuestoCambiado {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(35000, 2), "USD").unwrap(),
                    umbral_aviso: 90,
                    mes_vigencia: "2026-07".to_string(),
                },
            ),
            crear_evento_prueba(
                "ev-4",
                4,
                "PresupuestoQuitado",
                DatosPresupuestoQuitado {
                    categoria_id: "cat-comida".to_string(),
                    mes_vigencia: "2026-09".to_string(),
                },
            ),
        ];

        let junio = MesPresupuesto::desde_str("2026-06").unwrap();
        let agosto = MesPresupuesto::desde_str("2026-08").unwrap();
        let septiembre = MesPresupuesto::desde_str("2026-09").unwrap();
        let octubre = MesPresupuesto::desde_str("2026-10").unwrap();

        let en_junio = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", junio)
            .unwrap()
            .unwrap();
        assert_eq!(en_junio.monto.cantidad(), Decimal::new(20000, 2));
        assert_eq!(en_junio.umbral_aviso, 75);
        assert_eq!(en_junio.vigente_desde, "2026-05");

        let en_agosto = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", agosto)
            .unwrap()
            .unwrap();
        assert_eq!(en_agosto.monto.cantidad(), Decimal::new(35000, 2));
        assert_eq!(en_agosto.umbral_aviso, 90);
        assert_eq!(en_agosto.vigente_desde, "2026-07");

        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", septiembre).unwrap(),
            None
        );
        assert_eq!(
            proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", octubre).unwrap(),
            None
        );
        assert!(
            proyectar_presupuestos_en_mes(&eventos, octubre)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn proyeccion_usa_nombre_actual_de_categoria_renombrada_y_sobrescribe_mismo_mes() {
        let eventos = vec![
            evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
            crear_evento_prueba(
                "ev-2",
                2,
                "PresupuestoDefinido",
                DatosPresupuestoDefinido {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(10000, 2), "USD").unwrap(),
                    umbral_aviso: 80,
                    mes_vigencia: "2026-05".to_string(),
                },
            ),
            crear_evento_prueba(
                "ev-3",
                3,
                "PresupuestoCambiado",
                DatosPresupuestoCambiado {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(15000, 2), "USD").unwrap(),
                    umbral_aviso: 85,
                    mes_vigencia: "2026-05".to_string(),
                },
            ),
            crear_evento_prueba(
                "ev-4",
                4,
                "CategoriaRenombrada",
                crate::CategoriaRenombrada {
                    categoria_id: "cat-comida".to_string(),
                    nombre: "Alimentación diaria".to_string(),
                },
            ),
        ];

        let mayo = MesPresupuesto::desde_str("2026-05").unwrap();
        let proyectado = proyectar_presupuesto_categoria_en_mes(&eventos, "cat-comida", mayo)
            .unwrap()
            .unwrap();

        assert_eq!(proyectado.categoria_nombre, "Alimentación diaria");
        assert_eq!(proyectado.monto.cantidad(), Decimal::new(15000, 2));
        assert_eq!(proyectado.umbral_aviso, 85);
    }

    #[test]
    fn proyectar_libro_mantiene_consistencia_tras_cambio_de_moneda_base() {
        let ev_definido = crear_evento_prueba(
            "ev-2",
            2,
            "PresupuestoDefinido",
            DatosPresupuestoDefinido {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(20000, 2), "USD").unwrap(),
                umbral_aviso: 80,
                mes_vigencia: "2026-05".to_string(),
            },
        );
        let ev_cambio_base = crear_evento_prueba(
            "ev-3",
            3,
            "MonedaBaseCambiada",
            crate::DatosMonedaBaseCambiada {
                codigo: "EUR".to_string(),
            },
        );
        let ev_cambiado_eur = crear_evento_prueba(
            "ev-4",
            4,
            "PresupuestoCambiado",
            DatosPresupuestoCambiado {
                categoria_id: "cat-comida".to_string(),
                monto: Monto::nuevo(Decimal::new(18000, 2), "EUR").unwrap(),
                umbral_aviso: 85,
                mes_vigencia: "2026-06".to_string(),
            },
        );
        let ev_quitado = crear_evento_prueba(
            "ev-5",
            5,
            "PresupuestoQuitado",
            DatosPresupuestoQuitado {
                categoria_id: "cat-comida".to_string(),
                mes_vigencia: "2026-07".to_string(),
            },
        );

        assert!(crate::datos_evento_validos(
            &ev_definido.tipo,
            &ev_definido.datos_json
        ));
        assert!(crate::datos_evento_validos(
            &ev_cambiado_eur.tipo,
            &ev_cambiado_eur.datos_json
        ));
        assert!(crate::datos_evento_validos(
            &ev_quitado.tipo,
            &ev_quitado.datos_json
        ));

        let eventos_validos = vec![
            evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
            ev_definido.clone(),
            ev_cambio_base.clone(),
            ev_cambiado_eur,
            ev_quitado,
            crear_evento_prueba(
                "ev-6",
                6,
                "CategoriaArchivada",
                crate::CategoriaModificada {
                    categoria_id: "cat-comida".to_string(),
                },
            ),
        ];

        assert!(crate::validar_proyeccion_eventos(&eventos_validos).is_ok());

        let eventos_moneda_vieja_despues = vec![
            evento_crear_categoria("ev-1", 1, "cat-comida", "Comida"),
            ev_definido,
            ev_cambio_base,
            crear_evento_prueba(
                "ev-4",
                4,
                "PresupuestoCambiado",
                DatosPresupuestoCambiado {
                    categoria_id: "cat-comida".to_string(),
                    monto: Monto::nuevo(Decimal::new(18000, 2), "USD").unwrap(),
                    umbral_aviso: 85,
                    mes_vigencia: "2026-06".to_string(),
                },
            ),
        ];

        assert!(crate::validar_proyeccion_eventos(&eventos_moneda_vieja_despues).is_err());
    }
}
