//! Operaciones de la cola de gastos pendientes de envío.
use super::super::GastoEnColaDb;
use super::{RepositorioSqlite, Utc, params};

impl RepositorioSqlite {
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
}
