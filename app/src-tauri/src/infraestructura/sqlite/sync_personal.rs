//! Fusión transaccional de eventos y marcadores de sincronización personal en SQLite.

use super::eventos::leer_eventos;
use super::{RepositorioSqlite, fecha_sync_utc, iniciar_escritura};
use crate::domain::{EventoLibro, EventoRechazado, ResultadoFusion};
use chrono::Utc;
use cuentas_claras_aplicacion::sincronizacion_personal::{
    CLAVE_ULTIMA_SYNC, ConflictoSync, conflictos_con_estado, conflictos_para_guardar,
};
use rusqlite::{Connection, params};
use std::collections::HashSet;

impl RepositorioSqlite {
    pub fn lotes_leidos_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare("SELECT lote_clave FROM sync_personal_lotes_leidos WHERE destino_clave = ?1")
            .map_err(|e| e.to_string())?;
        let filas = stmt
            .query_map([destino_clave], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for f in filas {
            set.insert(f.map_err(|e| e.to_string())?);
        }
        Ok(set)
    }

    // Usamos la misma conexion para guardar los marcadores
    fn guardar_marcas_sync(
        conn: &Connection,
        destino: &str,
        lotes: &[String],
        ids: &[String],
    ) -> Result<(), String> {
        for lote in lotes {
            conn.execute(
                "INSERT OR IGNORE INTO sync_personal_lotes_leidos
                 (destino_clave, lote_clave, leido_en) VALUES (?1, ?2, ?3)",
                params![destino, lote, Utc::now().to_rfc3339()],
            )
            .map_err(|_| "No se pudo guardar el lote leido.".to_string())?;
        }

        for id in ids {
            conn.execute(
                "INSERT OR IGNORE INTO sync_personal_eventos_enviados
                 (destino_clave, evento_id) VALUES (?1, ?2)",
                params![destino, id],
            )
            .map_err(|_| "No se pudo guardar el identificador del evento.".to_string())?;
        }

        Ok(())
    }

    pub fn eventos_enviados_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(
                "SELECT evento_id FROM sync_personal_eventos_enviados WHERE destino_clave = ?1",
            )
            .map_err(|e| e.to_string())?;
        let filas = stmt
            .query_map([destino_clave], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for f in filas {
            set.insert(f.map_err(|e| e.to_string())?);
        }
        Ok(set)
    }

    pub fn confirmar_publicacion_sync(
        &self,
        destino: &str,
        lotes: &[String],
        ids: &[String],
        ultima: &str,
    ) -> Result<(), String> {
        let ultima = fecha_sync_utc(ultima)?;
        let mut conn = self.abrir()?;
        let tx = iniciar_escritura(&mut conn)?;

        Self::guardar_marcas_sync(&tx, destino, lotes, ids)?;

        tx.execute(
            "INSERT OR REPLACE INTO config_local (clave, valor) VALUES (?1, ?2)",
            params![CLAVE_ULTIMA_SYNC, ultima],
        )
        .map_err(|_| "No se pudo guardar la fecha de sincronizacion.".to_string())?;

        tx.commit()
            .map_err(|_| "No se pudo confirmar la sincronizacion.".to_string())
    }

    pub fn listar_conflictos_sync(&self) -> Result<Vec<EventoRechazado>, String> {
        let mut conn = self.abrir()?;

        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut conflictos = Vec::new();

        let mut stmt = tx
            .prepare("SELECT evento_id, tipo, motivo, servidor_id FROM sync_personal_conflictos")
            .map_err(|e| e.to_string())?;

        let filas = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|e| e.to_string())?;

        // Guardamos los datos de cada conflicto
        for fila in filas {
            let (id, tipo, motivo, servidor_id) = fila.map_err(|e| e.to_string())?;

            let rechazo = EventoRechazado {
                evento_id: id,
                tipo,
                motivo,
                resuelto: false,
            };

            let conflicto = ConflictoSync {
                rechazo,
                servidor_id,
            };

            conflictos.push(conflicto);
        }

        drop(stmt);

        if conflictos.is_empty() {
            return Ok(Vec::new());
        }

        // Revisamos que conflictos ya se resolvieron
        let eventos = leer_eventos(&tx)?;
        tx.commit().map_err(|e| e.to_string())?;

