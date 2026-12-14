//! Persistencia de eventos inmutables, valoraciones e historial de sugerencias en SQLite.

use super::{RepositorioSqlite, iniciar_escritura};
use crate::domain::{EventoLibro, RepositorioEventos};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};

impl crate::domain::RelojDominio for RepositorioSqlite {
    fn ahora(&self) -> DateTime<Utc> {
        Utc::now()
    }
}
impl crate::domain::GeneradorIdDominio for RepositorioSqlite {
    fn nuevo_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

impl crate::domain::HistorialSugerencias for RepositorioSqlite {
    fn historial_para_sugerencias(&self) -> Result<Vec<crate::domain::EntradaHistorial>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json FROM eventos_libro WHERE tipo = 'MovimientoRegistrado'",
            )
            .map_err(|e| e.to_string())?;
        let filas = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut entradas = Vec::new();
        for fila in filas {
            let (id, tipo, momento, dispositivo_origen, datos_json) =
                fila.map_err(|e| e.to_string())?;
            let momento_registro = DateTime::parse_from_rfc3339(&momento)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| "El libro contiene una fecha de registro inválida.".to_string())?;
            let evento = EventoLibro {
                id,
                tipo,
                momento_registro,
                dispositivo_origen,
                datos_json,
            };
            if let Some(entrada) = crate::domain::entrada_historial_desde_evento(&evento) {
                entradas.push(entrada);
            }
        }
        crate::domain::ordenar_historial(&mut entradas);
        Ok(entradas)
    }
}

