use crate::domain::EventoRechazado;
use crate::domain::{
    EventoLibro, RepositorioEventos, ResultadoFusion, id_derivado_evento_servidor,
};
use chrono::{DateTime, NaiveDate, Utc};
use cuentas_claras_aplicacion::sincronizacion_personal::{
    CLAVE_ULTIMA_SYNC, ConflictoSync, conflictos_con_estado, conflictos_para_guardar,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[path = "sqlite_repo/integridad.rs"]
mod integridad;
#[path = "sqlite_repo/libros.rs"]
mod libros;
#[path = "sqlite_repo/migraciones.rs"]
mod migraciones;
#[path = "sqlite_repo/sugerencias.rs"]
mod sugerencias;

const CATEGORIA_GRUPO_POR_DEFECTO: &str =
    cuentas_claras_aplicacion::sugerencias::CATEGORIA_GRUPO_POR_DEFECTO;

const TABLAS_POR_USUARIO: [&str; 6] = [
    "cuentas_grupos",
    "monedas_grupos",
    "pendientes_aplicar",
    "cola_gastos",
    "estado_sincronizacion",
    "categorias_grupos",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendienteAplicarDb {
    pub id: String,
    pub gasto_id: String,
    pub grupo_id: String,
    pub grupo_nombre: String,
    pub concepto: String,
    pub fecha: String,
    pub moneda: String,
    pub monto_parte: String,
    pub recibio_residuo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GastoEnColaDb {
    pub clave: String,
    pub grupo_id: String,
    pub concepto: String,
    pub monto: String,
    pub datos_json: String,
    pub estado: String,
    pub motivo: Option<String>,
    pub creado_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventoCambioRecibido {
    pub id: String,
    pub cursor: i64,
    pub tipo: String,
    pub grupo_id: String,
    pub grupo_nombre: String,
    pub gasto_id: String,
    pub concepto: String,
    pub fecha: String,
    pub moneda: String,
    pub monto_parte: String,
    pub incluye_centimos_redondeo: bool,
}

fn validar_parte(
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

#[derive(Clone)]
pub struct RepositorioSqlite {
    ruta_db: PathBuf,
    usuario: Option<String>,
    cache_sugerencias: Arc<Mutex<Option<sugerencias::CacheSugerencias>>>,
}

fn error_sqlite(e: rusqlite::Error) -> String {
    // Vemos si el error fue porque la bd estaba ocupada
    if let rusqlite::Error::SqliteFailure(ref fallo, _) = e
        && (fallo.code == rusqlite::ErrorCode::DatabaseBusy
            || fallo.code == rusqlite::ErrorCode::DatabaseLocked)
    {
        return "La base de datos esta ocupada. Intenta de nuevo.".into();
    }

    e.to_string()
}

fn fecha_sync_utc(texto: &str) -> Result<String, String> {
    let fecha = DateTime::parse_from_rfc3339(texto)
        .map_err(|_| "La fecha de sincronizacion no es valida.".to_string())?;

    // Si ya esta en UTC dejamos el mismo formato
    if fecha.offset().local_minus_utc() == 0 {
        return Ok(texto.to_string());
    }

    Ok(fecha.with_timezone(&Utc).to_rfc3339())
}

fn abrir_conexion(ruta: &std::path::Path) -> Result<Connection, String> {
    let conn = Connection::open(ruta).map_err(error_sqlite)?;

    // Si alguien esta escribiendo esperamos hasta 5 segundos
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(error_sqlite)?;

    // No queremos perder los cambios que ya fueron confirmados
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(error_sqlite)?;

    Ok(conn)
}

fn iniciar_escritura(conn: &mut Connection) -> Result<rusqlite::Transaction<'_>, String> {
    // Pedimos el permiso de escritura antes de comenzar
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error_sqlite)?;

    Ok(tx)
}

impl RepositorioSqlite {
    pub fn inicializar(ruta_db: PathBuf) -> Result<Self, String> {
        if let Some(parent) = ruta_db.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut conn = abrir_conexion(&ruta_db)?;
        // Preparamos la bd y las valoraciones en una sola transaccion
        let tx = iniciar_escritura(&mut conn)?;
        // Actualizamos la bd antes de leer los datos del libro
        migraciones::actualizar_esquema(&tx)?;
        // Vemos si la bd quedo bien despues de actualizarla
        integridad::revisar_bd(&tx)?;

        let nuevo_dispositivo = uuid::Uuid::new_v4().to_string();

        tx.execute(
            "INSERT OR IGNORE INTO config_local (clave, valor) VALUES ('dispositivo_id', ?1)",
            params![nuevo_dispositivo],
        )
        .map_err(|e| e.to_string())?;

        let eventos = leer_eventos(&tx)?;

        // Si hay errores en el libro no agregamos nada
        if crate::domain::validar_proyeccion_eventos(&eventos).is_ok() {
            completar_valoraciones(&tx)?;
        }

        tx.commit().map_err(|e| e.to_string())?;
        // Activamos WAL para poder leer mientras se guardan otros datos
        let modo: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |fila| fila.get(0))
            .map_err(error_sqlite)?;

        if modo != "wal" {
            return Err("No se pudo activar WAL en la base de datos.".into());
        }
        Ok(Self {
            ruta_db,
            usuario: None,
            cache_sugerencias: Arc::default(),
        })
    }

    fn abrir(&self) -> Result<Connection, String> {
        abrir_conexion(&self.ruta_db)
    }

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

    pub fn dispositivo_id(&self) -> Result<String, String> {
        let conn = self.abrir()?;
        conn.query_row(
            "SELECT valor FROM config_local WHERE clave = 'dispositivo_id'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
    }

    pub fn obtener_config_local(&self, clave: &str) -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        self.abrir()?
            .query_row(
                "SELECT valor FROM config_local WHERE clave = ?1",
                [clave],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn guardar_config_local(&self, clave: &str, valor: &str) -> Result<(), String> {
        self.abrir()?
            .execute(
                "INSERT OR REPLACE INTO config_local (clave, valor) VALUES (?1, ?2)",
                params![clave, valor],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn eliminar_config_local(&self, clave: &str) -> Result<(), String> {
        self.abrir()?
            .execute("DELETE FROM config_local WHERE clave = ?1", [clave])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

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

    fn sql(&self, texto: &str) -> String {
        let mut resultado = texto.to_owned();
        if let Some(usuario) = &self.usuario {
            for tabla in TABLAS_POR_USUARIO {
                resultado = resultado.replace(tabla, &format!("{tabla}_{usuario}"));
            }
        }
        resultado
    }

    pub fn para_usuario(&self, usuario_id: &str) -> Result<Self, String> {
        self.preparar_usuario(usuario_id, false)
    }

    fn preparar_usuario(&self, usuario_id: &str, permitir_legado: bool) -> Result<Self, String> {
        let id = uuid::Uuid::parse_str(usuario_id).map_err(|_| "Usuario inválido.".to_string())?;

        let usuario = id.simple().to_string();
        // Si el repo ya es de un usuario no lo usamos para otro
        if let Some(actual) = &self.usuario
            && actual != &usuario
        {
            return Err("El repositorio pertenece a otro usuario.".into());
        }

        let mut conn = self.abrir()?;

        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;

        let propietario: Option<String> = tx
            .query_row(
                "SELECT valor FROM config_local WHERE clave = 'libro_propietario'",
                [],
                |fila| fila.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if let Some(propietario) = propietario
            && propietario != usuario
        {
            return Err("El libro pertenece a otro usuario.".into());
        }

        let legado: i64 = tx.query_row(
            "SELECT (SELECT COUNT(*) FROM cuentas_grupos) + (SELECT COUNT(*) FROM monedas_grupos) + (SELECT COUNT(*) FROM pendientes_aplicar) + (SELECT COUNT(*) FROM cola_gastos) + (SELECT COUNT(*) FROM estado_sincronizacion) + (SELECT COUNT(*) FROM categorias_grupos)",
            [], |row| row.get(0),
        ).map_err(|e| e.to_string())?;

        if legado > 0 && !permitir_legado {
            return Err("Hay datos de sincronización anteriores sin usuario identificado; se conservan y requieren migración antes de continuar.".into());
        }

        let repo = Self {
            ruta_db: self.ruta_db.clone(),
            usuario: Some(usuario),
            cache_sugerencias: Arc::clone(&self.cache_sugerencias),
        };

        let mut n = 0;

        // Contamos cuantas tablas tenemos de este usuario
        for tabla in TABLAS_POR_USUARIO {
            let nombre = repo.sql(tabla);

            if integridad::existe_tabla(&tx, &nombre)? {
                n += 1;
            }
        }

        let clave_tablas = format!("tablas_usuario_{}", id.simple());

        let registrado: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM config_local WHERE clave = ?1)",
                params![&clave_tablas],
                |fila| fila.get(0),
            )
            .map_err(error_sqlite)?;

        // Las versiones anteriores aun no tenian la tabla de categorias
        let anterior = n == 5 && !integridad::existe_tabla(&tx, &repo.sql("categorias_grupos"))?;

        if n != TABLAS_POR_USUARIO.len() && (registrado || (n != 0 && !anterior)) {
            return Err("Faltan tablas de sincronizacion del usuario.".into());
        }

        if n != TABLAS_POR_USUARIO.len() {
            for tabla in TABLAS_POR_USUARIO {
                let original: String = tx
                    .query_row(
                        "SELECT sql FROM sqlite_master WHERE type='table' AND name=?1",
                        [tabla],
                        |fila| fila.get(0),
                    )
                    .map_err(|e| e.to_string())?;

                let definicion =
                    repo.sql(&original.replacen("CREATE TABLE ", "CREATE TABLE IF NOT EXISTS ", 1));

                tx.execute_batch(&definicion).map_err(|e| e.to_string())?;
            }
        }

        // Vemos que las tablas tengan la estructura que necesitamos
        for tabla in TABLAS_POR_USUARIO {
            let nombre = repo.sql(tabla);

            integridad::revisar_tabla(&tx, &nombre, &tx, tabla)?;
        }

        integridad::revisar_datos_sociales(&tx, &repo)?;
        // Dejamos guardado que el usuario ya tiene todas sus tablas
        tx.execute(
            "INSERT OR IGNORE INTO config_local (clave, valor) VALUES (?1, '1')",
            params![&clave_tablas],
        )
        .map_err(error_sqlite)?;

        tx.commit().map_err(|e| e.to_string())?;

        Ok(repo)
    }

    pub fn vincular_datos_anteriores(&self, usuario_id: &str) -> Result<(), String> {
        let destino = self.preparar_usuario(usuario_id, true)?;
        let mut conn = self.abrir()?;
        let tx = iniciar_escritura(&mut conn)?;
        for tabla in TABLAS_POR_USUARIO {
            let nombre_destino = destino.sql(tabla);
            let existentes: i64 = tx
                .query_row(
                    &format!("SELECT COUNT(*) FROM {nombre_destino}"),
                    [],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())?;
            if existentes > 0 {
                return Err("La sesión ya tiene datos de sincronización; no se pueden reemplazar con datos anteriores.".into());
            }
            tx.execute(
                &format!("INSERT INTO {nombre_destino} SELECT * FROM {tabla}"),
                [],
            )
            .map_err(|e| e.to_string())?;
            tx.execute(&format!("DELETE FROM {tabla}"), [])
                .map_err(|e| e.to_string())?;
        }
        // Revisamos los datos antes de pasarlos al usuario
        integridad::revisar_datos_sociales(&tx, &destino)?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn guardar_moneda_grupo(&self, grupo_id: &str, moneda: &str) -> Result<(), String> {
        if grupo_id.trim().is_empty() || moneda.trim().is_empty() {
            return Err("Los datos del grupo son inválidos.".into());
        }
        let conn = self.abrir()?;
        conn.execute(
            &self.sql(
                "INSERT INTO monedas_grupos (grupo_id, moneda) VALUES (?1, ?2)
            ON CONFLICT(grupo_id) DO UPDATE SET moneda = excluded.moneda",
            ),
            params![grupo_id, moneda],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn obtener_moneda_grupo(&self, grupo_id: &str) -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        self.abrir()?
            .query_row(
                &self.sql("SELECT moneda FROM monedas_grupos WHERE grupo_id = ?1"),
                [grupo_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }
    /// Resuelve un conflicto de gasto de grupo a partir del identificador del evento en
    /// conflicto (el que muestra el informe de fusión). Busca ese evento en el libro local,
    /// obtiene el gasto del servidor y registra la decisión con `resolver_cuenta_gasto_grupo`.
    pub fn resolver_conflicto_gasto_grupo(
        &mut self,
        evento_id: &str,
        cuenta_id: &str,
    ) -> Result<(), String> {
        let servidor_id = {
            let conn = self.abrir()?;
            let no_resoluble: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sync_personal_conflictos
                 WHERE evento_id = ?1 AND tipo = 'GastoDeGrupoAplicado'
                 AND servidor_id IS NULL)",
                    [evento_id],
                    |fila| fila.get(0),
                )
                .map_err(|e| e.to_string())?;

            if no_resoluble {
                return Err("Este conflicto no se resuelve solo eligiendo una cuenta.".into());
            }
            let eventos = leer_eventos(&conn)?;
            let evento = eventos
                .iter()
                .find(|e| e.id == evento_id)
                .ok_or("El evento indicado no está en el libro.")?;
            crate::domain::servidor_id_de_gasto_de_grupo(evento)
                .ok_or("El evento indicado no es un gasto de grupo.")?
        };
        self.resolver_cuenta_gasto_grupo(&servidor_id, cuenta_id)
    }
    /// Registra la decisión del usuario sobre a qué cuenta se aplica un gasto de grupo ya
    /// aplicado. Agrega un evento nuevo e inmutable; no toca ni borra el gasto original.
    /// Todo ocurre en una sola transacción: si algo falla, el libro queda como estaba.
    pub fn resolver_cuenta_gasto_grupo(
        &mut self,
        evento_servidor_id: &str,
        cuenta_id: &str,
    ) -> Result<(), String> {
        let cuentas = crate::domain::ejecutar_listar_cuentas(self).map_err(|e| e.mensaje)?;
        let cuenta = cuentas
            .cuentas
            .iter()
            .find(|c| c.id() == cuenta_id)
            .ok_or("La cuenta personal no existe o no está activa.")?;
        let moneda_cuenta = cuenta.moneda();
        // Se lee antes de abrir la transacción: puede escribir la primera vez.
        let dispositivo = self.dispositivo_id().map_err(|e| e.to_string())?;

        let mut conn = self.abrir()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let eventos = leer_eventos(&tx)?;

        let moneda_gasto = eventos
            .iter()
            .filter(|e| e.tipo == "GastoDeGrupoAplicado")
            .filter_map(|e| {
                serde_json::from_str::<crate::domain::DatosGastoDeGrupoAplicado>(&e.datos_json).ok()
            })
            .find(|d| d.evento_servidor_id == evento_servidor_id)
            .map(|d| d.monto.moneda().to_string())
            .ok_or("Ese gasto de grupo no está en el libro.")?;
        if moneda_gasto.as_str() != moneda_cuenta {
            return Err("La moneda de la cuenta no coincide con la del gasto.".into());
        }

        let datos = crate::domain::DatosGastoDeGrupoCuentaResuelta {
            evento_servidor_id: evento_servidor_id.to_string(),
            cuenta_id: cuenta_id.to_string(),
        };
        // Posterior a todo lo que hay en el libro: la última resolución gana.
        let momento = crate::domain::momento_causal(chrono::Utc::now(), &eventos)?;
        let evento = EventoLibro {
            id: uuid::Uuid::new_v4().to_string(),
            tipo: "GastoDeGrupoCuentaResuelta".to_string(),
            momento_registro: momento,
            dispositivo_origen: dispositivo,
            datos_json: serde_json::to_string(&datos).map_err(|e| e.to_string())?,
        };

        // Vemos si la decision realmente se puede aplicar antes de guardarla
        let mut candidato = eventos;
        candidato.push(evento.clone());
        let estados =
            crate::domain::estado_resoluciones_gastos(&candidato).map_err(|e| e.mensaje)?;

        match estados.get(evento_servidor_id) {
            Some(Ok(())) => {}
            Some(Err(motivo)) => return Err(motivo.clone()),
            None => return Err("No se pudo aplicar la resolucion.".into()),
        }

        tx.execute(
            "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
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
        tx.commit().map_err(|e| e.to_string())
    }
    pub fn elegir_cuenta_grupo_verificada(
        &mut self,
        grupo_id: &str,
        cuenta_id: &str,
    ) -> Result<usize, String> {
        let moneda = self
            .obtener_moneda_grupo(grupo_id)?
            .ok_or("Actualiza los datos del grupo antes de elegir una cuenta.")?;
        let cuentas = crate::domain::ejecutar_listar_cuentas(self).map_err(|e| e.mensaje)?;
        let cuenta = cuentas
            .cuentas
            .iter()
            .find(|c| c.id() == cuenta_id)
            .ok_or("La cuenta personal no existe o no está activa.")?;
        if cuenta.moneda() != moneda {
            return Err("La moneda de la cuenta no coincide con la del grupo.".into());
        }
        self.elegir_cuenta_grupo(grupo_id, cuenta_id)
    }

    pub fn obtener_cuenta_grupo(&self, grupo_id: &str) -> Result<Option<String>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(&self.sql("SELECT cuenta_id FROM cuentas_grupos WHERE grupo_id = ?1"))
            .map_err(|e| e.to_string())?;
        let mut filas = stmt
            .query_map([grupo_id], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        if let Some(fila) = filas.next() {
            Ok(Some(fila.map_err(|e| e.to_string())?))
        } else {
            Ok(None)
        }
    }

    /// Nombre vigente de una categoría de GASTO (los gastos de grupo siempre son gastos).
    /// Aquí se engancha el archivado: una categoría archivada debe devolver `None`.
    fn categoria_gasto_vigente(&self, nombre: &str) -> Result<Option<String>, String> {
        let buscado = nombre.trim().to_lowercase();
        if buscado.is_empty() {
            return Ok(None);
        }
        let categorias = crate::domain::ejecutar_listar_categorias(self).map_err(|e| e.mensaje)?;
        Ok(categorias
            .into_iter()
            .find(|c| {
                c.tipo == crate::domain::TipoMovimiento::Gasto && c.nombre.to_lowercase() == buscado
            })
            .map(|c| c.nombre))
    }

    /// Categoría elegida por el usuario para el grupo; `None` si no eligió ninguna.
    pub fn obtener_categoria_grupo(&self, grupo_id: &str) -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        self.abrir()?
            .query_row(
                &self.sql("SELECT categoria FROM categorias_grupos WHERE grupo_id = ?1"),
                [grupo_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    /// Guarda la categoría personal del grupo. Solo se aplica a las partes futuras:
    /// no modifica ningún evento ya guardado en el libro.
    pub fn elegir_categoria_grupo(&self, grupo_id: &str, categoria: &str) -> Result<(), String> {
        if grupo_id.trim().is_empty() {
            return Err("Los datos del grupo son inválidos.".into());
        }
        let oficial = self
            .categoria_gasto_vigente(categoria)?
            .ok_or("La categoría elegida no existe o no es una categoría de gastos.")?;
        self.abrir()?
            .execute(
                &self.sql(
                    "INSERT INTO categorias_grupos (grupo_id, categoria) VALUES (?1, ?2)
                     ON CONFLICT(grupo_id) DO UPDATE SET categoria = excluded.categoria",
                ),
                params![grupo_id, oficial],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Categoría que llevará la próxima parte del grupo: la elegida si sigue vigente;
    /// si no hay selección o dejó de estar disponible, «Otros gastos».
    pub fn categoria_efectiva_grupo(&self, grupo_id: &str) -> Result<String, String> {
        if let Some(elegida) = self.obtener_categoria_grupo(grupo_id)?
            && let Some(vigente) = self.categoria_gasto_vigente(&elegida)?
        {
            return Ok(vigente);
        }
        Ok(CATEGORIA_GRUPO_POR_DEFECTO.to_string())
    }

    pub fn elegir_cuenta_grupo(
        &mut self,
        grupo_id: &str,
        cuenta_id: &str,
    ) -> Result<usize, String> {
        // Esperamos a que se acabe otra escritura antes de elegir la cuenta
        let mut conn = self.abrir()?;
        let tx = iniciar_escritura(&mut conn)?;
        // Usamos los datos del mismo libro durante toda la transaccion
        let eventos = leer_eventos(&tx)?;
        let (cuentas, monedas, categorias) =
            crate::domain::datos_para_gastos_grupo(&eventos).map_err(|e| e.mensaje)?;
        let momentos = Self::momentos_cuentas(&eventos);

        let cuenta = cuentas
            .cuentas
            .iter()
            .find(|c| c.id() == cuenta_id)
            .ok_or("La cuenta personal no existe o no está activa.")?;
        let moneda_cuenta = cuenta.moneda();

        // Buscamos la categoria que habia elegido para el grupo
        if grupo_id.trim().is_empty() {
            return Err("Los datos del grupo son inválidos.".into());
        }

        let guardada: Option<String> = tx
            .query_row(
                &self.sql("SELECT categoria FROM categorias_grupos WHERE grupo_id = ?1"),
                [grupo_id.trim()],
                |fila| fila.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let (categoria, categoria_id) =
            cuentas_claras_aplicacion::sugerencias::categoria_grupo_con_catalogo(
                &categorias,
                guardada.as_deref(),
            );

        tx.execute(
            &self
                .sql("INSERT OR REPLACE INTO cuentas_grupos (grupo_id, cuenta_id) VALUES (?1, ?2)"),
            params![grupo_id, cuenta_id],
        )
        .map_err(|e| e.to_string())?;

        let mut stmt = tx
            .prepare(
                &self.sql("SELECT id, gasto_id, grupo_id, grupo_nombre, concepto, fecha, moneda, monto_parte, recibio_residuo
                 FROM pendientes_aplicar WHERE grupo_id = ?1 ORDER BY rowid ASC"),
            )
            .map_err(|e| e.to_string())?;

        let pendientes: Vec<PendienteAplicarDb> = stmt
            .query_map([grupo_id], |row| {
                Ok(PendienteAplicarDb {
                    id: row.get(0)?,
                    gasto_id: row.get(1)?,
                    grupo_id: row.get(2)?,
                    grupo_nombre: row.get(3)?,
                    concepto: row.get(4)?,
                    fecha: row.get(5)?,
                    moneda: row.get(6)?,
                    monto_parte: row.get(7)?,
                    recibio_residuo: row.get::<_, i64>(8)? != 0,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        if pendientes.iter().any(|p| p.moneda != moneda_cuenta) {
            return Err("La moneda de la cuenta no coincide con la del grupo.".into());
        }

        let ya_aplicados = Self::gastos_aplicados(&tx)?;
        let mut aplicados = 0;
        for p in pendientes {
            validar_parte(
                &p.id,
                &p.grupo_id,
                &p.gasto_id,
                &p.concepto,
                &p.fecha,
                &p.monto_parte,
            )?;
            // Si ya estaba aplicado solo quitamos la parte pendiente
            if ya_aplicados.contains(&p.id) {
                tx.execute(
                    &self.sql("DELETE FROM pendientes_aplicar WHERE id = ?1"),
                    params![p.id],
                )
                .map_err(|e| e.to_string())?;
                continue;
            }
            let monto = monto_parte_grupo(&p.monto_parte, &p.moneda, &monedas)?;
            let momento_gasto =
                Self::momento_determinista_gasto_grupo(&momentos, cuenta_id, &p.fecha);
            let datos = crate::domain::DatosGastoDeGrupoAplicado {
                movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", &p.id),
                cuenta_id: cuenta_id.to_string(),
                evento_servidor_id: p.id.clone(),
                grupo_id: p.grupo_id.clone(),
                gasto_id: p.gasto_id.clone(),
                concepto: format!("{} · {}", p.grupo_nombre, p.concepto),
                fecha: p.fecha.clone(),
                monto,
                incluye_centimos_redondeo: p.recibio_residuo,
                categoria_id: categoria_id.clone(),
                categoria: Some(categoria.clone()),
            };

            let evento = EventoLibro {
                id: crate::domain::id_evento_gasto_grupo_con_categoria(
                    &p.id, cuenta_id, &categoria,
                ),
                tipo: "GastoDeGrupoAplicado".to_string(),
                momento_registro: momento_gasto,
                dispositivo_origen: "servidor".to_string(),
                datos_json: serde_json::to_string(&datos).map_err(|e| e.to_string())?,
            };

            tx.execute(
                "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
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
                params![p.id],
            )
            .map_err(|e| e.to_string())?;

            aplicados += 1;
        }
        if aplicados > 0 {
            completar_valoraciones(&tx)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(aplicados)
    }

    pub fn listar_pendientes_aplicar(&self) -> Result<Vec<PendienteAplicarDb>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(
                &self.sql("SELECT id, gasto_id, grupo_id, grupo_nombre, concepto, fecha, moneda, monto_parte, recibio_residuo
                 FROM pendientes_aplicar ORDER BY rowid ASC"),
            )
            .map_err(|e| e.to_string())?;
        let filas = stmt
            .query_map([], |row| {
                Ok(PendienteAplicarDb {
                    id: row.get(0)?,
                    gasto_id: row.get(1)?,
                    grupo_id: row.get(2)?,
                    grupo_nombre: row.get(3)?,
                    concepto: row.get(4)?,
                    fecha: row.get(5)?,
                    moneda: row.get(6)?,
                    monto_parte: row.get(7)?,
                    recibio_residuo: row.get::<_, i64>(8)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn listar_cola_gastos(&self) -> Result<Vec<GastoEnColaDb>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(&self.sql(
                "SELECT clave, grupo_id, concepto, monto, datos_json, estado, motivo, creado_en
                 FROM cola_gastos ORDER BY rowid ASC",
            ))
            .map_err(|e| e.to_string())?;
        let filas = stmt
            .query_map([], |row| {
                Ok(GastoEnColaDb {
                    clave: row.get(0)?,
                    grupo_id: row.get(1)?,
                    concepto: row.get(2)?,
                    monto: row.get(3)?,
                    datos_json: row.get(4)?,
                    estado: row.get(5)?,
                    motivo: row.get(6)?,
                    creado_en: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn encolar_gasto(
        &mut self,
        clave: &str,
        grupo_id: &str,
        concepto: &str,
        monto: &str,
        datos_json: &str,
    ) -> Result<(), String> {
        let conn = self.abrir()?;
        let creado_en = Utc::now().to_rfc3339();
        conn.execute(
            &self.sql("INSERT OR REPLACE INTO cola_gastos (clave, grupo_id, concepto, monto, datos_json, estado, motivo, creado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pendiente', NULL, ?6)"),
            params![clave, grupo_id, concepto, monto, datos_json, creado_en],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn marcar_gasto_rechazado(&mut self, clave: &str, motivo: &str) -> Result<(), String> {
        let conn = self.abrir()?;
        conn.execute(
            &self.sql("UPDATE cola_gastos SET estado = 'rechazado', motivo = ?1 WHERE clave = ?2"),
            params![motivo, clave],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn eliminar_de_cola(&mut self, clave: &str) -> Result<(), String> {
        let conn = self.abrir()?;
        conn.execute(
            &self.sql("DELETE FROM cola_gastos WHERE clave = ?1"),
            params![clave],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn obtener_cursor_sincronizacion(&self) -> Result<i64, String> {
        let conn = self.abrir()?;
        self.cursor_en(&conn)
    }

    fn cursor_en(&self, conn: &Connection) -> Result<i64, String> {
        let sql = self.sql("SELECT valor FROM estado_sincronizacion WHERE clave = 'ultimo_cursor'");
        let mut stmt = conn.prepare(&sql).map_err(error_sqlite)?;
        let mut filas = stmt.query([]).map_err(error_sqlite)?;

        // Si aun no hemos sincronizado dejamos el cursor en 0
        let mut cursor = 0;

        if let Some(f) = filas.next().map_err(error_sqlite)? {
            let valor: String = f.get(0).map_err(error_sqlite)?;

            cursor = match valor.parse::<i64>() {
                Ok(n) => n,
                Err(_) => return Err("El cursor no es valido.".into()),
            };
        }

        if cursor < 0 {
            return Err("El cursor no es valido.".into());
        }

        Ok(cursor)
    }

    fn guardar_cursor_y_fecha(
        &self,
        tx: &Connection,
        nuevo_cursor: i64,
        fecha: Option<&str>,
    ) -> Result<(), String> {
        if nuevo_cursor < 0 {
            return Err("El cursor no puede ser negativo.".into());
        }

        let antes = self.cursor_en(tx)?;

        // No queremos que el cursor vuelva hacia atras
        if antes > nuevo_cursor {
            return Ok(());
        }

        let sql = self.sql("INSERT OR REPLACE INTO estado_sincronizacion (clave, valor) VALUES ('ultimo_cursor', ?1)");
        tx.execute(&sql, params![nuevo_cursor.to_string()])
            .map_err(error_sqlite)?;

        // Guardamos la fecha si ya terminamos de sincronizar
        if let Some(f) = fecha {
            let f = fecha_sync_utc(f)?;
            let sql = self.sql("INSERT OR REPLACE INTO estado_sincronizacion (clave, valor) VALUES ('ultima_sincronizacion', ?1)");
            tx.execute(&sql, params![f]).map_err(error_sqlite)?;
        }

        Ok(())
    }

    pub fn reiniciar_cursor_sincronizacion(&mut self) -> Result<(), String> {
        let conn = self.abrir()?;
        conn.execute(
            &self.sql("INSERT OR REPLACE INTO estado_sincronizacion (clave, valor) VALUES ('ultimo_cursor', '0')"),
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn obtener_ultima_sincronizacion(&self) -> Result<Option<String>, String> {
        let conn = self.abrir()?;
        let mut stmt = conn
            .prepare(&self.sql(
                "SELECT valor FROM estado_sincronizacion WHERE clave = 'ultima_sincronizacion'",
            ))
            .map_err(|e| e.to_string())?;
        let mut filas = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        if let Some(fila) = filas.next() {
            let fecha = fila.map_err(|e| e.to_string())?;
            Ok(Some(fecha_sync_utc(&fecha)?))
        } else {
            Ok(None)
        }
    }

    pub fn registrar_sincronizacion_exitosa(&self) -> Result<(), String> {
        self.abrir()?.execute(
            &self.sql("INSERT OR REPLACE INTO estado_sincronizacion (clave, valor) VALUES ('ultima_sincronizacion', ?1)"),
            [Utc::now().to_rfc3339()],
        ).map_err(|e| e.to_string())?;
        Ok(())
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

impl cuentas_claras_aplicacion::sugerencias::RepositorioCategoriaGrupo for RepositorioSqlite {
    fn obtener_categoria_grupo(&self, grupo_id: &str) -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        self.abrir()?
            .query_row(
                &self.sql("SELECT categoria FROM categorias_grupos WHERE grupo_id = ?1"),
                [grupo_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    fn guardar_categoria_grupo(&self, grupo_id: &str, categoria: &str) -> Result<(), String> {
        self.abrir()?
            .execute(
                &self.sql(
                    "INSERT INTO categorias_grupos (grupo_id, categoria) VALUES (?1, ?2) ON CONFLICT(grupo_id) DO UPDATE SET categoria = excluded.categoria",
                ),
                params![grupo_id, categoria],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn limpiar_categoria_grupo(&self, grupo_id: &str) -> Result<(), String> {
        self.abrir()?
            .execute(
                &self.sql("DELETE FROM categorias_grupos WHERE grupo_id = ?1"),
                [grupo_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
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
fn cambia_valoraciones(tipo: &str) -> bool {
    matches!(
        tipo,
        "MovimientoRegistrado" | "GastoDeGrupoAplicado" | "TasaRegistrada" | "TasaEliminada"
    )
}

// Guardamos las valoraciones en la misma transaccion
fn completar_valoraciones(conn: &Connection) -> Result<(), String> {
    let eventos = leer_eventos(conn)?;
    completar_valoraciones_con_eventos(conn, &eventos)
}

fn completar_valoraciones_con_eventos(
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
fn leer_eventos(conn: &Connection) -> Result<Vec<EventoLibro>, String> {
    leer_eventos_sql(
        conn,
        "SELECT id, tipo, momento_registro, dispositivo_origen, datos_json
        FROM eventos_libro ORDER BY rowid ASC",
        [],
    )
}

fn leer_eventos_categorias(conn: &Connection) -> Result<Vec<EventoLibro>, String> {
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

        let momento_registro = DateTime::parse_from_rfc3339(momento_str)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|_| "El libro contiene una fecha de registro inválida.".to_string())?;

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

/// Copia verificada del libro anterior al cambiar el identificador de la aplicación.
/// SQLite Backup incluye páginas pendientes en WAL; el original nunca se reescribe.
/// Publicar mediante hard link evita reemplazar una base creada concurrentemente.
pub fn migrar_libro_anterior(
    anterior: &std::path::Path,
    nueva: &std::path::Path,
) -> Result<(), String> {
    if nueva.exists() || !anterior.exists() {
        return Ok(());
    }
    let directorio = nueva.parent().ok_or("Directorio de datos inválido")?;
    std::fs::create_dir_all(directorio).map_err(|e| e.to_string())?;
    let temporal = directorio.join(format!("migracion-{}.sqlite", uuid::Uuid::new_v4()));
    let resultado = (|| {
        let origen =
            Connection::open_with_flags(anterior, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| e.to_string())?;
        let mut destino = Connection::open(&temporal).map_err(|e| e.to_string())?;
        {
            let backup =
                rusqlite::backup::Backup::new(&origen, &mut destino).map_err(|e| e.to_string())?;
            if backup.step(-1).map_err(|e| e.to_string())? != rusqlite::backup::StepResult::Done {
                return Err(
                    "La base anterior está ocupada. Ciérrala y vuelve a abrir Cuentas Claras."
                        .into(),
                );
            }
        }
        let integridad: String = destino
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if integridad != "ok" {
            return Err("La copia de SQLite no superó la verificación de integridad.".into());
        }
        drop(destino);
        let copia = RepositorioSqlite::inicializar(temporal.clone())?;
        crate::domain::ejecutar_listar_cuentas(&copia).map_err(|e| e.mensaje)?;
        drop(copia);
        std::fs::hard_link(&temporal, nueva)
            .map_err(|e| format!("No se pudo publicar la copia sin sobrescribir datos: {e}"))?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&temporal);
    resultado
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::domain::ejecutar_crear_cuenta;

    #[test]
    fn probar_inmutabilidad_eventos() {
        // Creamos una BD de prueba
        let ruta = std::env::temp_dir().join(format!("prueba_{}.db", uuid::Uuid::new_v4()));

        let mut repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        // Creamos una cuenta y guardamos su evento
        ejecutar_crear_cuenta(&mut repo, "Cartera", "efectivo", "VES", "100.00", "prueba").unwrap();

        let conn = Connection::open(&ruta).unwrap();

        // Vemos si se puede cambiar el evento
        let cambiar = conn.execute(
            "UPDATE eventos_libro SET tipo = 'Otro' WHERE tipo = 'CuentaCreada'",
            [],
        );
        assert!(cambiar.is_err());

        // Vemos si se puede borrar el evento
        let borrar = conn.execute("DELETE FROM eventos_libro WHERE tipo = 'CuentaCreada'", []);
        assert!(borrar.is_err());

        // Vemos si el evento sigue guardado
        let eventos = repo.obtener_eventos().unwrap();
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].tipo, "CuentaCreada");

        // Borramos la BD de prueba
        drop(conn);
        drop(repo);
        std::fs::remove_file(ruta).unwrap();
    }

    #[test]
    fn persistencia_eventos_entrega9() {
        let ruta = std::env::temp_dir().join(format!("prueba_e9_{}.db", uuid::Uuid::new_v4()));

        let mut repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        let categoria = EventoLibro {
            id: "evento-1".into(),
            tipo: "CategoriaJerarquicaCreada".into(),
            momento_registro: Utc::now(),
            dispositivo_origen: "prueba".into(),
            datos_json: serde_json::json!({
                "categoria_id": "cat-1",
                "nombre": "Compras",
                "tipo": "gasto",
                "padre_id": null
            })
            .to_string(),
        };

        repo.guardar_evento_local(&categoria).unwrap();
        repo.guardar_evento(&categoria).unwrap();

        // Probamos un id de categoria repetido
        let mut repetido = categoria.clone();
        repetido.id = "evento-2".into();

        assert!(repo.guardar_evento_local(&repetido).is_err());

        // Intentamos cambiar el evento
        let mut cambiado = categoria.clone();
        cambiado.datos_json = "{}".into();

        assert!(repo.guardar_evento(&cambiado).is_err());

        assert_eq!(repo.obtener_eventos().unwrap(), vec![categoria.clone()]);

        drop(repo);

        // Vemos si se conservaron los datos
        let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        assert_eq!(repo.obtener_eventos().unwrap(), vec![categoria]);

        drop(repo);
        std::fs::remove_file(ruta).unwrap();
    }
}

pub mod entrega7_local {
    use super::*;
    use crate::domain::{
        DatosMovimientoRegistrado, Monto, TipoMovimiento, ejecutar_obtener_detalle_cuenta,
    };
    use rust_decimal::Decimal;
    use serde::{Deserialize, Serialize};
    use std::str::FromStr;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ParteGastoGrupo {
        pub evento_servidor_id: String,
        pub cursor: i64,
        pub grupo_id: String,
        pub grupo_nombre: String,
        pub gasto_id: String,
        pub concepto: String,
        pub fecha: String, // YYYY-MM-DD
        pub moneda: String,
        pub monto_parte: String,
        pub incluye_redondeo: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ItemColaGastoGrupo {
        pub id: String,
        pub idempotency_key: String,
        pub grupo_id: String,
        pub payload_json: String,
        pub estado: String, // "pendiente" | "enviado" | "rechazado"
        pub motivo_rechazo: Option<String>,
        pub creado_en: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    pub struct ResultadoAplicacionLote {
        pub aplicados: usize,
        pub omitidos_duplicados: usize,
        pub pendientes_sin_cuenta: usize,
        pub nuevo_cursor: i64,
    }

    pub fn inicializar_tablas_entrega7(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS grupo_cuentas (
                grupo_id TEXT PRIMARY KEY,
                cuenta_id TEXT NOT NULL,
                moneda TEXT NOT NULL,
                actualizado_en TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS partes_pendientes (
                evento_servidor_id TEXT PRIMARY KEY,
                cursor INTEGER NOT NULL,
                grupo_id TEXT NOT NULL,
                grupo_nombre TEXT NOT NULL,
                gasto_id TEXT NOT NULL,
                concepto TEXT NOT NULL,
                fecha TEXT NOT NULL,
                moneda TEXT NOT NULL,
                monto_parte TEXT NOT NULL,
                incluye_redondeo INTEGER NOT NULL DEFAULT 0,
                recibido_en TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS estado_sincronizacion_grupos (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                ultimo_cursor INTEGER NOT NULL DEFAULT 0,
                ultima_sincronizacion TEXT
            );

            INSERT OR IGNORE INTO estado_sincronizacion_grupos (id, ultimo_cursor)
            VALUES (1, 0);

            CREATE TABLE IF NOT EXISTS eventos_grupo_aplicados (
                evento_servidor_id TEXT PRIMARY KEY,
                movimiento_id TEXT NOT NULL,
                cuenta_id TEXT NOT NULL,
                aplicado_en TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS cola_gastos_grupo (
                id TEXT PRIMARY KEY,
                idempotency_key TEXT NOT NULL UNIQUE,
                grupo_id TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                estado TEXT NOT NULL DEFAULT 'pendiente',
                motivo_rechazo TEXT,
                creado_en TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_partes_pendientes_grupo
                ON partes_pendientes(grupo_id, cursor ASC);

            CREATE INDEX IF NOT EXISTS idx_cola_gastos_estado_orden
                ON cola_gastos_grupo(estado, creado_en ASC);
            ",
        )
        .map_err(|e| e.to_string())
    }

    fn construir_evento_gasto_grupo(
        parte: &ParteGastoGrupo,
        cuenta_id: &str,
        dispositivo_id: &str,
    ) -> Result<(EventoLibro, String), String> {
        let cantidad = Decimal::from_str(parte.monto_parte.trim())
            .map_err(|_| format!("Monto de parte inválido: {}", parte.monto_parte))?;
        let monto = Monto::desde_str_con_moneda(
            &cantidad.to_string(),
            &crate::domain::buscar_moneda_en(&parte.moneda, &crate::domain::catalogo_monedas())
                .map_err(|e| e.mensaje)?,
            "monto",
            false,
        )
        .map_err(|e| e.mensaje)?;

        let movimiento_id = uuid::Uuid::new_v4().to_string();
        let concepto_limpio = format!("{} {}", parte.grupo_nombre.trim(), parte.concepto.trim())
            .trim()
            .to_string();
        let nota = format!("[gasto-grupo] {}", concepto_limpio);

        let datos = DatosMovimientoRegistrado {
            movimiento_id: movimiento_id.clone(),
            cuenta_id: cuenta_id.to_string(),
            tipo: TipoMovimiento::Gasto,
            monto,
            fecha: parte.fecha.clone(),
            categoria: "Otros gastos".to_string(),
            categoria_id: None,
            nota: Some(nota),
        };

        let evento = EventoLibro {
            id: uuid::Uuid::new_v4().to_string(),
            tipo: "MovimientoRegistrado".to_string(),
            momento_registro: Utc::now(),
            dispositivo_origen: dispositivo_id.to_string(),
            datos_json: serde_json::to_string(&datos).map_err(|e| e.to_string())?,
        };

        Ok((evento, movimiento_id))
    }

    fn aplicar_parte_en_tx(
        tx: &rusqlite::Transaction<'_>,
        parte: &ParteGastoGrupo,
        cuenta_id: &str,
        dispositivo_id: &str,
    ) -> Result<bool, String> {
        let ya_aplicado: i64 = tx
            .query_row(
                "SELECT COUNT(1) FROM eventos_grupo_aplicados WHERE evento_servidor_id = ?1",
                params![parte.evento_servidor_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        if ya_aplicado > 0 {
            return Ok(false);
        }

        let (evento, movimiento_id) =
            construir_evento_gasto_grupo(parte, cuenta_id, dispositivo_id)?;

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
            "INSERT INTO eventos_grupo_aplicados (evento_servidor_id, movimiento_id, cuenta_id, aplicado_en)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                parte.evento_servidor_id,
                movimiento_id,
                cuenta_id,
                Utc::now().to_rfc3339()
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "DELETE FROM partes_pendientes WHERE evento_servidor_id = ?1",
            params![parte.evento_servidor_id],
        )
        .map_err(|e| e.to_string())?;

        Ok(true)
    }

    impl RepositorioSqlite {
        pub fn asegurar_tablas_entrega7(&self) -> Result<(), String> {
            let conn = self.abrir()?;
            inicializar_tablas_entrega7(&conn)
        }

        pub fn obtener_cursor_grupo(&self) -> Result<i64, String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            conn.query_row(
                "SELECT ultimo_cursor FROM estado_sincronizacion_grupos WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        }

        pub fn establecer_cursor_grupo(&self, nuevo_cursor: i64) -> Result<(), String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            conn.execute(
                "UPDATE estado_sincronizacion_grupos
                 SET ultimo_cursor = ?1, ultima_sincronizacion = ?2
                 WHERE id = 1",
                params![nuevo_cursor, Utc::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }

        pub fn asignar_cuenta_grupo(
            &mut self,
            grupo_id: &str,
            cuenta_id: &str,
            moneda: &str,
            dispositivo_id: &str,
        ) -> Result<usize, String> {
            self.asegurar_tablas_entrega7()?;
            let mut conn = self.abrir()?;
            let tx = conn.transaction().map_err(|e| e.to_string())?;

            tx.execute(
                "INSERT INTO grupo_cuentas (grupo_id, cuenta_id, moneda, actualizado_en)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(grupo_id) DO UPDATE SET
                     cuenta_id = excluded.cuenta_id,
                     moneda = excluded.moneda,
                     actualizado_en = excluded.actualizado_en",
                params![grupo_id, cuenta_id, moneda, Utc::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;

            let mut pendientes = Vec::new();
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT evento_servidor_id, cursor, grupo_id, grupo_nombre, gasto_id,
                                concepto, fecha, moneda, monto_parte, incluye_redondeo
                         FROM partes_pendientes
                         WHERE grupo_id = ?1 AND moneda = ?2
                         ORDER BY cursor ASC, rowid ASC",
                    )
                    .map_err(|e| e.to_string())?;

                let filas = stmt
                    .query_map(params![grupo_id, moneda], |row| {
                        let redondeo_int: i64 = row.get(9)?;
                        Ok(ParteGastoGrupo {
                            evento_servidor_id: row.get(0)?,
                            cursor: row.get(1)?,
                            grupo_id: row.get(2)?,
                            grupo_nombre: row.get(3)?,
                            gasto_id: row.get(4)?,
                            concepto: row.get(5)?,
                            fecha: row.get(6)?,
                            moneda: row.get(7)?,
                            monto_parte: row.get(8)?,
                            incluye_redondeo: redondeo_int != 0,
                        })
                    })
                    .map_err(|e| e.to_string())?;

                for fila in filas {
                    pendientes.push(fila.map_err(|e| e.to_string())?);
                }
            }

            let mut aplicados = 0usize;
            for parte in pendientes {
                if aplicar_parte_en_tx(&tx, &parte, cuenta_id, dispositivo_id)? {
                    aplicados += 1;
                }
            }
            if aplicados > 0 {
                super::completar_valoraciones(&tx)?;
            }
            tx.commit().map_err(|e| e.to_string())?;
            Ok(aplicados)
        }

        pub fn obtener_cuenta_y_moneda_grupo(
            &self,
            grupo_id: &str,
        ) -> Result<Option<(String, String)>, String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            let mut stmt = conn
                .prepare("SELECT cuenta_id, moneda FROM grupo_cuentas WHERE grupo_id = ?1")
                .map_err(|e| e.to_string())?;
            let mut rows = stmt
                .query_map(params![grupo_id], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?;
            match rows.next() {
                Some(item) => item.map(Some).map_err(|e| e.to_string()),
                None => Ok(None),
            }
        }

        pub fn listar_partes_pendientes(&self) -> Result<Vec<ParteGastoGrupo>, String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            let mut stmt = conn
                .prepare(
                    "SELECT evento_servidor_id, cursor, grupo_id, grupo_nombre, gasto_id,
                            concepto, fecha, moneda, monto_parte, incluye_redondeo
                     FROM partes_pendientes
                     ORDER BY cursor ASC, rowid ASC",
                )
                .map_err(|e| e.to_string())?;

            let filas = stmt
                .query_map([], |row| {
                    let redondeo_int: i64 = row.get(9)?;
                    Ok(ParteGastoGrupo {
                        evento_servidor_id: row.get(0)?,
                        cursor: row.get(1)?,
                        grupo_id: row.get(2)?,
                        grupo_nombre: row.get(3)?,
                        gasto_id: row.get(4)?,
                        concepto: row.get(5)?,
                        fecha: row.get(6)?,
                        moneda: row.get(7)?,
                        monto_parte: row.get(8)?,
                        incluye_redondeo: redondeo_int != 0,
                    })
                })
                .map_err(|e| e.to_string())?;

            let mut out = Vec::new();
            for f in filas {
                out.push(f.map_err(|e| e.to_string())?);
            }
            Ok(out)
        }

        pub fn aplicar_lote_eventos_grupo(
            &mut self,
            partes: &[ParteGastoGrupo],
            nuevo_cursor: i64,
            dispositivo_id: &str,
        ) -> Result<ResultadoAplicacionLote, String> {
            self.asegurar_tablas_entrega7()?;
            let mut conn = self.abrir()?;
            let tx = conn.transaction().map_err(|e| e.to_string())?;

            let mut aplicados = 0usize;
            let mut omitidos_duplicados = 0usize;
            let mut pendientes_sin_cuenta = 0usize;

            for parte in partes {
                let ya_aplicado: i64 = tx
                    .query_row(
                        "SELECT COUNT(1) FROM eventos_grupo_aplicados WHERE evento_servidor_id = ?1",
                        params![parte.evento_servidor_id],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;

                if ya_aplicado > 0 {
                    omitidos_duplicados += 1;
                    continue;
                }

                let cuenta_opt: Option<(String, String)> = {
                    let mut stmt = tx
                        .prepare("SELECT cuenta_id, moneda FROM grupo_cuentas WHERE grupo_id = ?1")
                        .map_err(|e| e.to_string())?;
                    let mut rows = stmt
                        .query_map(params![parte.grupo_id], |r| Ok((r.get(0)?, r.get(1)?)))
                        .map_err(|e| e.to_string())?;
                    match rows.next() {
                        Some(item) => Some(item.map_err(|e| e.to_string())?),
                        None => None,
                    }
                };

                match cuenta_opt {
                    Some((cuenta_id, moneda_cuenta)) if moneda_cuenta == parte.moneda => {
                        if aplicar_parte_en_tx(&tx, parte, &cuenta_id, dispositivo_id)? {
                            aplicados += 1;
                        } else {
                            omitidos_duplicados += 1;
                        }
                    }
                    _ => {
                        tx.execute(
                            "INSERT OR IGNORE INTO partes_pendientes
                             (evento_servidor_id, cursor, grupo_id, grupo_nombre, gasto_id,
                              concepto, fecha, moneda, monto_parte, incluye_redondeo, recibido_en)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                            params![
                                parte.evento_servidor_id,
                                parte.cursor,
                                parte.grupo_id,
                                parte.grupo_nombre,
                                parte.gasto_id,
                                parte.concepto,
                                parte.fecha,
                                parte.moneda,
                                parte.monto_parte,
                                if parte.incluye_redondeo { 1 } else { 0 },
                                Utc::now().to_rfc3339()
                            ],
                        )
                        .map_err(|e| e.to_string())?;
                        pendientes_sin_cuenta += 1;
                    }
                }
            }

            tx.execute(
                "UPDATE estado_sincronizacion_grupos
                 SET ultimo_cursor = ?1, ultima_sincronizacion = ?2
                 WHERE id = 1",
                params![nuevo_cursor, Utc::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
            if aplicados > 0 {
                super::completar_valoraciones(&tx)?;
            }
            tx.commit().map_err(|e| e.to_string())?;

            Ok(ResultadoAplicacionLote {
                aplicados,
                omitidos_duplicados,
                pendientes_sin_cuenta,
                nuevo_cursor,
            })
        }

        pub fn encolar_gasto_grupo_offline(
            &self,
            idempotency_key: &str,
            grupo_id: &str,
            payload_json: &str,
        ) -> Result<ItemColaGastoGrupo, String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;

            let existente: Option<ItemColaGastoGrupo> = {
                let mut stmt = conn
                    .prepare(
                        "SELECT id, idempotency_key, grupo_id, payload_json, estado, motivo_rechazo, creado_en
                         FROM cola_gastos_grupo WHERE idempotency_key = ?1",
                    )
                    .map_err(|e| e.to_string())?;
                let mut rows = stmt
                    .query_map(params![idempotency_key], |r| {
                        Ok(ItemColaGastoGrupo {
                            id: r.get(0)?,
                            idempotency_key: r.get(1)?,
                            grupo_id: r.get(2)?,
                            payload_json: r.get(3)?,
                            estado: r.get(4)?,
                            motivo_rechazo: r.get(5)?,
                            creado_en: r.get(6)?,
                        })
                    })
                    .map_err(|e| e.to_string())?;
                match rows.next() {
                    Some(item) => Some(item.map_err(|e| e.to_string())?),
                    None => None,
                }
            };

            if let Some(item) = existente {
                return Ok(item);
            }

            let item = ItemColaGastoGrupo {
                id: uuid::Uuid::new_v4().to_string(),
                idempotency_key: idempotency_key.to_string(),
                grupo_id: grupo_id.to_string(),
                payload_json: payload_json.to_string(),
                estado: "pendiente".to_string(),
                motivo_rechazo: None,
                creado_en: Utc::now().to_rfc3339(),
            };

            conn.execute(
                "INSERT INTO cola_gastos_grupo
                 (id, idempotency_key, grupo_id, payload_json, estado, motivo_rechazo, creado_en)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    item.id,
                    item.idempotency_key,
                    item.grupo_id,
                    item.payload_json,
                    item.estado,
                    item.motivo_rechazo,
                    item.creado_en
                ],
            )
            .map_err(|e| e.to_string())?;

            Ok(item)
        }

        pub fn listar_gastos_pendientes_cola(&self) -> Result<Vec<ItemColaGastoGrupo>, String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, idempotency_key, grupo_id, payload_json, estado, motivo_rechazo, creado_en
                     FROM cola_gastos_grupo
                     WHERE estado = 'pendiente'
                     ORDER BY creado_en ASC, rowid ASC",
                )
                .map_err(|e| e.to_string())?;

            let filas = stmt
                .query_map([], |r| {
                    Ok(ItemColaGastoGrupo {
                        id: r.get(0)?,
                        idempotency_key: r.get(1)?,
                        grupo_id: r.get(2)?,
                        payload_json: r.get(3)?,
                        estado: r.get(4)?,
                        motivo_rechazo: r.get(5)?,
                        creado_en: r.get(6)?,
                    })
                })
                .map_err(|e| e.to_string())?;

            let mut out = Vec::new();
            for f in filas {
                out.push(f.map_err(|e| e.to_string())?);
            }
            Ok(out)
        }

        pub fn marcar_gasto_cola_enviado(&self, idempotency_key: &str) -> Result<(), String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            conn.execute(
                "UPDATE cola_gastos_grupo
                 SET estado = 'enviado', motivo_rechazo = NULL
                 WHERE idempotency_key = ?1",
                params![idempotency_key],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }

        pub fn marcar_gasto_cola_rechazado(
            &self,
            idempotency_key: &str,
            motivo: &str,
        ) -> Result<(), String> {
            self.asegurar_tablas_entrega7()?;
            let conn = self.abrir()?;
            conn.execute(
                "UPDATE cola_gastos_grupo
                 SET estado = 'rechazado', motivo_rechazo = ?2
                 WHERE idempotency_key = ?1",
                params![idempotency_key, motivo],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }

        pub fn obtener_detalle_cuenta_entrega7(
            &self,
            cuenta_id: &str,
        ) -> Result<crate::domain::DetalleCuenta, String> {
            ejecutar_obtener_detalle_cuenta(self, cuenta_id).map_err(|e| e.mensaje)
        }
    }

    #[cfg(test)]
    mod tests_entrega7 {
        use super::*;
        use crate::domain::ejecutar_crear_cuenta;

        fn crear_repo_temporal() -> (RepositorioSqlite, PathBuf) {
            let ruta = std::env::temp_dir().join(format!("e7_prueba_{}.db", uuid::Uuid::new_v4()));
            let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
            (repo, ruta)
        }

        #[test]
        fn sincronizacion_idempotente_y_reinicio_cursor_no_duplica() {
            let (mut repo, ruta) = crear_repo_temporal();
            let cuenta =
                ejecutar_crear_cuenta(&mut repo, "Efectivo USD", "efectivo", "USD", "200.00", "t")
                    .unwrap();

            repo.asignar_cuenta_grupo("grp-1", cuenta.id(), "USD", "t")
                .unwrap();

            let lote = vec![ParteGastoGrupo {
                evento_servidor_id: "ev-1".to_string(),
                cursor: 1,
                grupo_id: "grp-1".to_string(),
                grupo_nombre: "Viaje a Mérida".to_string(),
                gasto_id: "gst-1".to_string(),
                concepto: "Hotel".to_string(),
                fecha: "2026-11-22".to_string(),
                moneda: "USD".to_string(),
                monto_parte: "33.33".to_string(),
                incluye_redondeo: true,
            }];

            let r1 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
            assert_eq!(r1.aplicados, 1);

            let r2 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
            assert_eq!(r2.aplicados, 0);
            assert_eq!(r2.omitidos_duplicados, 1);

            // Reiniciar cursor a 0 y aplicar de nuevo
            repo.establecer_cursor_grupo(0).unwrap();
            let r3 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
            assert_eq!(r3.aplicados, 0);
            assert_eq!(r3.omitidos_duplicados, 1);

            let detalle = repo.obtener_detalle_cuenta_entrega7(cuenta.id()).unwrap();
            assert_eq!(detalle.saldo_actual, "166.67");
            assert_eq!(detalle.movimientos.len(), 1);

            drop(repo);
            let _ = std::fs::remove_file(ruta);
        }

        #[test]
        fn partes_sin_cuenta_quedan_pendientes_y_se_aplican_al_elegir_cuenta() {
            let (mut repo, ruta) = crear_repo_temporal();
            let lote = vec![ParteGastoGrupo {
                evento_servidor_id: "ev-pend-1".to_string(),
                cursor: 5,
                grupo_id: "grp-2".to_string(),
                grupo_nombre: "Cena".to_string(),
                gasto_id: "gst-9".to_string(),
                concepto: "Pizza".to_string(),
                fecha: "2026-11-22".to_string(),
                moneda: "USD".to_string(),
                monto_parte: "15.00".to_string(),
                incluye_redondeo: false,
            }];

            let res = repo.aplicar_lote_eventos_grupo(&lote, 5, "t").unwrap();
            assert_eq!(res.pendientes_sin_cuenta, 1);
            assert_eq!(repo.listar_partes_pendientes().unwrap().len(), 1);

            let cuenta =
                ejecutar_crear_cuenta(&mut repo, "Banco USD", "banco", "USD", "100.00", "t")
                    .unwrap();
            let aplicados = repo
                .asignar_cuenta_grupo("grp-2", cuenta.id(), "USD", "t")
                .unwrap();
            assert_eq!(aplicados, 1);
            assert_eq!(repo.listar_partes_pendientes().unwrap().len(), 0);

            let detalle = repo.obtener_detalle_cuenta_entrega7(cuenta.id()).unwrap();
            assert_eq!(detalle.saldo_actual, "85.00");

            drop(repo);
            let _ = std::fs::remove_file(ruta);
        }

        #[test]
        fn cola_offline_mantiene_clave_idempotencia_y_no_bloquea_por_rechazo() {
            let (repo, ruta) = crear_repo_temporal();
            let item1 = repo
                .encolar_gasto_grupo_offline("idem-1", "grp-1", r#"{"monto":"60.00"}"#)
                .unwrap();
            let item1_dup = repo
                .encolar_gasto_grupo_offline("idem-1", "grp-1", r#"{"monto":"60.00"}"#)
                .unwrap();
            assert_eq!(item1.id, item1_dup.id);

            let _item2 = repo
                .encolar_gasto_grupo_offline("idem-2", "grp-1", r#"{"monto":"20.00"}"#)
                .unwrap();

            repo.marcar_gasto_cola_rechazado("idem-1", "Porcentajes no cuadran")
                .unwrap();
            let pendientes = repo.listar_gastos_pendientes_cola().unwrap();
            assert_eq!(pendientes.len(), 1);
            assert_eq!(pendientes[0].idempotency_key, "idem-2");

            repo.marcar_gasto_cola_enviado("idem-2").unwrap();
            assert!(repo.listar_gastos_pendientes_cola().unwrap().is_empty());

            drop(repo);
            let _ = std::fs::remove_file(ruta);
        }
    }
}

#[cfg(test)]
mod pruebas_categoria_grupo {
    use super::*;
    use crate::domain::ejecutar_crear_categoria;

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("cat_grupo_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    #[test]
    fn sin_seleccion_se_usa_otros_gastos() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        assert_eq!(repo.obtener_categoria_grupo("grupo").unwrap(), None);
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn elegir_guarda_el_nombre_oficial_y_cambiar_reemplaza() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        repo.elegir_categoria_grupo("grupo", "  transporte ")
            .unwrap();
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Transporte"
        );
        repo.elegir_categoria_grupo("grupo", "Salud").unwrap();
        assert_eq!(
            repo.obtener_categoria_grupo("grupo").unwrap().as_deref(),
            Some("Salud")
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn rechaza_categorias_inexistentes_de_ingreso_o_vacias() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        assert!(repo.elegir_categoria_grupo("grupo", "No existe").is_err());
        assert!(repo.elegir_categoria_grupo("grupo", "Salario").is_err()); // ingreso
        assert!(repo.elegir_categoria_grupo("grupo", "   ").is_err());
        assert!(repo.elegir_categoria_grupo("  ", "Salud").is_err());
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn acepta_categorias_personalizadas_de_gasto() {
        let (mut repo, ruta) = bd_temporal();
        ejecutar_crear_categoria(&mut repo, "Mascotas", "gasto", "test").unwrap();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        repo.elegir_categoria_grupo("grupo", "mascotas").unwrap();
        assert_eq!(repo.categoria_efectiva_grupo("grupo").unwrap(), "Mascotas");
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn usuarios_distintos_no_comparten_la_categoria_del_grupo() {
        let (repo, ruta) = bd_temporal();
        let ana = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        let beto = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        ana.elegir_categoria_grupo("grupo", "Transporte").unwrap();
        assert_eq!(ana.categoria_efectiva_grupo("grupo").unwrap(), "Transporte");
        assert_eq!(beto.obtener_categoria_grupo("grupo").unwrap(), None);
        assert_eq!(
            beto.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn la_eleccion_sin_usuario_se_conserva_y_se_vincula_sin_perderse() {
        let (repo, ruta) = bd_temporal();
        repo.elegir_categoria_grupo("grupo", "Salud").unwrap();
        let usuario = uuid::Uuid::new_v4().to_string();
        let err = repo.para_usuario(&usuario).err().unwrap();
        assert!(err.contains("sin usuario identificado"));
        repo.vincular_datos_anteriores(&usuario).unwrap();
        assert_eq!(repo.obtener_categoria_grupo("grupo").unwrap(), None);
        let propio = repo.para_usuario(&usuario).unwrap();
        assert_eq!(
            propio.obtener_categoria_grupo("grupo").unwrap().as_deref(),
            Some("Salud")
        );
        let _ = std::fs::remove_file(ruta);
    }
}

#[cfg(test)]
mod pruebas_categoria_partes {
    use super::*;
    use crate::domain::{
        DatosGastoDeGrupoAplicado, ejecutar_crear_cuenta, ejecutar_obtener_detalle_cuenta,
    };

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("cat_partes_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    fn usuario(repo: &RepositorioSqlite) -> RepositorioSqlite {
        repo.para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap()
    }

    fn parte(id: &str, grupo: &str, cursor: i64) -> EventoCambioRecibido {
        EventoCambioRecibido {
            id: id.into(),
            cursor,
            tipo: "gasto_grupo".into(),
            grupo_id: grupo.into(),
            grupo_nombre: "Viaje".into(),
            gasto_id: format!("gasto-{id}"),
            concepto: "Hotel".into(),
            fecha: "2026-11-20".into(),
            moneda: "USD".into(),
            monto_parte: "10.00".into(),
            incluye_centimos_redondeo: false,
        }
    }

    /// (id del gasto del servidor, categoría guardada) en el orden en que se aplicaron.
    fn categorias_aplicadas(repo: &RepositorioSqlite) -> Vec<(String, Option<String>)> {
        repo.obtener_eventos()
            .unwrap()
            .into_iter()
            .filter(|e| e.tipo == "GastoDeGrupoAplicado")
            .map(|e| {
                let d: DatosGastoDeGrupoAplicado = serde_json::from_str(&e.datos_json).unwrap();
                (d.evento_servidor_id, d.categoria)
            })
            .collect()
    }

    fn par(id: &str, categoria: &str) -> (String, Option<String>) {
        (id.to_string(), Some(categoria.to_string()))
    }

    #[test]
    fn sin_seleccion_la_parte_lleva_otros_gastos() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        assert_eq!(
            u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
                .unwrap(),
            1
        );
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Otros gastos")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cambiar_la_categoria_solo_afecta_a_las_partes_futuras() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();

        u.elegir_categoria_grupo("g", "Transporte").unwrap();
        u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
            .unwrap();

        u.elegir_categoria_grupo("g", "Salud").unwrap();
        u.aplicar_lote_cambios(2, vec![parte("p2", "g", 2)])
            .unwrap();

        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Salud")]
        );

        // Descargar de nuevo todo desde el cursor 0 no reclasifica ni duplica nada.
        let aplicados = u
            .aplicar_lote_cambios(2, vec![parte("p1", "g", 1), parte("p2", "g", 2)])
            .unwrap();
        assert_eq!(aplicados, 0);
        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Salud")]
        );
        let detalle = ejecutar_obtener_detalle_cuenta(&u, cuenta.id()).unwrap();
        assert_eq!(detalle.saldo_actual, "80.00");
        assert_eq!(detalle.movimientos.len(), 2);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn las_partes_pendientes_toman_la_categoria_vigente_al_elegir_cuenta() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        assert_eq!(
            u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
                .unwrap(),
            0
        );
        assert!(categorias_aplicadas(&u).is_empty());

        u.elegir_categoria_grupo("g", "Salud").unwrap();
        assert_eq!(u.elegir_cuenta_grupo("g", cuenta.id()).unwrap(), 1);
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Salud")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn una_categoria_que_ya_no_esta_disponible_cae_en_otros_gastos() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        // Simula una categoría elegida que ya no existe o está archivada.
        u.abrir()
            .unwrap()
            .execute(
                &u.sql(
                    "INSERT INTO categorias_grupos (grupo_id, categoria) VALUES ('g', 'Archivada')",
                ),
                [],
            )
            .unwrap();
        u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
            .unwrap();
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Otros gastos")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cada_grupo_del_lote_usa_su_propia_categoria() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g1", cuenta.id()).unwrap();
        u.elegir_cuenta_grupo("g2", cuenta.id()).unwrap();
        u.elegir_categoria_grupo("g1", "Transporte").unwrap();
        u.aplicar_lote_cambios(2, vec![parte("p1", "g1", 1), parte("p2", "g2", 2)])
            .unwrap();
        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Otros gastos")]
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn la_categoria_de_un_usuario_no_afecta_a_otro_en_el_mismo_dispositivo() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut ana = usuario(&repo);
        let mut beto = usuario(&repo);
        ana.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        beto.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        ana.elegir_categoria_grupo("g", "Transporte").unwrap();

        ana.aplicar_lote_cambios(1, vec![parte("pa", "g", 1)])
            .unwrap();
        beto.aplicar_lote_cambios(1, vec![parte("pb", "g", 1)])
            .unwrap();

        assert_eq!(
            categorias_aplicadas(&ana),
            vec![par("pa", "Transporte"), par("pb", "Otros gastos")]
        );
        let _ = std::fs::remove_file(ruta);
    }
}

#[cfg(test)]
mod pruebas_historial_sugerencias {
    use super::*;
    use crate::domain::{
        HistorialSugerencias, RegistrarMovimiento, ejecutar_crear_cuenta,
        ejecutar_registrar_movimiento, historial_desde_eventos,
    };

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("historial_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    fn registrar(
        repo: &mut RepositorioSqlite,
        cuenta: &str,
        tipo: &str,
        categoria: &str,
        nota: Option<&str>,
    ) {
        ejecutar_registrar_movimiento(
            repo,
            RegistrarMovimiento {
                cuenta_id: cuenta,
                tipo_str: tipo,
                monto_str: "1.00",
                fecha_str: "2025-06-01",
                categoria_str: categoria,
                nota_opt: nota.map(str::to_string),
                dispositivo_id: "pc",
            },
        )
        .unwrap();
    }

    #[test]
    fn historial_vacio_en_un_libro_nuevo() {
        let (repo, ruta) = bd_temporal();
        assert!(repo.historial_para_sugerencias().unwrap().is_empty());
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn devuelve_gastos_manuales_en_orden_y_coincide_con_el_dominio() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "1000.00", "pc")
                .unwrap();
        let id = cuenta.id().to_string();
        registrar(&mut repo, &id, "gasto", "Alimentación", Some("Mercado"));
        registrar(&mut repo, &id, "ingreso", "Salario", Some("Quincena"));
        registrar(&mut repo, &id, "gasto", "Transporte", None);
        registrar(&mut repo, &id, "gasto", "Transporte", Some("Taxi"));
        registrar(
            &mut repo,
            &id,
            "gasto",
            "Alimentación",
            Some("Mercado del sábado"),
        );

        // Parte de grupo: no entra al historial.
        repo.elegir_cuenta_grupo("g", &id).unwrap();
        repo.aplicar_lote_cambios(
            1,
            vec![EventoCambioRecibido {
                id: "p1".into(),
                cursor: 1,
                tipo: "gasto_grupo".into(),
                grupo_id: "g".into(),
                grupo_nombre: "Viaje".into(),
                gasto_id: "gasto-1".into(),
                concepto: "Hotel".into(),
                fecha: "2026-11-20".into(),
                moneda: "USD".into(),
                monto_parte: "10.00".into(),
                incluye_centimos_redondeo: false,
            }],
        )
        .unwrap();

        let h = repo.historial_para_sugerencias().unwrap();
        let textos: Vec<&str> = h.iter().map(|e| e.texto.as_str()).collect();
        assert_eq!(textos, ["Mercado", "Taxi", "Mercado del sábado"]);
        assert_eq!(h[1].categoria, "Transporte");
        assert_eq!(h, historial_desde_eventos(&repo.obtener_eventos().unwrap()));
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn conserva_entradas_de_categorias_que_ya_no_estan_en_el_catalogo() {
        // Simula una categoría archivada: el historial la devuelve y el motor la filtra.
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "1000.00", "pc")
                .unwrap();
        let datos = serde_json::json!({
            "movimiento_id": "m-vieja", "cuenta_id": cuenta.id(), "tipo": "gasto",
            "monto": {"cantidad": "1.00", "moneda": "USD"}, "fecha": "2025-06-01",
            "categoria": "Categoría vieja", "nota": "Gimnasio"
        });
        repo.guardar_evento(&EventoLibro {
            id: "ev-vieja".into(),
            tipo: "MovimientoRegistrado".into(),
            momento_registro: Utc::now(),
            dispositivo_origen: "pc".into(),
            datos_json: datos.to_string(),
        })
        .unwrap();
        let h = repo.historial_para_sugerencias().unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].categoria, "Categoría vieja");
        let _ = std::fs::remove_file(ruta);
    }

    /// Ejecutar con:
    /// cargo test --release --manifest-path app/src-tauri/Cargo.toml rendimiento_historial -- --ignored --nocapture
    #[test]
    #[ignore]
    fn rendimiento_historial_con_50000_movimientos() {
        const TEXTOS: [&str; 8] = [
            "Mercado del sábado",
            "Gasolina",
            "Pizza con amigos",
            "Delivery de sushi",
            "Taxi al aeropuerto",
            "Farmacia",
            "Suscripción de música",
            "Café con leche",
        ];
        const CATEGORIAS: [&str; 4] = ["Alimentación", "Transporte", "Salud", "Entretenimiento"];
        let (repo, ruta) = bd_temporal();
        let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut conn = Connection::open(&ruta).unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
                     VALUES (?1, 'MovimientoRegistrado', ?2, 'perf', ?3)",
                )
                .unwrap();
            for i in 0..50_000usize {
                let momento = (base + chrono::Duration::seconds(i as i64)).to_rfc3339();
                let datos = serde_json::json!({
                    "movimiento_id": format!("m{i}"), "cuenta_id": "c", "tipo": "gasto",
                    "fecha": "2026-01-01", "categoria": CATEGORIAS[i % 4],
                    "nota": format!("{} {}", TEXTOS[i % 8], i % 97)
                });
                stmt.execute(params![format!("ev{i:05}"), momento, datos.to_string()])
                    .unwrap();
            }
        }
        tx.commit().unwrap();

        let inicio = std::time::Instant::now();
        let h = repo.historial_para_sugerencias().unwrap();
        let duracion = inicio.elapsed();

        assert_eq!(h.len(), 50_000);
        println!("Consulta del historial con 50.000 movimientos: {duracion:?}");
        drop(conn);
        let _ = std::fs::remove_file(ruta);
    }
}
