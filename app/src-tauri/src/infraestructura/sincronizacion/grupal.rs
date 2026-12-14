use crate::{
    AppState, PingState,
    autenticacion::{AuthState, SesionLocal},
    domain::ErrorDominio,
    social::{ClienteSocial, ClienteSocialHttp},
    sqlite_repo::{EventoCambioRecibido, GastoEnColaDb, PendienteAplicarDb, RepositorioSqlite},
};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoSync {
    pub ultima_sincronizacion: Option<String>,
    pub aplicados: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendienteAplicar {
    pub id: String,
    pub gasto_id: String,
    pub grupo_id: String,
    pub concepto: String,
    pub fecha: String,
    pub moneda: String,
    pub monto_parte: String,
    pub recibio_residuo: bool,
}

impl From<PendienteAplicarDb> for PendienteAplicar {
    fn from(p: PendienteAplicarDb) -> Self {
        Self {
            id: p.id,
            gasto_id: p.gasto_id,
            grupo_id: p.grupo_id,
            concepto: p.concepto,
            fecha: p.fecha,
            moneda: p.moneda,
            monto_parte: p.monto_parte,
            recibio_residuo: p.recibio_residuo,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GastoEnCola {
    pub clave: String,
    pub grupo_id: String,
    pub concepto: String,
    pub monto: String,
    pub estado: String,
    pub motivo: Option<String>,
}

impl From<GastoEnColaDb> for GastoEnCola {
    fn from(g: GastoEnColaDb) -> Self {
        Self {
            clave: g.clave,
            grupo_id: g.grupo_id,
            concepto: g.concepto,
            monto: g.monto,
            estado: g.estado,
            motivo: g.motivo,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RespuestaCambiosServidor {
    #[serde(default)]
    pub usuario_id: Option<uuid::Uuid>,
    pub eventos: Vec<Value>,
    pub nuevo_cursor: i64,
    pub hay_mas: bool,
}

fn repo_usuario<'a>(
    state: &AppState,
    auth: &'a AuthState,
) -> Result<
    (
        std::sync::MutexGuard<'a, Option<SesionLocal>>,
        RepositorioSqlite,
    ),
    ErrorDominio,
> {
    let sesion = auth
        .sesion_actual()
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;

    // No cambiamos de usuario mientras se trabaja con su repositorio
    let guardia = auth
        .proteger_sesion(&sesion)
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;

    let repo = state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
        .para_usuario(&sesion.usuario_id)
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;

    Ok((guardia, repo))
}

#[tauri::command]
pub fn vincular_datos_anteriores(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
) -> Result<(), ErrorDominio> {
    let sesion = auth
        .sesion_actual()
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;
    let _sesion = auth
        .proteger_sesion(&sesion)
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;
    state
        .repo
        .lock()
        .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
        .vincular_datos_anteriores(&sesion.usuario_id)
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub fn obtener_ultima_sincronizacion(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
) -> Result<Option<String>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    repo.obtener_ultima_sincronizacion()
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub fn obtener_cuenta_grupo(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
    grupo_id: String,
) -> Result<Option<String>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    repo.obtener_cuenta_grupo(&grupo_id)
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub fn elegir_cuenta_grupo(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
    grupo_id: String,
    cuenta_id: String,
) -> Result<(), ErrorDominio> {
    let (_sesion, mut repo) = repo_usuario(&state, &auth)?;
    repo.elegir_cuenta_grupo_verificada(&grupo_id, &cuenta_id)
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;
    Ok(())
}

#[tauri::command]
pub fn obtener_categoria_grupo(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
    grupo_id: String,
) -> Result<Option<String>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    cuentas_claras_aplicacion::sugerencias::obtener_categoria_grupo(&repo, &grupo_id)
}

#[tauri::command]
pub fn elegir_categoria_grupo(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
    grupo_id: String,
    categoria: Option<String>,
) -> Result<Option<String>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    cuentas_claras_aplicacion::sugerencias::elegir_categoria_grupo(
        &repo,
        &grupo_id,
        categoria.as_deref(),
    )
}

#[tauri::command]
pub fn listar_pendientes_aplicar(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
) -> Result<Vec<PendienteAplicar>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    let pendientes = repo
        .listar_pendientes_aplicar()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;
    Ok(pendientes.into_iter().map(PendienteAplicar::from).collect())
}

#[tauri::command]
pub fn listar_cola_gastos(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
) -> Result<Vec<GastoEnCola>, ErrorDominio> {
    let (_sesion, repo) = repo_usuario(&state, &auth)?;
    let cola = repo
        .listar_cola_gastos()
        .map_err(|e| ErrorDominio::nuevo("general", &e))?;
    Ok(cola.into_iter().map(GastoEnCola::from).collect())
}

#[tauri::command]
pub fn descartar_rechazo(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
    clave: String,
) -> Result<(), ErrorDominio> {
    let (_sesion, mut repo) = repo_usuario(&state, &auth)?;
    repo.eliminar_de_cola(&clave)
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub fn reiniciar_cursor(
    state: State<'_, AppState>,
    auth: State<'_, AuthState>,
) -> Result<(), ErrorDominio> {
    let (_sesion, mut repo) = repo_usuario(&state, &auth)?;
    repo.reiniciar_cursor_sincronizacion()
        .map_err(|e| ErrorDominio::nuevo("general", &e))
}

#[tauri::command]
pub async fn sincronizar(
    state: State<'_, AppState>,
    ping: State<'_, PingState>,
    auth: State<'_, AuthState>,
) -> Result<ResultadoSync, ErrorDominio> {
    let sesion = auth
        .sesion_actual()
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;
    let repo = {
        let _sesion = auth
            .proteger_sesion(&sesion)
            .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))?;
        state
            .repo
            .lock()
            .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?
            .para_usuario(&sesion.usuario_id)
            .map_err(|e| ErrorDominio::nuevo("general", &e))?
    };

    let cliente = ClienteSocialHttp {
        cliente: &ping.http_client,
        base: &state.server_url,
        token: &sesion.token,
    };
    sincronizar_con_cliente_con_sesion(&Mutex::new(repo), &cliente, Some((&auth, &sesion))).await
}

#[cfg(test)]
pub(crate) async fn sincronizar_con_cliente<C: ClienteSocial>(
    repo: &Mutex<RepositorioSqlite>,
    cliente: &C,
) -> Result<ResultadoSync, ErrorDominio> {
    sincronizar_con_cliente_con_sesion(repo, cliente, None).await
}

fn proteger_sesion<'a>(
    sesion: Option<(&'a AuthState, &SesionLocal)>,
) -> Result<Option<std::sync::MutexGuard<'a, Option<SesionLocal>>>, ErrorDominio> {
    let Some((auth, original)) = sesion else {
        return Ok(None);
    };
    auth.proteger_sesion(original)
        .map(Some)
        .map_err(|e| ErrorDominio::nuevo(&e.campo, &e.mensaje))
}

pub(crate) async fn sincronizar_con_cliente_con_sesion<C: ClienteSocial>(
    repo: &Mutex<RepositorioSqlite>,
    cliente: &C,
    sesion: Option<(&AuthState, &SesionLocal)>,
) -> Result<ResultadoSync, ErrorDominio> {
    // Paso 1: Enviar gastos en cola pendientes de envío (RNF-17, ESC-09)
    let pendientes_cola = {
        let repo = repo
            .lock()
            .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
        repo.listar_cola_gastos()
            .map_err(|e| ErrorDominio::nuevo("general", &e))?
    };

    for item in pendientes_cola {
        if item.estado != "pendiente" {
            continue;
        }

        drop(proteger_sesion(sesion)?);

        let payload: Value = match serde_json::from_str(&item.datos_json) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let resp = cliente
            .enviar_gasto(&item.grupo_id, &item.clave, &payload)
            .await;

        drop(proteger_sesion(sesion)?);
        match resp {
            Ok(response) => {
                if response.estado == StatusCode::UNAUTHORIZED {
                    return Err(ErrorDominio::nuevo(
                        "sesion",
                        "Tu sesión venció, inicia sesión de nuevo.",
                    ));
                }

                if response.estado.is_success() {
                    // 201 Created o 200 OK (ya procesado)
                    let _sesion = proteger_sesion(sesion)?;
                    let mut repo = repo.lock().map_err(|_| {
                        ErrorDominio::nuevo("general", "Error de acceso al almacenamiento.")
                    })?;
                    repo.eliminar_de_cola(&item.clave)
                        .map_err(|e| ErrorDominio::nuevo("general", &e))?;
                } else if response.estado.is_server_error()
                    || response.estado == StatusCode::TOO_MANY_REQUESTS
                {
                    return Err(ErrorDominio::nuevo(
                        "servidor",
                        "No se pudo enviar la cola; se reintentará más tarde.",
                    ));
                } else {
                    // Error de validación o conflicto del servidor
                    let error_body = response.cuerpo;
                    let motivo = error_body
                        .get("mensaje")
                        .and_then(Value::as_str)
                        .unwrap_or("El servidor rechazó la operación.")
                        .to_string();

                    let _sesion = proteger_sesion(sesion)?;
                    let mut repo = repo.lock().map_err(|_| {
                        ErrorDominio::nuevo("general", "Error de acceso al almacenamiento.")
                    })?;
                    repo.marcar_gasto_rechazado(&item.clave, &motivo)
                        .map_err(|e| ErrorDominio::nuevo("general", &e))?;
                }
            }
            Err(_) => {
                return Err(ErrorDominio::nuevo(
                    "red",
                    "No se pudo enviar la cola; se reintentará más tarde.",
                ));
            }
        }
    }

    // Paso 2: Descargar cambios incrementales desde el cursor guardado (GET /cambios)
    let mut total_aplicados = 0;
    loop {
        drop(proteger_sesion(sesion)?);
        let cursor_actual = {
            let repo = repo.lock().map_err(|_| {
                ErrorDominio::nuevo("general", "Error de acceso al almacenamiento.")
            })?;
            repo.obtener_cursor_sincronizacion()
                .map_err(|e| ErrorDominio::nuevo("general", &e))?
        };

        let response = match cliente.obtener_cambios(cursor_actual).await {
            Ok(r) => r,
            Err(_) => {
                return Err(ErrorDominio::nuevo(
                    "red",
                    "No se pudo conectar con el servidor. Las cuentas siguen disponibles sin conexión.",
                ));
            }
        };

        drop(proteger_sesion(sesion)?);
        if response.estado == StatusCode::UNAUTHORIZED {
            return Err(ErrorDominio::nuevo(
                "sesion",
                "Tu sesión venció, inicia sesión de nuevo.",
            ));
        }

        if !response.estado.is_success() {
            let body = response.cuerpo;
            let msg = body
                .get("mensaje")
                .and_then(Value::as_str)
                .unwrap_or("No se pudieron consultar los cambios.");
            return Err(ErrorDominio::nuevo("servidor", msg));
        }

        let lote =
            serde_json::from_value::<RespuestaCambiosServidor>(response.cuerpo).map_err(|_| {
                ErrorDominio::nuevo(
                    "servidor",
                    "No se pudo interpretar la respuesta del servidor.",
                )
            })?;

        if let Some((_, original)) = sesion {
            let usuario = uuid::Uuid::parse_str(&original.usuario_id).map_err(|_| {
                ErrorDominio::nuevo("sesion", "No se pudo verificar el usuario de la sesión.")
            })?;
            if lote.usuario_id != Some(usuario) {
                return Err(ErrorDominio::nuevo(
                    "servidor",
                    "No se puede verificar que los gastos pertenezcan al usuario actual. Actualiza el servidor y vuelve a sincronizar.",
                ));
            }
        }

        if lote
            .eventos
            .iter()
            .any(|ev| ev.get("tipo").and_then(Value::as_str).is_none())
        {
            return Err(ErrorDominio::nuevo(
                "servidor",
                "Un evento recibido no indica su tipo.",
            ));
        }
        let eventos = lote
            .eventos
            .into_iter()
            .filter(|ev| ev.get("tipo").and_then(Value::as_str) == Some("gasto_grupo"))
            .map(serde_json::from_value::<EventoCambioRecibido>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
                ErrorDominio::nuevo("servidor", "No se pudo interpretar un gasto de grupo.")
            })?;
        if lote.nuevo_cursor < cursor_actual || (lote.hay_mas && lote.nuevo_cursor <= cursor_actual)
        {
            return Err(ErrorDominio::nuevo(
                "servidor",
                "El cursor recibido no es válido.",
            ));
        }
        let aplicados_lote = {
            let _sesion = proteger_sesion(sesion)?;
            let mut repo = repo.lock().map_err(|_| {
                ErrorDominio::nuevo("general", "Error de acceso al almacenamiento.")
            })?;
            let mut fecha = None;

            // Solo guardamos la fecha cuando recibimos el ultimo lote
            if !lote.hay_mas {
                fecha = Some(chrono::Utc::now().to_rfc3339());
            }

            repo.aplicar_lote_cambios_con_fecha(lote.nuevo_cursor, eventos, fecha.as_deref())
                .map_err(|e| ErrorDominio::nuevo("general", &e))?
        };

        total_aplicados += aplicados_lote;

        if !lote.hay_mas {
            break;
        }
    }

    let _sesion = proteger_sesion(sesion)?;
    let ultima_sync = {
        let repo = repo
            .lock()
            .map_err(|_| ErrorDominio::nuevo("general", "Error de acceso al almacenamiento."))?;
        repo.obtener_ultima_sincronizacion()
            .map_err(|e| ErrorDominio::nuevo("general", &e))?
    };

    Ok(ResultadoSync {
        ultima_sincronizacion: ultima_sync,
        aplicados: total_aplicados,
    })
}
