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

async fn sincronizar_con_cliente_con_sesion<C: ClienteSocial>(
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

#[cfg(test)]
mod pruebas_motor {
    use super::*;
    use crate::social::RespuestaSocial;
    use serde_json::json;
    use std::collections::VecDeque;
    use uuid::Uuid;

    #[test]
    fn comandos_tauri_respetan_la_sesion_y_el_estado_local() {
        use crate::autenticacion::SesionLocal;
        use tauri::Manager;
        let ruta = std::env::temp_dir().join(format!("comandos-sync-{}.sqlite", Uuid::new_v4()));
        let mut repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
        let cuenta = crate::domain::ejecutar_crear_cuenta(
            &mut repo, "Efectivo", "efectivo", "USD", "100.00", "test",
        )
        .unwrap();
        let usuario = Uuid::new_v4().to_string();
        let mut propio = repo.para_usuario(&usuario).unwrap();
        propio.guardar_moneda_grupo("grupo", "USD").unwrap();
        propio
            .encolar_gasto("clave", "grupo", "Cena", "10.00", "{}")
            .unwrap();
        propio.marcar_gasto_rechazado("clave", "rechazo").unwrap();
        propio.registrar_sincronizacion_exitosa().unwrap();
        let evento: EventoCambioRecibido = serde_json::from_value(json!({"id":"evento", "cursor":1, "tipo":"gasto_grupo", "grupo_id":"grupo", "grupo_nombre":"Viaje", "gasto_id":"hotel", "concepto":"Hotel", "fecha":"2026-11-20", "moneda":"USD", "monto_parte":"10.00", "incluye_centimos_redondeo":false})).unwrap();
        propio.aplicar_lote_cambios(1, vec![evento]).unwrap();
        let dispositivo_id = repo.dispositivo_id().unwrap();
        let app = tauri::test::mock_app();
        app.manage(AppState {
            repo: Mutex::new(repo),
            server_url: String::new(),
            ruta_token_fallback: ruta.clone(),
            app_dir: std::env::temp_dir(),
            dispositivo_id,
            cambio_libro: Default::default(),
        });
        app.manage(AuthState {
            sesion: Mutex::new(Some(SesionLocal {
                token: "token".into(),
                usuario_id: usuario,
                id_sesion: "sesion-prueba".into(),
            })),
        });
        let state = app.state::<AppState>();
        let auth = app.state::<AuthState>();
        assert!(
            obtener_ultima_sincronizacion(state.clone(), auth.clone())
                .unwrap()
                .is_some()
        );
        assert!(
            obtener_cuenta_grupo(state.clone(), auth.clone(), "grupo".into())
                .unwrap()
                .is_none()
        );
        assert_eq!(
            listar_pendientes_aplicar(state.clone(), auth.clone()).unwrap()[0].concepto,
            "Hotel"
        );
        elegir_cuenta_grupo(
            state.clone(),
            auth.clone(),
            "grupo".into(),
            cuenta.id().into(),
        )
        .unwrap();
        assert_eq!(
            obtener_cuenta_grupo(state.clone(), auth.clone(), "grupo".into())
                .unwrap()
                .as_deref(),
            Some(cuenta.id())
        );
        assert!(
            listar_pendientes_aplicar(state.clone(), auth.clone())
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            listar_cola_gastos(state.clone(), auth.clone()).unwrap()[0]
                .motivo
                .as_deref(),
            Some("rechazo")
        );
        descartar_rechazo(state.clone(), auth.clone(), "clave".into()).unwrap();
        assert!(
            listar_cola_gastos(state.clone(), auth.clone())
                .unwrap()
                .is_empty()
        );
        reiniciar_cursor(state.clone(), auth.clone()).unwrap();
        *auth.sesion.lock().unwrap() = None;
        assert_eq!(
            listar_cola_gastos(state, auth).err().unwrap().campo,
            "sesion"
        );
        drop(app);
        let _ = std::fs::remove_file(ruta);
    }

    struct Fake {
        envios: Mutex<Vec<(String, String, Value)>>,
        resultados: Mutex<VecDeque<Result<StatusCode, ()>>>,
        cambios: Mutex<VecDeque<(StatusCode, Value)>>,
        cursores: Mutex<Vec<i64>>,
    }
    impl ClienteSocial for Fake {
        async fn enviar_gasto(
            &self,
            grupo: &str,
            clave: &str,
            datos: &Value,
        ) -> Result<RespuestaSocial, ()> {
            self.envios
                .lock()
                .unwrap()
                .push((grupo.into(), clave.into(), datos.clone()));
            self.resultados
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(StatusCode::CREATED))
                .map(|estado| RespuestaSocial {
                    estado,
                    cuerpo: json!({"mensaje":"rechazado"}),
                })
        }
        async fn obtener_cambios(&self, cursor: i64) -> Result<RespuestaSocial, ()> {
            self.cursores.lock().unwrap().push(cursor);
            let (estado, cuerpo) = self.cambios.lock().unwrap().pop_front().unwrap_or((
                StatusCode::OK,
                json!({"eventos":[],"nuevo_cursor":cursor,"hay_mas":false}),
            ));
            Ok(RespuestaSocial { estado, cuerpo })
        }
    }
    fn fake() -> Fake {
        Fake {
            envios: Mutex::new(vec![]),
            resultados: Mutex::new(VecDeque::new()),
            cambios: Mutex::new(VecDeque::new()),
            cursores: Mutex::new(vec![]),
        }
    }
    fn repo() -> (Mutex<RepositorioSqlite>, std::path::PathBuf) {
        let ruta = std::env::temp_dir().join(format!("motor-sync-{}.sqlite", Uuid::new_v4()));
        (
            Mutex::new(RepositorioSqlite::inicializar(ruta.clone()).unwrap()),
            ruta,
        )
    }

    #[tokio::test]
    async fn cambio_de_usuario_durante_la_descarga_no_aplica_el_lote() {
        struct ClienteConCambio<'a>(&'a AuthState);
        impl ClienteSocial for ClienteConCambio<'_> {
            async fn enviar_gasto(
                &self,
                _: &str,
                _: &str,
                _: &Value,
            ) -> Result<RespuestaSocial, ()> {
                unreachable!()
            }
            async fn obtener_cambios(&self, _: i64) -> Result<RespuestaSocial, ()> {
                let usuario_original = self
                    .0
                    .sesion
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .usuario_id
                    .clone();
                *self.0.sesion.lock().unwrap() = Some(SesionLocal {
                    usuario_id: Uuid::new_v4().to_string(),
                    token: "token-nuevo".into(),
                    id_sesion: "sesion-nueva".into(),
                });
                Ok(RespuestaSocial {
                    estado: StatusCode::OK,
                    cuerpo: json!({"usuario_id": usuario_original, "eventos": [], "nuevo_cursor": 1, "hay_mas": false}),
                })
            }
        }
        let (repo, ruta) = repo();
        let sesion = SesionLocal {
            usuario_id: Uuid::new_v4().to_string(),
            token: "token-original".into(),
            id_sesion: "sesion-original".into(),
        };
        let auth = AuthState {
            sesion: Mutex::new(Some(sesion.clone())),
        };
        let error = sincronizar_con_cliente_con_sesion(
            &repo,
            &ClienteConCambio(&auth),
            Some((&auth, &sesion)),
        )
        .await
        .unwrap_err();
        assert_eq!(error.campo, "sesion_cambiada");
        assert_eq!(
            repo.lock()
                .unwrap()
                .obtener_cursor_sincronizacion()
                .unwrap(),
            0
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn lote_de_otro_usuario_o_sin_identidad_no_modifica_el_libro() {
        for usuario_respuesta in [Some(Uuid::new_v4().to_string()), None] {
            let (base, ruta) = repo();
            let original = SesionLocal {
                usuario_id: Uuid::new_v4().to_string(),
                token: "token".into(),
                id_sesion: "sesion-prueba".into(),
            };
            let cuenta = crate::domain::ejecutar_crear_cuenta(
                &mut *base.lock().unwrap(),
                "Cuenta",
                "efectivo",
                "USD",
                "100.00",
                "test",
            )
            .unwrap();
            let mut usuario = base
                .lock()
                .unwrap()
                .para_usuario(&original.usuario_id)
                .unwrap();
            usuario.guardar_moneda_grupo("grupo", "USD").unwrap();
            usuario
                .elegir_cuenta_grupo_verificada("grupo", cuenta.id())
                .unwrap();
            let repo = Mutex::new(usuario);
            let auth = AuthState {
                sesion: Mutex::new(Some(original.clone())),
            };
            let cliente = fake();
            cliente.cambios.lock().unwrap().push_back((
                StatusCode::OK,
                json!({
                    "usuario_id": usuario_respuesta,
                    "eventos": [{"id":"evento-ajeno", "cursor":5, "tipo":"gasto_grupo", "grupo_id":"grupo", "grupo_nombre":"Viaje", "gasto_id":"hotel", "concepto":"Cena", "fecha":"2026-11-20", "moneda":"USD", "monto_parte":"10.00", "incluye_centimos_redondeo":false}], "nuevo_cursor": 5, "hay_mas": false
                }),
            ));
            let error =
                sincronizar_con_cliente_con_sesion(&repo, &cliente, Some((&auth, &original)))
                    .await
                    .unwrap_err();
            assert_eq!(error.campo, "servidor");
            assert_eq!(
                repo.lock()
                    .unwrap()
                    .obtener_cursor_sincronizacion()
                    .unwrap(),
                0
            );
            assert!(
                repo.lock()
                    .unwrap()
                    .listar_pendientes_aplicar()
                    .unwrap()
                    .is_empty()
            );
            let detalle =
                crate::domain::ejecutar_obtener_detalle_cuenta(&*base.lock().unwrap(), cuenta.id())
                    .unwrap();
            assert_eq!(detalle.saldo_actual, "100.00");
            assert!(detalle.movimientos.is_empty());
            let _ = std::fs::remove_file(ruta);
        }
    }

    #[tokio::test]
    async fn cola_reintenta_misma_clave_en_orden_y_continua_tras_rechazo() {
        let (repo, ruta) = repo();
        {
            let mut db = repo.lock().unwrap();
            db.encolar_gasto(
                "clave-1",
                "grupo",
                "Cena",
                "10",
                r#"{"concepto":"Cena","monto":"10"}"#,
            )
            .unwrap();
            db.encolar_gasto(
                "clave-2",
                "grupo",
                "Taxi",
                "5",
                r#"{"concepto":"Taxi","monto":"5"}"#,
            )
            .unwrap();
        }
        let fake = fake();
        fake.resultados.lock().unwrap().extend([
            Err(()),
            Ok(StatusCode::BAD_REQUEST),
            Ok(StatusCode::CREATED),
        ]);
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap_err()
                .campo,
            "red"
        );
        assert_eq!(repo.lock().unwrap().listar_cola_gastos().unwrap().len(), 2);
        sincronizar_con_cliente(&repo, &fake).await.unwrap();
        let envios = fake.envios.lock().unwrap();
        assert_eq!(
            envios.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(),
            vec!["clave-1", "clave-1", "clave-2"]
        );
        assert!(
            envios
                .iter()
                .all(|e| e.2.get("cuenta").is_none() && e.2.get("saldo").is_none())
        );
        let cola = repo.lock().unwrap().listar_cola_gastos().unwrap();
        assert_eq!(cola.len(), 1);
        assert_eq!(cola[0].estado, "rechazado");
        assert_eq!(cola[0].motivo.as_deref(), Some("rechazado"));
        drop(envios);
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn cursor_pagina_ignora_eventos_desconocidos_y_401_detiene() {
        let (repo, ruta) = repo();
        let fake = fake();
        fake.cambios.lock().unwrap().extend([
            (
                StatusCode::OK,
                json!({"eventos":[{"tipo":"futuro","id":"x"}],"nuevo_cursor":1,"hay_mas":true}),
            ),
            (
                StatusCode::OK,
                json!({"eventos":[],"nuevo_cursor":1,"hay_mas":false}),
            ),
            (StatusCode::UNAUTHORIZED, json!({})),
        ]);
        sincronizar_con_cliente(&repo, &fake).await.unwrap();
        assert_eq!(*fake.cursores.lock().unwrap(), vec![0, 1]);
        assert_eq!(
            repo.lock()
                .unwrap()
                .obtener_cursor_sincronizacion()
                .unwrap(),
            1
        );
        let err = sincronizar_con_cliente(&repo, &fake).await.unwrap_err();
        assert_eq!(err.campo, "sesion");
        assert_eq!(err.mensaje, "Tu sesión venció, inicia sesión de nuevo.");
        assert_eq!(
            repo.lock()
                .unwrap()
                .obtener_cursor_sincronizacion()
                .unwrap(),
            1
        );
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn cola_con_401_o_error_temporal_conserva_la_operacion() {
        let (repo, ruta) = repo();
        repo.lock()
            .unwrap()
            .encolar_gasto(
                "misma-clave",
                "grupo",
                "Cena",
                "10",
                r#"{"concepto":"Cena"}"#,
            )
            .unwrap();
        let fake = fake();
        fake.resultados.lock().unwrap().extend([
            Ok(StatusCode::UNAUTHORIZED),
            Ok(StatusCode::INTERNAL_SERVER_ERROR),
            Ok(StatusCode::OK),
        ]);
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap_err()
                .campo,
            "sesion"
        );
        assert!(fake.cursores.lock().unwrap().is_empty());
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap_err()
                .campo,
            "servidor"
        );
        assert_eq!(
            repo.lock().unwrap().listar_cola_gastos().unwrap()[0].estado,
            "pendiente"
        );
        sincronizar_con_cliente(&repo, &fake).await.unwrap();
        assert!(
            repo.lock()
                .unwrap()
                .listar_cola_gastos()
                .unwrap()
                .is_empty()
        );
        assert!(
            fake.envios
                .lock()
                .unwrap()
                .iter()
                .all(|e| e.1 == "misma-clave")
        );
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn fallo_en_segunda_pagina_conserva_cursor_sin_marcar_exito() {
        let (repo, ruta) = repo();
        let fake = fake();
        fake.cambios.lock().unwrap().extend([
            (
                StatusCode::OK,
                json!({"eventos":[], "nuevo_cursor":1, "hay_mas":true}),
            ),
            (StatusCode::UNAUTHORIZED, json!({})),
        ]);
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap_err()
                .campo,
            "sesion"
        );
        let db = repo.lock().unwrap();
        assert_eq!(db.obtener_cursor_sincronizacion().unwrap(), 1);
        assert_eq!(db.obtener_ultima_sincronizacion().unwrap(), None);
        drop(db);
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn descarga_real_del_motor_aplica_pendientes_y_no_duplica_al_reiniciar() {
        let (repo, ruta) = repo();
        let cuenta = crate::domain::ejecutar_crear_cuenta(
            &mut *repo.lock().unwrap(),
            "Efectivo",
            "efectivo",
            "USD",
            "100.00",
            "test",
        )
        .unwrap();
        let fake = fake();
        let evento = json!({"id":"evento-1", "cursor":1, "tipo":"gasto_grupo", "grupo_id":"grupo-1", "grupo_nombre":"Viaje", "gasto_id":"hotel", "concepto":"Hotel", "fecha":"2026-11-20", "moneda":"USD", "monto_parte":"10.00", "incluye_centimos_redondeo":false});
        let pagina = json!({"eventos":[evento], "nuevo_cursor":1, "hay_mas":false});
        fake.cambios
            .lock()
            .unwrap()
            .extend([(StatusCode::OK, pagina.clone()), (StatusCode::OK, pagina)]);
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap()
                .aplicados,
            0
        );
        {
            let mut db = repo.lock().unwrap();
            assert_eq!(db.listar_pendientes_aplicar().unwrap().len(), 1);
            db.elegir_cuenta_grupo_verificada("grupo-1", cuenta.id())
                .unwrap();
            db.reiniciar_cursor_sincronizacion().unwrap();
        }
        assert_eq!(
            sincronizar_con_cliente(&repo, &fake)
                .await
                .unwrap()
                .aplicados,
            0
        );
        let db = repo.lock().unwrap();
        let detalle = crate::domain::ejecutar_obtener_detalle_cuenta(&*db, cuenta.id()).unwrap();
        assert_eq!(detalle.saldo_actual, "90.00");
        assert_eq!(detalle.movimientos.len(), 1);
        assert!(db.listar_pendientes_aplicar().unwrap().is_empty());
        drop(db);
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[tokio::test]
    async fn rechaza_respuestas_invalidas_sin_avanzar_cursor() {
        let (repo, ruta) = repo();
        let fake = fake();
        fake.cambios.lock().unwrap().extend([
            (
                StatusCode::OK,
                json!({"eventos":[{"id":"sin-tipo"}],"nuevo_cursor":1,"hay_mas":false}),
            ),
            (
                StatusCode::OK,
                json!({"eventos":[],"nuevo_cursor":0,"hay_mas":true}),
            ),
            (
                StatusCode::OK,
                json!({"eventos":[{"tipo":"gasto_grupo"}],"nuevo_cursor":1,"hay_mas":false}),
            ),
            (
                StatusCode::BAD_REQUEST,
                json!({"mensaje":"cursor incorrecto"}),
            ),
        ]);
        for _ in 0..4 {
            assert_eq!(
                sincronizar_con_cliente(&repo, &fake)
                    .await
                    .unwrap_err()
                    .campo,
                "servidor"
            );
            assert_eq!(
                repo.lock()
                    .unwrap()
                    .obtener_cursor_sincronizacion()
                    .unwrap(),
                0
            );
        }
        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cierre_anterior_no_cambia_el_libro() {
        use crate::domain::RepositorioEventos;
        use tauri::Manager;

        let dir = std::env::temp_dir().join(format!("prueba-sesion-{}", Uuid::new_v4()));

        let usuario = Uuid::new_v4().to_string();

        let mut repo = RepositorioSqlite::abrir_libro_usuario(&dir, &usuario, false).unwrap();

        // Creamos una cuenta para ver si se conserva al cambiar de sesion
        crate::domain::ejecutar_crear_cuenta(
            &mut repo, "Banco", "banco", "USD", "100.00", "prueba",
        )
        .unwrap();

        let antes = repo.obtener_eventos().unwrap();
        let dispositivo_id = repo.dispositivo_id().unwrap();

        let app = tauri::test::mock_app();

        app.manage(AppState {
            repo: Mutex::new(repo),
            server_url: String::new(),
            ruta_token_fallback: dir.join("token"),
            app_dir: dir.clone(),
            dispositivo_id,
            cambio_libro: Default::default(),
        });

        app.manage(AuthState {
            sesion: Mutex::new(Some(SesionLocal {
                token: "token-prueba".into(),
                usuario_id: usuario.clone(),
                id_sesion: "nueva".into(),
            })),
        });

        let state = app.state::<AppState>();
        let auth = app.state::<AuthState>();

        // Tratamos de cerrar la sesion con el id que teniamos de antes
        for mantener in [true, false] {
            let resp = crate::autenticacion::cerrar_sesion(
                auth.clone(),
                state.clone(),
                Some(mantener),
                Some("anterior".into()),
            );

            let error = resp.unwrap_err();

            assert_eq!(error.campo, "sesion_cambiada");
            assert_eq!(auth.sesion_actual().unwrap().id_sesion, "nueva");

            assert_eq!(state.repo.lock().unwrap().obtener_eventos().unwrap(), antes);
        }

        // Cerramos la sesion que estamos usando
        crate::autenticacion::cerrar_sesion(
            auth.clone(),
            state.clone(),
            Some(false),
            Some("nueva".into()),
        )
        .unwrap();

        assert!(auth.sesion_actual().is_err());
        assert_eq!(state.repo.lock().unwrap().obtener_eventos().unwrap(), antes);
        // Tras reiniciar sin red se recupera el mismo libro personal.
        let reabierto = RepositorioSqlite::abrir_libro_activo(&dir).unwrap();
        assert_eq!(reabierto.obtener_eventos().unwrap(), antes);
        drop(reabierto);

        // El libro del usuario debe seguir guardado
        let repo = RepositorioSqlite::abrir_libro_usuario(&dir, &usuario, false).unwrap();

        assert_eq!(repo.obtener_eventos().unwrap(), antes);

        drop(repo);
        drop(app);

        let _ = std::fs::remove_dir_all(dir);
    }
}
