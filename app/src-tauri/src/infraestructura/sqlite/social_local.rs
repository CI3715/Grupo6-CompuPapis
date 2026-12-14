//! Estado local de grupos, partes pendientes, cola offline y cursores de sincronización grupal.

mod cola;
mod cursor;
mod resoluciones;
mod vinculos;

use super::eventos::{completar_valoraciones, leer_eventos};
use super::{
    CATEGORIA_GRUPO_POR_DEFECTO, EventoCambioRecibido, PendienteAplicarDb, RepositorioSqlite,
    fecha_sync_utc, iniciar_escritura,
};
use crate::domain::{EventoLibro, id_derivado_evento_servidor};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};

pub(super) fn validar_parte(
    id: &str,
    grupo: &str,
    gasto: &str,
    concepto: &str,
    fecha: &str,
    monto: &str,
) -> Result<(), String> {
    if [id, grupo, gasto, concepto]
        .iter()
        .any(|v| v.trim().is_empty())
        || chrono::NaiveDate::parse_from_str(fecha, "%Y-%m-%d").is_err()
        || rust_decimal::Decimal::from_str_exact(monto)
            .map_or(true, |n| n < rust_decimal::Decimal::ZERO || n.scale() > 8)
    {
        return Err("La parte del gasto de grupo contiene datos inválidos.".into());
    }
    Ok(())
}

fn monto_parte_grupo(
    texto: &str,
    codigo: &str,
    monedas: &[crate::domain::Moneda],
) -> Result<crate::domain::Monto, String> {
    // Buscamos la moneda entre las que tiene el usuario
    let moneda = crate::domain::buscar_moneda_en(codigo, monedas).map_err(|e| e.mensaje)?;

    // Leemos el monto sin redondearlo
    let mut cant = rust_decimal::Decimal::from_str_exact(texto)
        .map_err(|_| "El monto del gasto de grupo no es valido.".to_string())?;

    if cant.scale() > 8 {
        return Err("El monto tiene mas de 8 decimales.".into());
    }

    // Quitamos los ceros sobrantes si hace falta
    if cant.scale() > moneda.decimales {
        cant = cant.normalize();
    }

    // Vemos que el monto tenga los decimales de su moneda
    crate::domain::Monto::desde_str_con_moneda(&cant.to_string(), &moneda, "monto", true)
        .map_err(|e| e.mensaje)
}

impl RepositorioSqlite {
    fn momentos_cuentas(eventos: &[EventoLibro]) -> HashMap<String, DateTime<Utc>> {
        let mut momentos = HashMap::new();

        // Buscamos los eventos donde se crearon las cuentas
        for ev in eventos {
            if ev.tipo != "CuentaCreada" {
                continue;
            }

            let datos =
                match serde_json::from_str::<crate::domain::DatosCuentaCreada>(&ev.datos_json) {
                    Ok(d) => d,
                    Err(_) => continue,
                };

            // Si ya tenemos el momento de esa cuenta no lo cambiamos
            momentos
                .entry(datos.cuenta_id)
                .or_insert(ev.momento_registro);
        }

        momentos
    }

    fn gastos_aplicados(conn: &Connection) -> Result<HashSet<String>, String> {
        let sql = "SELECT json_extract(datos_json, '$.evento_servidor_id')
                   FROM eventos_libro WHERE tipo = 'GastoDeGrupoAplicado'";

        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;

        let filas = stmt
            .query_map([], |fila| fila.get::<_, Option<String>>(0))
            .map_err(|e| e.to_string())?;

        let mut ids = HashSet::new();

        // Guardamos los ids para no tener que buscarlos uno por uno en la bd
        for fila in filas {
            let dato = fila.map_err(|e| e.to_string())?;

            if let Some(id) = dato {
                ids.insert(id);
            }
        }

        Ok(ids)
    }

