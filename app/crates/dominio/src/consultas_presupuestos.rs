use crate::eventos_e9::{CambioE9, leer_cambio, mes_valido};
use crate::{
    CategoriaJerarquica, ErrorDominio, EventoLibro, Monto, TipoMovimiento, error_libro,
    normalizar_nombre_categoria, proyectar_categorias,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const TIPOS_EVENTOS_PRESUPUESTOS: [&str; 3] = [
    "PresupuestoDefinido",
    "PresupuestoCambiado",
    "PresupuestoQuitado",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresupuestoMensual {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub monto: Monto,
    pub umbral_aviso: u8,
    pub vigente_desde: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CambioPresupuesto {
    pub evento_id: String,
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub categoria_archivada: bool,
    pub tipo: String,
    pub mes_vigencia: String,
    pub momento_registro: DateTime<Utc>,
    pub dispositivo_origen: String,
    pub monto: Option<Monto>,
    pub umbral_aviso: Option<u8>,
}

fn validar_mes(mes: &str) -> Result<&str, ErrorDominio> {
    let mes = mes.trim();

    if !mes_valido(mes) {
        return Err(ErrorDominio::nuevo(
            "mes",
            "El mes debe tener el formato YYYY-MM.",
        ));
    }

    Ok(mes)
}

fn leer_historial(eventos: &[EventoLibro]) -> Result<Vec<CambioPresupuesto>, ErrorDominio> {
    let categorias = proyectar_categorias(eventos)?;
    leer_historial_con_categorias(eventos, &categorias)
}

pub(crate) fn leer_historial_con_categorias(
    eventos: &[EventoLibro],
    categorias: &[CategoriaJerarquica],
) -> Result<Vec<CambioPresupuesto>, ErrorDominio> {
    let mut cats = HashMap::new();

    for c in categorias {
        cats.insert(c.id.as_str(), c);
    }

    let mut cambios = Vec::new();
    let mut vistos = HashSet::new();

    let mut ordenados = Vec::new();

    // Para el historial nada mas ordenamos los cambios de presupuesto
    for ev in eventos {
        if TIPOS_EVENTOS_PRESUPUESTOS.contains(&ev.tipo.as_str()) {
            ordenados.push(ev);
        }
    }

    crate::eventos::ordenar_referencias_eventos(&mut ordenados);

    for ev in ordenados {

        // La proyeccion de categorias ya revisa los ids repetidos
        if !vistos.insert(ev.id.as_str()) {
            continue;
        }

        if ev.id.trim().is_empty() || ev.dispositivo_origen.trim().is_empty() {
            return Err(error_libro());
        }

        let cambio = leer_cambio(&ev.tipo, &ev.datos_json)?;

        let (id, mes, monto, umbral) = match cambio {
            Some(CambioE9::Limite(d)) => (
                d.categoria_id,
                d.mes_vigencia,
                Some(d.monto),
                Some(d.umbral_aviso),
            ),
            Some(CambioE9::Retiro(d)) => (d.categoria_id, d.mes_vigencia, None, None),
            _ => return Err(error_libro()),
        };

        let cat = cats.get(id.as_str()).ok_or_else(error_libro)?;

        if cat.tipo != TipoMovimiento::Gasto {
            return Err(error_libro());
        }

        cambios.push(CambioPresupuesto {
            evento_id: ev.id.clone(),
            categoria_id: id,
            categoria_nombre: cat.nombre.clone(),
            categoria_archivada: cat.archivada,
            tipo: ev.tipo.clone(),
            mes_vigencia: mes,
            momento_registro: ev.momento_registro,
            dispositivo_origen: ev.dispositivo_origen.clone(),
            monto,
            umbral_aviso: umbral,
        });
    }

    // Para un mismo mes mantenemos el orden en que se registraron
    cambios.sort_by(|a, b| a.mes_vigencia.cmp(&b.mes_vigencia));

    Ok(cambios)
}

fn vigentes(
    cambios: Vec<CambioPresupuesto>,
    mes: &str,
    categoria_id: Option<&str>,
) -> Vec<PresupuestoMensual> {
    let mut resp = Vec::new();
    let mut vistos = HashSet::new();

    // Recorremos desde los cambios mas recientes hasta los anteriores
    for c in cambios.into_iter().rev() {
        if c.mes_vigencia.as_str() > mes {
            continue;
        }

        if let Some(id) = categoria_id {
            if c.categoria_id != id {
                continue;
            }
        }

        if !vistos.insert(c.categoria_id.clone()) {
            continue;
        }

        // Si fue quitado no recuperamos un limite anterior
        if let (Some(monto), Some(umbral)) = (c.monto, c.umbral_aviso) {
            resp.push(PresupuestoMensual {
                categoria_id: c.categoria_id,
                categoria_nombre: c.categoria_nombre,
                monto,
                umbral_aviso: umbral,
                vigente_desde: c.mes_vigencia,
            });
        }
    }

    resp.sort_by_cached_key(|p| {
        (
            normalizar_nombre_categoria(&p.categoria_nombre),
            p.categoria_id.clone(),
        )
    });

    resp
}

pub fn presupuestos_del_mes(
    eventos: &[EventoLibro],
    mes: &str,
) -> Result<Vec<PresupuestoMensual>, ErrorDominio> {
    let mes = validar_mes(mes)?;
    let cambios = leer_historial(eventos)?;

    Ok(vigentes(cambios, mes, None))
}

pub fn presupuesto_de_categoria(
    eventos: &[EventoLibro],
    categoria_id: &str,
    mes: &str,
) -> Result<Option<PresupuestoMensual>, ErrorDominio> {
    let mes = validar_mes(mes)?;
    let cambios = leer_historial(eventos)?;
    let resp = vigentes(cambios, mes, Some(categoria_id.trim()));

    Ok(resp.into_iter().next())
}

pub fn cambios_de_presupuestos(
    eventos: &[EventoLibro],
    categoria_id: Option<&str>,
    desde: Option<&str>,
    hasta: Option<&str>,
) -> Result<Vec<CambioPresupuesto>, ErrorDominio> {
    let desde = desde.map(validar_mes).transpose()?;
    let hasta = hasta.map(validar_mes).transpose()?;

    if let (Some(d), Some(h)) = (desde, hasta) {
        if d > h {
            return Err(ErrorDominio::nuevo(
                "hasta",
                "El mes final es menor que el inicial.",
            ));
        }
    }

    let categoria_id = categoria_id.map(str::trim);

    if categoria_id == Some("") {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "Falta el id de la categoria.",
        ));
    }

    let cambios = leer_historial(eventos)?;
    let mut resp = Vec::new();

    for c in cambios {
        if let Some(id) = categoria_id {
            if c.categoria_id != id {
                continue;
            }
        }

        if desde.is_some_and(|d| c.mes_vigencia.as_str() < d) {
            continue;
        }

        if hasta.is_some_and(|h| c.mes_vigencia.as_str() > h) {
            continue;
        }

        resp.push(c);
    }

    Ok(resp)
}
