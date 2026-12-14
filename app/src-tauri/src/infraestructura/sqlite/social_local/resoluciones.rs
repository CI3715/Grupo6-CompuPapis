//! Reasignación transaccional de gastos grupales ya aplicados.
use super::{EventoLibro, RepositorioSqlite, leer_eventos, params};

impl RepositorioSqlite {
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
}
