//! Adaptador de salida SQLite para el libro de eventos local y estado de sincronización.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub mod entrega7_local;
mod eventos;
mod integridad;
mod libros;
mod migraciones;
mod social_local;
mod sugerencias;
mod sync_personal;

use eventos::{completar_valoraciones, leer_eventos, leer_eventos_categorias};
use social_local::validar_parte;

pub(super) const CATEGORIA_GRUPO_POR_DEFECTO: &str =
    cuentas_claras_aplicacion::sugerencias::CATEGORIA_GRUPO_POR_DEFECTO;

pub(super) const TABLAS_POR_USUARIO: [&str; 6] = [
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

#[derive(Clone)]
pub struct RepositorioSqlite {
    ruta_db: PathBuf,
    usuario: Option<String>,
    cache_sugerencias: Arc<Mutex<Option<sugerencias::CacheSugerencias>>>,
}

pub(super) fn error_sqlite(e: rusqlite::Error) -> String {
    // Vemos si el error fue porque la bd estaba ocupada
    if let rusqlite::Error::SqliteFailure(ref fallo, _) = e
        && (fallo.code == rusqlite::ErrorCode::DatabaseBusy
            || fallo.code == rusqlite::ErrorCode::DatabaseLocked)
    {
        return "La base de datos esta ocupada. Intenta de nuevo.".into();
    }

    e.to_string()
}

pub(super) fn fecha_sync_utc(texto: &str) -> Result<String, String> {
    let fecha = DateTime::parse_from_rfc3339(texto)
        .map_err(|_| "La fecha de sincronizacion no es valida.".to_string())?;

    // Si ya esta en UTC dejamos el mismo formato
    if fecha.offset().local_minus_utc() == 0 {
        return Ok(texto.to_string());
    }

    Ok(fecha.with_timezone(&Utc).to_rfc3339())
}

pub(super) fn abrir_conexion(ruta: &std::path::Path) -> Result<Connection, String> {
    let conn = Connection::open(ruta).map_err(error_sqlite)?;

    // Si alguien esta escribiendo esperamos hasta 5 segundos
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(error_sqlite)?;

    // No queremos perder los cambios que ya fueron confirmados
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(error_sqlite)?;

    Ok(conn)
}

pub(super) fn iniciar_escritura(
    conn: &mut Connection,
) -> Result<rusqlite::Transaction<'_>, String> {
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

    pub(crate) fn abrir(&self) -> Result<Connection, String> {
        abrir_conexion(&self.ruta_db)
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

    pub(crate) fn sql(&self, texto: &str) -> String {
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
}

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