impl RepositorioEventos for RepositorioSqlite {
    fn obtener_eventos_categorias(&self) -> Result<Vec<EventoLibro>, String> {
        let conn = self.abrir()?;

        leer_eventos_categorias(&conn)
    }
    fn obtener_eventos_historial_presupuestos(&self) -> Result<Vec<EventoLibro>, String> {
        let conn = self.abrir()?;

        let tipos = crate::domain::TIPOS_EVENTOS_CATEGORIAS
            .into_iter()
            .chain(crate::domain::TIPOS_EVENTOS_PRESUPUESTOS);

        leer_eventos_sql(
            &conn,
            "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
            FROM eventos_libro
            WHERE tipo IN (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params_from_iter(tipos),
        )
    }
    fn obtener_eventos_e9(&self) -> Result<Vec<EventoLibro>, String> {
        let conn = self.abrir()?;

        let eventos = leer_eventos_sql(
            &conn,
            "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
            FROM eventos_libro
            WHERE tipo IN (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params_from_iter(crate::domain::TIPOS_EVENTOS_E9),
        )?;

        let ordenados = crate::domain::ordenar_eventos_determinista(&eventos);

        Ok(ordenados.into_iter().cloned().collect())
    }
    fn guardar_evento_local(&mut self, evento: &EventoLibro) -> Result<(), String> {
        crate::domain::validar_datos_evento_e9(evento).map_err(|e| e.mensaje)?;
        let mut conn = self.abrir()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;

        let mut eventos = leer_eventos(&tx)?;

        for e in &eventos {
            if e.id == evento.id {
                return Err("El identificador ya pertenece a otro evento.".into());
            }
        }

        let momento = crate::domain::momento_causal(evento.momento_registro, &eventos)?;
        let mut nuevo = evento.clone();
        nuevo.momento_registro = momento;
        eventos.push(nuevo);

        // Revisamos el libro antes de guardar
        if let Err(e) = crate::domain::validar_proyeccion_eventos(&eventos) {
            return Err(e.mensaje);
        }

        tx.execute(
            "INSERT INTO eventos_libro
            (id, tipo, momento_registro, dispositivo_origen, datos_json)
            VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                evento.id,
                evento.tipo,
                momento.to_rfc3339(),
                evento.dispositivo_origen,
                evento.datos_json
            ],
        )
        .map_err(|e| e.to_string())?;
        if cambia_valoraciones(&evento.tipo) {
            // Ya tenemos los eventos junto al que acabamos de guardar
            completar_valoraciones_con_eventos(&tx, &eventos)?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
        crate::domain::validar_datos_evento_e9(evento).map_err(|e| e.mensaje)?;

        let mut conn = self.abrir()?;
        let tx = iniciar_escritura(&mut conn)?;

        let encontrados = leer_eventos_sql(
            &tx,
            "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
            FROM eventos_libro WHERE id = ?1",
            params![evento.id],
        )?;

        // Si ya tenemos este evento no lo guardamos de nuevo
        if let Some(anterior) = encontrados.first() {
            if !crate::domain::eventos_equivalentes(anterior, evento) {
                return Err("El ID ya pertenece a otro evento.".into());
            }

            return tx.commit().map_err(|e| e.to_string());
        }
        if cambia_valoraciones(&evento.tipo) {
            completar_valoraciones(&tx)?;
        }
        if crate::domain::TIPOS_EVENTOS_E9.contains(&evento.tipo.as_str())
            || evento.tipo == "ValoracionIngresoFijada"
            || evento.tipo == "TransferenciaRegistrada"
        {
            let mut eventos = leer_eventos(&tx)?;
            eventos.push(evento.clone());

            crate::domain::validar_proyeccion_eventos(&eventos).map_err(|e| e.mensaje)?;
        }

        tx.execute(
            "INSERT INTO eventos_libro
            (id, tipo, momento_registro, dispositivo_origen, datos_json)
            VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                evento.id,
                evento.tipo,
                evento.momento_registro.to_rfc3339(),
                evento.dispositivo_origen,
                evento.datos_json,
            ],
        )
        .map_err(|e| e.to_string())?;
        if cambia_valoraciones(&evento.tipo) {
            completar_valoraciones(&tx)?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
        let conn = self.abrir()?;
        leer_eventos(&conn)
    }
}
pub(super) fn cambia_valoraciones(tipo: &str) -> bool {
    matches!(
        tipo,
        "MovimientoRegistrado" | "GastoDeGrupoAplicado" | "TasaRegistrada" | "TasaEliminada"
    )
}

// Guardamos las valoraciones en la misma transaccion
pub(super) fn completar_valoraciones(conn: &Connection) -> Result<(), String> {
    let eventos = leer_eventos(conn)?;
    completar_valoraciones_con_eventos(conn, &eventos)
}

pub(super) fn completar_valoraciones_con_eventos(
    conn: &Connection,
    eventos: &[EventoLibro],
) -> Result<(), String> {
    let nuevas = crate::domain::fijaciones_faltantes(eventos).map_err(|e| e.mensaje)?;

    for ev in nuevas {
        conn.execute(
            "INSERT INTO eventos_libro
            (id, tipo, momento_registro, dispositivo_origen, datos_json)
            VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ev.id,
                ev.tipo,
                ev.momento_registro.to_rfc3339(),
                ev.dispositivo_origen,
                ev.datos_json
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}
pub(super) fn leer_eventos(conn: &Connection) -> Result<Vec<EventoLibro>, String> {
    leer_eventos_sql(
        conn,
        "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
        FROM eventos_libro ORDER BY rowid ASC",
        [],
    )
}

pub(super) fn leer_eventos_categorias(conn: &Connection) -> Result<Vec<EventoLibro>, String> {
    // Los movimientos suelen ser la mayoría del libro. Recorrer en orden de
    // fila evita ordenar los resultados de varias búsquedas por tipo.
    leer_eventos_sql(
        conn,
        "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
            FROM eventos_libro NOT INDEXED
            WHERE tipo IN (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ORDER BY rowid ASC",
        rusqlite::params_from_iter(crate::domain::TIPOS_EVENTOS_CATEGORIAS),
    )
}

/// Parsea rápidamente timestamps RFC3339 en UTC (`YYYY-MM-DDTHH:MM:SS(.fffffffff)?(Z|+00:00)`)
/// y recurre al parser completo de `chrono` para otros desplazamientos válidos.
fn parse_rfc3339_utc(s: &str) -> Result<DateTime<Utc>, String> {
    let b = s.as_bytes();
    if b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b'T' || b[10] == b't')
        && b[13] == b':'
        && b[16] == b':'
    {
        let d2 = |i: usize| -> Option<u32> {
            let a = b[i];
            let c = b[i + 1];
            if a.is_ascii_digit() && c.is_ascii_digit() {
                Some(((a - b'0') as u32) * 10 + (c - b'0') as u32)
            } else {
                None
            }
        };
        if let (Some(y_hi), Some(y_lo), Some(mo), Some(day), Some(h), Some(mi), Some(se)) =
            (d2(0), d2(2), d2(5), d2(8), d2(11), d2(14), d2(17))
        {
            let mut idx = 19;
            let mut nanos: u32 = 0;
            if idx < b.len() && b[idx] == b'.' {
                idx += 1;
                let start = idx;
                let mut mult = 100_000_000u32;
                while idx < b.len() && b[idx].is_ascii_digit() {
                    if mult > 0 {
                        nanos += ((b[idx] - b'0') as u32) * mult;
                        mult /= 10;
                    }
                    idx += 1;
                }
                if idx == start {
                    idx = 0; // fuerza fallback
                }
            }
            let es_utc = idx > 0
                && ((idx + 1 == b.len() && (b[idx] == b'Z' || b[idx] == b'z'))
                    || (idx + 6 == b.len() && &b[idx..] == b"+00:00"));
            if es_utc
                && let Some(fecha) =
                    chrono::NaiveDate::from_ymd_opt((y_hi * 100 + y_lo) as i32, mo, day)
                && let Some(hora) = chrono::NaiveTime::from_hms_nano_opt(h, mi, se, nanos)
            {
                return Ok(DateTime::<Utc>::from_naive_utc_and_offset(
                    fecha.and_time(hora),
                    Utc,
                ));
            }
        }
    }

    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| "El libro contiene una fecha de registro inválida.".to_string())
}

fn leer_eventos_sql(
    conn: &Connection,
    sql: &str,
    valores: impl rusqlite::Params,
) -> Result<Vec<EventoLibro>, String> {
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;

    let mut filas = stmt.query(valores).map_err(|e| e.to_string())?;
    let mut eventos = Vec::new();

    // Leemos cada fila y armamos el evento sin guardar una tupla aparte
    while let Some(fila) = filas.next().map_err(|e| e.to_string())? {
        let momento = fila.get_ref(2).map_err(|e| e.to_string())?;
        let momento_str = momento.as_str().map_err(|e| e.to_string())?;

        let momento_registro = parse_rfc3339_utc(momento_str)?;

        eventos.push(EventoLibro {
            id: fila.get(0).map_err(|e| e.to_string())?,
            tipo: fila.get(1).map_err(|e| e.to_string())?,
            momento_registro,
            dispositivo_origen: fila.get(3).map_err(|e| e.to_string())?,
            datos_json: fila.get(4).map_err(|e| e.to_string())?,
        });
    }

    Ok(eventos)
}
