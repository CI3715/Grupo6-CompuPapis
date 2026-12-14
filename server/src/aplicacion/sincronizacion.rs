//! Puerto y casos de uso de sincronización grupal.
use super::gastos::ErrorGasto;
#[cfg(test)]
use crate::sincronizacion_db;
mod modelos;
use chrono::NaiveDate;
pub use modelos::*;
use serde::Serialize;
use std::collections::HashSet;
use uuid::Uuid;

#[allow(dead_code)]
pub const TIPO_EVENTO_GASTO_GRUPO: &str = "gasto_grupo";

#[allow(dead_code)]
pub const LIMITE_EVENTOS_CAMBIOS: usize = 100;

#[allow(async_fn_in_trait)]
pub trait RepositorioSincronizacion {
    async fn consultar_cambios_paginados(
        &self,
        usuario_id: Uuid,
        desde: i64,
    ) -> Result<PaginaCambiosDb, ()>;
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatosParteGasto {
    pub grupo_id: Uuid,
    pub gasto_id: Uuid,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub moneda: String,
    pub monto_parte: String,
    pub recibio_residuo: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoCambio {
    id: Uuid,
    posicion: i64,
    tipo: String,
    datos: DatosParteGasto,
}

#[allow(dead_code)]
impl EventoCambio {
    pub fn nuevo_gasto_grupo(
        id: Uuid,
        posicion: i64,
        datos: DatosParteGasto,
    ) -> Result<Self, &'static str> {
        if posicion <= 0 {
            return Err("La posición del evento debe ser mayor que cero");
        }

        Ok(Self {
            id,
            posicion,
            tipo: String::from(TIPO_EVENTO_GASTO_GRUPO),
            datos,
        })
    }

    pub fn desde_evento_db(evento: EventoUsuario) -> Result<Self, &'static str> {
        if evento.posicion <= 0 {
            return Err("La posición del evento debe ser mayor que cero");
        }

        let datos = DatosParteGasto {
            grupo_id: evento.grupo_id,
            gasto_id: evento.gasto_id,
            concepto: evento.concepto,
            fecha: evento.fecha,
            moneda: evento.moneda,
            monto_parte: evento.monto_parte,
            recibio_residuo: evento.recibio_residuo,
        };

        Ok(Self {
            id: evento.id,
            posicion: evento.posicion,
            tipo: evento.tipo,
            datos,
        })
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn posicion(&self) -> i64 {
        self.posicion
    }

    pub fn tipo(&self) -> &str {
        &self.tipo
    }

    pub fn datos(&self) -> &DatosParteGasto {
        &self.datos
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorDestinatarios {
    GrupoNoAccesible,
    SinParticipantes,
    ParticipanteDuplicado(Uuid),
    ParticipanteNoMiembro(Uuid),
}

#[allow(dead_code)]
impl ErrorDestinatarios {
    pub fn a_error_gasto(self) -> ErrorGasto {
        match self {
            Self::GrupoNoAccesible => ErrorGasto::SinAcceso,
            Self::SinParticipantes | Self::ParticipanteDuplicado(_) => {
                ErrorGasto::Invalido("Selecciona participantes únicos.".into())
            }
            Self::ParticipanteNoMiembro(_) => {
                ErrorGasto::Invalido("Cada participante debe ser miembro del grupo.".into())
            }
        }
    }
}

pub fn filtrar_destinatarios_evento(
    solicitante_id: Uuid,
    miembros_activos: &HashSet<Uuid>,
    participantes_gasto: &[Uuid],
) -> Result<Vec<Uuid>, ErrorDestinatarios> {
    if miembros_activos.is_empty() || !miembros_activos.contains(&solicitante_id) {
        return Err(ErrorDestinatarios::GrupoNoAccesible);
    }

    if participantes_gasto.is_empty() {
        return Err(ErrorDestinatarios::SinParticipantes);
    }

    let mut vistos = HashSet::with_capacity(participantes_gasto.len());
    let mut destinatarios = Vec::with_capacity(participantes_gasto.len());

    for &participante_id in participantes_gasto {
        if !miembros_activos.contains(&participante_id) {
            return Err(ErrorDestinatarios::ParticipanteNoMiembro(participante_id));
        }
        if !vistos.insert(participante_id) {
            return Err(ErrorDestinatarios::ParticipanteDuplicado(participante_id));
        }
        destinatarios.push(participante_id);
    }

    destinatarios.sort();
    Ok(destinatarios)
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCursorCambios {
    CursorInvalido(&'static str),
}

#[allow(dead_code)]
pub fn validar_cursor_desde(desde: Option<&str>) -> Result<i64, ErrorCursorCambios> {
    let Some(texto) = desde else {
        return Ok(0);
    };

    if texto.is_empty() || !texto.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ErrorCursorCambios::CursorInvalido(
            "El cursor desde debe ser un entero mayor o igual a cero.",
        ));
    }

    texto.parse::<i64>().map_err(|_| {
        ErrorCursorCambios::CursorInvalido("El cursor desde excede el rango permitido.")
    })
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoCambioRespuesta {
    pub id: Uuid,
    pub cursor: i64,
    pub tipo: String,
    pub grupo_id: Uuid,
    pub grupo_nombre: String,
    pub gasto_id: Uuid,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub moneda: String,
    pub monto_parte: String,
    pub incluye_centimos_redondeo: bool,
}

#[allow(dead_code)]
impl EventoCambioRespuesta {
    pub fn desde_evento_db(
        evento: EventoUsuario,
        grupo_nombre: String,
    ) -> Result<Self, &'static str> {
        if evento.posicion <= 0 {
            return Err("El cursor del evento debe ser mayor que cero");
        }

        Ok(Self {
            id: evento.id,
            cursor: evento.posicion,
            tipo: evento.tipo,
            grupo_id: evento.grupo_id,
            grupo_nombre,
            gasto_id: evento.gasto_id,
            concepto: evento.concepto,
            fecha: evento.fecha,
            moneda: evento.moneda,
            monto_parte: evento.monto_parte,
            incluye_centimos_redondeo: evento.recibio_residuo,
        })
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RespuestaCambios {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<Uuid>,
    pub eventos: Vec<EventoCambioRespuesta>,
    pub nuevo_cursor: i64,
    pub hay_mas: bool,
}

#[allow(dead_code)]
impl RespuestaCambios {
    pub fn nueva(
        eventos: Vec<EventoCambioRespuesta>,
        nuevo_cursor: i64,
        hay_mas: bool,
    ) -> Result<Self, &'static str> {
        if nuevo_cursor < 0 {
            return Err("El nuevo cursor no puede ser negativo");
        }
        if eventos.len() > LIMITE_EVENTOS_CAMBIOS {
            return Err("El lote supera el máximo de 100 eventos");
        }

        Ok(Self {
            usuario_id: None,
            eventos,
            nuevo_cursor,
            hay_mas,
        })
    }
}

pub fn construir_respuesta_cambios(
    pagina: PaginaCambiosDb,
) -> Result<RespuestaCambios, &'static str> {
    let eventos = pagina
        .eventos
        .into_iter()
        .map(|item| EventoCambioRespuesta::desde_evento_db(item.evento, item.grupo_nombre))
        .collect::<Result<Vec<_>, _>>()?;

    RespuestaCambios::nueva(eventos, pagina.nuevo_cursor, pagina.hay_mas)
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorCambios {
    CursorInvalido(&'static str),
    Interno,
}

pub async fn obtener_cambios_con_puerto<R: RepositorioSincronizacion>(
    repo: &R,
    usuario_id: Uuid,
    desde_raw: Option<&str>,
) -> Result<RespuestaCambios, ErrorCambios> {
    let desde = validar_cursor_desde(desde_raw).map_err(|e| match e {
        ErrorCursorCambios::CursorInvalido(msg) => ErrorCambios::CursorInvalido(msg),
    })?;
    let pagina = repo
        .consultar_cambios_paginados(usuario_id, desde)
        .await
        .map_err(|_| ErrorCambios::Interno)?;
    let mut respuesta = construir_respuesta_cambios(pagina).map_err(|_| ErrorCambios::Interno)?;
    respuesta.usuario_id = Some(usuario_id);
    Ok(respuesta)
}

#[cfg(test)]
mod tests;
