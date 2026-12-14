//! Cursor y fecha de la última sincronización de cada sesión.
use super::super::error_sqlite;
use super::{Connection, RepositorioSqlite, Utc, fecha_sync_utc, params};

impl RepositorioSqlite {
    pub fn obtener_cursor_sincronizacion(&self) -> Result<i64, String> {
        let conn = self.abrir()?;
        self.cursor_en(&conn)
    }

    pub(super) fn cursor_en(&self, conn: &Connection) -> Result<i64, String> {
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

    pub(super) fn guardar_cursor_y_fecha(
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
}