    fn momento_determinista_gasto_grupo(
        momentos: &HashMap<String, DateTime<Utc>>,
        cuenta_id: &str,
        fecha_gasto: &str,
    ) -> DateTime<Utc> {
        let fecha = NaiveDate::parse_from_str(fecha_gasto, "%Y-%m-%d");

        let base = match fecha {
            Ok(dia) => match dia.and_hms_opt(0, 0, 0) {
                Some(hora) => DateTime::<Utc>::from_naive_utc_and_offset(hora, Utc),
                None => Utc::now(),
            },
            Err(_) => Utc::now(),
        };

        // Buscamos cuando se creo la cuenta
        if let Some(mc) = momentos.get(cuenta_id).copied()
            && base <= mc
        {
            return mc + chrono::Duration::milliseconds(1);
        }

        base
    }

    pub fn aplicar_lote_cambios(
        &mut self,
        nuevo_cursor: i64,
        eventos_cambio: Vec<EventoCambioRecibido>,
    ) -> Result<usize, String> {
        self.aplicar_lote_cambios_con_fecha(nuevo_cursor, eventos_cambio, None)
    }

    pub fn aplicar_lote_cambios_con_fecha(
        &mut self,
        nuevo_cursor: i64,
        eventos_cambio: Vec<EventoCambioRecibido>,
        fecha: Option<&str>,
    ) -> Result<usize, String> {
        if nuevo_cursor < 0 {
            return Err("El cursor no puede ser negativo.".into());
        }

        let mut conn = self.abrir()?;
        let tx = iniciar_escritura(&mut conn)?;
        // Leemos el libro una vez antes de aplicar las partes
        let eventos = leer_eventos(&tx)?;
        let (cuentas, monedas, categorias) =
            crate::domain::datos_para_gastos_grupo(&eventos).map_err(|e| e.mensaje)?;
        let momentos = Self::momentos_cuentas(&eventos);

        let mut stmt = tx
            .prepare(&self.sql("SELECT grupo_id, categoria FROM categorias_grupos"))
            .map_err(|e| e.to_string())?;
        let selecciones: HashMap<String, String> = stmt
            .query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        // Sacamos la categoria de cada grupo sin volver a leer el libro
        let mut categorias_por_grupo: HashMap<String, String> = HashMap::new();
        let mut ids_categoria_por_grupo: HashMap<String, Option<String>> = HashMap::new();
        for ev in &eventos_cambio {
            if ev.tipo != "gasto_grupo" || categorias_por_grupo.contains_key(&ev.grupo_id) {
                continue;
            }

            let grupo = ev.grupo_id.trim();
            if grupo.is_empty() {
                return Err("Los datos del grupo son inválidos.".into());
            }

            let guardada = selecciones.get(grupo).map(String::as_str);
            let (categoria, id) =
                cuentas_claras_aplicacion::sugerencias::categoria_grupo_con_catalogo(
                    &categorias,
                    guardada,
                );

            ids_categoria_por_grupo.insert(ev.grupo_id.clone(), id);
            categorias_por_grupo.insert(ev.grupo_id.clone(), categoria);
        }

        // Tenemos las cuentas de los grupos en memoria
        let mut stmt_cuentas = tx
            .prepare(&self.sql("SELECT grupo_id, cuenta_id FROM cuentas_grupos"))
            .map_err(|e| e.to_string())?;
        let cuentas_por_grupo: HashMap<String, String> = stmt_cuentas
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt_cuentas);

        // Tambien guardamos los gastos que ya se aplicaron
        let mut ya_aplicados = Self::gastos_aplicados(&tx)?;
        let mut aplicados = 0;