        conflictos_con_estado(conflictos, &eventos)
    }

    pub fn fusionar_eventos(
        &mut self,
        entrantes: &[EventoLibro],
    ) -> Result<ResultadoFusion, String> {
        self.fusionar_eventos_locales(entrantes, false, None)
    }

    pub fn fusionar_eventos_sync(
        &mut self,
        entrantes: &[EventoLibro],
    ) -> Result<ResultadoFusion, String> {
        self.fusionar_eventos_locales(entrantes, true, None)
    }
    pub fn recibir_lotes_sync(
        &mut self,
        entrantes: &[EventoLibro],
        destino: &str,
        lotes: &[String],
        ids: &[String],
    ) -> Result<ResultadoFusion, String> {
        self.fusionar_eventos_locales(entrantes, true, Some((destino, lotes, ids)))
    }
    fn fusionar_eventos_locales(
        &mut self,
        entrantes: &[EventoLibro],
        guardar_conflictos: bool,
        marcas: Option<(&str, &[String], &[String])>,
    ) -> Result<ResultadoFusion, String> {
        let mut conn = self
            .abrir()
            .map_err(|_| "No se pudo abrir la base de datos local.".to_string())?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "No se pudo iniciar la importación.".to_string())?;

        let existentes = leer_eventos(&tx)
            .map_err(|_| "No se pudieron leer los eventos locales del libro.".to_string())?;
        let (nuevos, res) =
            cuentas_claras_aplicacion::fusion_eventos::preparar_fusion(&existentes, entrantes)
                .map_err(|e| e.mensaje)?;

        for ev in &nuevos {
            tx.execute(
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
            .map_err(|_| "No se pudo guardar el evento.".to_string())?;
        }
        // Guardamos los rechazos antes de confirmar la fusion.
        if guardar_conflictos && !res.rechazados.is_empty() {
            let libro = leer_eventos(&tx)?;
            let conflictos = conflictos_para_guardar(&libro, entrantes, &res.rechazados);

            for c in conflictos {
                tx.execute(
                    "INSERT INTO sync_personal_conflictos
                    (evento_id, tipo, motivo, servidor_id) VALUES (?1, ?2, ?3, ?4)
                    ON CONFLICT(evento_id, tipo) DO UPDATE SET servidor_id = CASE
                        WHEN sync_personal_conflictos.servidor_id = excluded.servidor_id
                        THEN excluded.servidor_id ELSE NULL END",
                    params![
                        c.rechazo.evento_id,
                        c.rechazo.tipo,
                        c.rechazo.motivo,
                        c.servidor_id
                    ],
                )
                .map_err(|_| "No se pudo guardar el conflicto de sincronizacion.".to_string())?;
            }
        }
        // Si falla un marcador tampoco se guardan los eventos ni los conflictos
        if let Some((destino, lotes, ids)) = marcas {
            Self::guardar_marcas_sync(&tx, destino, lotes, ids)?;
        }
        tx.commit()
            .map_err(|_| "No se pudo terminar la importación.".to_string())?;

        Ok(res)
    }
}

impl cuentas_claras_aplicacion::respaldo::RepositorioFusion for RepositorioSqlite {
    fn fusionar_eventos(&mut self, entrantes: &[EventoLibro]) -> Result<ResultadoFusion, String> {
        RepositorioSqlite::fusionar_eventos(self, entrantes)
    }
}

impl cuentas_claras_aplicacion::sincronizacion_personal::RepositorioSincronizacionPersonal
    for RepositorioSqlite
{
    fn recibir_lotes_sync(
        &mut self,
        entrantes: &[EventoLibro],
        destino: &str,
        lotes: &[String],
        ids: &[String],
    ) -> Result<ResultadoFusion, String> {
        RepositorioSqlite::recibir_lotes_sync(self, entrantes, destino, lotes, ids)
    }

    fn listar_conflictos_sync(&self) -> Result<Vec<EventoRechazado>, String> {
        RepositorioSqlite::listar_conflictos_sync(self)
    }
    fn dispositivo_id(&self) -> Result<String, String> {
        RepositorioSqlite::dispositivo_id(self)
    }
    fn guardar_config_local(&self, clave: &str, valor: &str) -> Result<(), String> {
        RepositorioSqlite::guardar_config_local(self, clave, valor)
    }
    fn obtener_config_local(&self, clave: &str) -> Result<Option<String>, String> {
        RepositorioSqlite::obtener_config_local(self, clave)
    }
    fn eliminar_config_local(&self, clave: &str) -> Result<(), String> {
        RepositorioSqlite::eliminar_config_local(self, clave)
    }
    fn lotes_leidos_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
        RepositorioSqlite::lotes_leidos_destino(self, destino_clave)
    }
    fn eventos_enviados_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
        RepositorioSqlite::eventos_enviados_destino(self, destino_clave)
    }
    fn confirmar_publicacion_sync(
        &self,
        destino: &str,
        lotes: &[String],
        ids: &[String],
        ultima: &str,
    ) -> Result<(), String> {
        RepositorioSqlite::confirmar_publicacion_sync(self, destino, lotes, ids, ultima)
    }
}

