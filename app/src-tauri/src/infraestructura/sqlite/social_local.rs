//! Estado local de grupos, partes pendientes, cola offline y cursores de sincronización grupal.

use super::eventos::{completar_valoraciones, leer_eventos};
use super::{
    CATEGORIA_GRUPO_POR_DEFECTO, EventoCambioRecibido, GastoEnColaDb, PendienteAplicarDb,
    RepositorioSqlite, error_sqlite, fecha_sync_utc, iniciar_escritura,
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