        for ev in eventos_cambio {
            if ev.tipo != "gasto_grupo" {
                continue;
            }

            if ya_aplicados.contains(&ev.id) {
                continue;
            }

            validar_parte(
                &ev.id,
                &ev.grupo_id,
                &ev.gasto_id,
                &ev.concepto,
                &ev.fecha,
                &ev.monto_parte,
            )?;
            tx.execute(
                &self
                    .sql("INSERT OR IGNORE INTO monedas_grupos (grupo_id, moneda) VALUES (?1, ?2)"),
                params![ev.grupo_id, ev.moneda],
            )
            .map_err(|e| e.to_string())?;
            let moneda_grupo: String = tx
                .query_row(
                    &self.sql("SELECT moneda FROM monedas_grupos WHERE grupo_id = ?1"),
                    [&ev.grupo_id],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())?;
            if moneda_grupo != ev.moneda {
                return Err("La moneda recibida no coincide con la del grupo.".into());
            }

            if let Some(cuenta_id) = cuentas_por_grupo.get(&ev.grupo_id) {
                let categoria = categorias_por_grupo
                    .get(&ev.grupo_id)
                    .cloned()
                    .unwrap_or_else(|| {
                        cuentas_claras_aplicacion::sugerencias::CATEGORIA_GRUPO_POR_DEFECTO
                            .to_string()
                    });
                let cuenta = cuentas
                    .cuentas
                    .iter()
                    .find(|c| c.id() == cuenta_id)
                    .ok_or("La cuenta personal no existe o no está activa.")?;
                if cuenta.moneda() != ev.moneda {
                    return Err("La moneda de la cuenta no coincide con la del grupo.".into());
                }
                let monto = monto_parte_grupo(&ev.monto_parte, &ev.moneda, &monedas)?;
                let momento_gasto =
                    Self::momento_determinista_gasto_grupo(&momentos, cuenta_id, &ev.fecha);
                let datos = crate::domain::DatosGastoDeGrupoAplicado {
                    movimiento_id: id_derivado_evento_servidor(
                        "cuentas-claras:gasto-grupo-mov",
                        &ev.id,
                    ),
                    cuenta_id: cuenta_id.clone(),
                    evento_servidor_id: ev.id.clone(),
                    grupo_id: ev.grupo_id.clone(),
                    gasto_id: ev.gasto_id.clone(),
                    concepto: format!("{} · {}", ev.grupo_nombre, ev.concepto),
                    fecha: ev.fecha.clone(),
                    monto,
                    incluye_centimos_redondeo: ev.incluye_centimos_redondeo,
                    categoria_id: ids_categoria_por_grupo.get(&ev.grupo_id).cloned().flatten(),
                    categoria: Some(categoria.clone()),
                };

                let evento = EventoLibro {
                    id: crate::domain::id_evento_gasto_grupo_con_categoria(
                        &ev.id, cuenta_id, &categoria,
                    ),
                    tipo: "GastoDeGrupoAplicado".to_string(),
                    momento_registro: momento_gasto,
                    dispositivo_origen: "servidor".to_string(),
                    datos_json: serde_json::to_string(&datos).map_err(|e| e.to_string())?,
                };

                tx.execute(
                    "INSERT OR IGNORE INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        evento.id,
                        evento.tipo,
                        evento.momento_registro.to_rfc3339(),
                        evento.dispositivo_origen,
                        evento.datos_json
                    ],
                )
                .map_err(|e| e.to_string())?;

                tx.execute(
                    &self.sql("DELETE FROM pendientes_aplicar WHERE id = ?1"),
                    params![ev.id],
                )
                .map_err(|e| e.to_string())?;

                aplicados += 1;
                ya_aplicados.insert(ev.id);
            } else {
                tx.execute(
                    &self.sql("INSERT OR REPLACE INTO pendientes_aplicar
                     (id, gasto_id, grupo_id, grupo_nombre, concepto, fecha, moneda, monto_parte, recibio_residuo)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
                    params![
                        ev.id,
                        ev.gasto_id,
                        ev.grupo_id,
                        ev.grupo_nombre,
                        ev.concepto,
                        ev.fecha,
                        ev.moneda,
                        ev.monto_parte,
                        if ev.incluye_centimos_redondeo { 1 } else { 0 }
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
        }

        // Guardamos el cursor y la fecha en la misma transaccion
        self.guardar_cursor_y_fecha(&tx, nuevo_cursor, fecha)?;

        if aplicados > 0 {
            completar_valoraciones(&tx)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(aplicados)
    }
}
