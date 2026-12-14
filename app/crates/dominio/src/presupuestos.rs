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

pub use crate::consultas_presupuestos::PresupuestoMensual;
pub use crate::eventos_e9::{
    DatosPresupuestoCambiado, DatosPresupuestoDefinido, DatosPresupuestoQuitado,
};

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
mod pruebas;
