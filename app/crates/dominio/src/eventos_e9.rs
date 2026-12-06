use crate::{
    CategoriaCreadaV2, CategoriaJerarquica, CategoriaModificada,
    CategoriaRenombrada, ErrorDominio, EventoLibro, Moneda,
    Monto, TipoMovimiento, buscar_moneda_en,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

pub const TIPOS_EVENTOS_E9: [&str; 8] = [
    "CategoriaJerarquicaCreada",
    "CategoriaRenombrada",
    "CategoriaArchivada",
    "CategoriaEliminada",
    "PresupuestoDefinido",
    "PresupuestoCambiado",
    "PresupuestoQuitado",
    "ValoracionGastoFijada",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosPresupuestoDefinido {
    pub categoria_id: String,
    pub monto: Monto,
    pub umbral_aviso: u8,
    pub mes_vigencia: String,
}

pub type DatosPresupuestoCambiado = DatosPresupuestoDefinido;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosPresupuestoQuitado {
    pub categoria_id: String,
    pub mes_vigencia: String,
}

pub(crate) enum CambioE9 {
    Categoria,
    Limite(DatosPresupuestoDefinido),
    Retiro(DatosPresupuestoQuitado),
    Valoracion,
}

fn invalido() -> ErrorDominio {
    ErrorDominio::nuevo(
        "almacenamiento",
        "El evento de categoria o presupuesto no es valido.",
    )
}

fn leer<T: serde::de::DeserializeOwned>(
    datos: &str,
) -> Result<T, ErrorDominio> {
    serde_json::from_str(datos).map_err(|_| invalido())
}

pub(crate) fn mes_valido(mes: &str) -> bool {
    let b = mes.as_bytes();

    b.len() == 7
        && b[4] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..].iter().all(u8::is_ascii_digit)
        && &b[..4] != b"0000"
        && NaiveDate::parse_from_str(
            &format!("{mes}-01"), "%Y-%m-%d"
        ).is_ok()
}

// Leemos los eventos nuevos sin modificar los datos guardados
pub(crate) fn leer_cambio(
    tipo: &str,
    datos: &str,
) -> Result<Option<CambioE9>, ErrorDominio> {
    let cambio = match tipo {
        "CategoriaJerarquicaCreada" => {
            let d: CategoriaCreadaV2 = leer(datos)?;

            if d.categoria_id.trim().is_empty()
                || d.nombre.trim().is_empty()
                || d.padre_id.as_ref()
                    .is_some_and(|id| id.trim().is_empty())
            {
                return Err(invalido());
            }

            CambioE9::Categoria
        }

        "CategoriaRenombrada" => {
            let d: CategoriaRenombrada = leer(datos)?;

            if d.categoria_id.trim().is_empty()
                || d.nombre.trim().is_empty()
            {
                return Err(invalido());
            }

            CambioE9::Categoria
        }

        "CategoriaArchivada" | "CategoriaEliminada" => {
            let d: CategoriaModificada = leer(datos)?;

            if d.categoria_id.trim().is_empty() {
                return Err(invalido());
            }

            CambioE9::Categoria
        }

        "PresupuestoDefinido" | "PresupuestoCambiado" => {
            let d: DatosPresupuestoDefinido = leer(datos)?;

            if d.categoria_id.trim().is_empty()
                || !mes_valido(&d.mes_vigencia)
                || !(1..=99).contains(&d.umbral_aviso)
                || d.monto.cantidad() <= Decimal::ZERO
                || d.monto.moneda().trim().is_empty()
            {
                return Err(invalido());
            }

            CambioE9::Limite(d)
        }

        "PresupuestoQuitado" => {
            let d: DatosPresupuestoQuitado = leer(datos)?;

            if d.categoria_id.trim().is_empty()
                || !mes_valido(&d.mes_vigencia)
            {
                return Err(invalido());
            }

            CambioE9::Retiro(d)
        }
        "ValoracionGastoFijada" => {
            crate::valoraciones_gastos::leer_fijacion(datos)?;
            CambioE9::Valoracion
        }
        _ => return Ok(None),
    };

    Ok(Some(cambio))
}

pub fn validar_datos_evento_e9(
    ev: &EventoLibro,
) -> Result<(), ErrorDominio> {
    if ev.tipo == "ValoracionGastoFijada" {
        return crate::valoraciones_gastos::validar_evento_fijacion(ev);
    }
    if leer_cambio(&ev.tipo, &ev.datos_json)?.is_some()
        && (ev.id.trim().is_empty()
            || ev.dispositivo_origen.trim().is_empty())
    {
        return Err(invalido());
    }

    Ok(())
}

pub(crate) fn validar_cambio_en_libro(
    ev: &EventoLibro,
    categorias: &[CategoriaJerarquica],
    base: &str,
    monedas: &[Moneda],
) -> Result<(), ErrorDominio> {
    if ev.id.trim().is_empty()
        || ev.dispositivo_origen.trim().is_empty()
    {
        return Err(invalido());
    }

    let cambio = leer_cambio(&ev.tipo, &ev.datos_json)?
        .ok_or_else(invalido)?;

    let id = match &cambio {
        CambioE9::Categoria | CambioE9::Valoracion => return Ok(()),
        CambioE9::Limite(d) => &d.categoria_id,
        CambioE9::Retiro(d) => &d.categoria_id,
    };

    // Las categorias que se archivaron tienen sus presupuestos anteriores
    if !categorias.iter().any(|c| {
        c.id == *id && c.tipo == TipoMovimiento::Gasto && !c.eliminada
            && !categorias.iter().any(|p| {
                p.eliminada && c.padre_id.as_deref() == Some(p.id.as_str())
            })
    }) {
        return Err(invalido());
    }

    if let CambioE9::Limite(d) = cambio {
        if d.monto.moneda() != base {
            return Err(invalido());
        }

        let moneda = buscar_moneda_en(base, monedas)
            .map_err(|_| invalido())?;

        Monto::desde_str_con_moneda(
            &d.monto.cantidad().to_string(),
            &moneda,
            "monto",
            false,
        ).map_err(|_| invalido())?;
    }

    Ok(())
}