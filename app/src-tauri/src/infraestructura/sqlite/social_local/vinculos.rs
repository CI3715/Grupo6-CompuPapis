//! Cuentas y categorías asociadas a grupos, y aplicación de partes pendientes.
use super::*;

impl RepositorioSqlite {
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
