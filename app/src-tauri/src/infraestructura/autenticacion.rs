use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

#[derive(Default)]
pub struct AuthState {
    pub(crate) sesion: Mutex<Option<SesionLocal>>,
}

#[derive(Clone)]
pub(crate) struct SesionLocal {
    pub token: String,
    pub usuario_id: String,
    pub id_sesion: String,
}

impl AuthState {
    pub(crate) fn sesion_actual(&self) -> Result<SesionLocal, ErrorAuth> {
        self.sesion
            .lock()
            .map_err(|_| ErrorAuth::general("No se pudo consultar la sesión."))?
            .clone()
            .ok_or_else(|| ErrorAuth {
                campo: "sesion".into(),
                mensaje: "Inicia sesión para continuar.".into(),
            })
    }
    pub(crate) fn proteger_sesion(
        &self,
        anterior: &SesionLocal,
    ) -> Result<std::sync::MutexGuard<'_, Option<SesionLocal>>, ErrorAuth> {
        let guardia = match self.sesion.lock() {
            Ok(g) => g,
            Err(_) => return Err(ErrorAuth::general("No se pudo consultar la sesión.")),
        };

        if let Some(actual) = guardia.as_ref() {
            // Vemos si seguimos con el mismo usuario
            if actual.usuario_id == anterior.usuario_id {
                // Vemos tambien el token por si volvio a iniciar sesion
                if actual.token == anterior.token && actual.id_sesion == anterior.id_sesion {
                    return Ok(guardia);
                }
            }
        }

        Err(ErrorAuth {
            campo: "sesion_cambiada".into(),
            mensaje: "La sesión cambió. Vuelve a realizar la operación.".into(),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct UsuarioAuth {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorAuth {
    pub campo: String,
    pub mensaje: String,
}

impl ErrorAuth {
    pub(crate) fn general(mensaje: &str) -> Self {
        Self {
            campo: "general".into(),
            mensaje: mensaje.into(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct RegistroAuth {
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct CredencialesAuth {
    pub correo: String,
    pub password: String,
}

#[derive(Deserialize)]
struct SesionServidor {
    token: String,
    vencimiento: String,
    usuario: UsuarioAuth,
}

#[derive(Serialize)]
pub struct SesionAuth {
    usuario: UsuarioAuth,
    vencimiento: String,
    id_sesion: String,
}

// Traduce errores de red o espera en autenticación a mensajes claros en español
fn error_conexion_auth(err: &reqwest::Error) -> ErrorAuth {
    if err.is_timeout() {
        ErrorAuth::general(
            "El servidor tardó demasiado en responder; puede estar iniciándose. Tus cuentas locales siguen disponibles sin conexión.",
        )
    } else {
        ErrorAuth::general(
            "No se pudo conectar con el servidor; puede estar iniciándose o no disponible. Tus cuentas locales siguen disponibles sin conexión.",
        )
    }
}

async fn respuesta<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
    sesion_protegida: bool,
) -> Result<T, ErrorAuth> {
    let response = request
        .timeout(crate::infraestructura::config_servidor::TIMEOUT_PETICION_HTTP)
        .send()
        .await
        .map_err(|err| error_conexion_auth(&err))?;
    if !response.status().is_success() {
        if sesion_protegida && response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(ErrorAuth {
                campo: "sesion".into(),
                mensaje: "Tu sesión venció, inicia sesión de nuevo.".into(),
            });
        }
        return Err(response
            .json::<ErrorAuth>()
            .await
            .unwrap_or_else(|_| ErrorAuth::general("El servidor respondió con un error.")));
    }
    response
        .json()
        .await
        .map_err(|_| ErrorAuth::general("No se pudo leer la respuesta del servidor."))
}

#[tauri::command]
pub async fn registrar_usuario(
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    password: String,
    state: State<'_, super::PingState>,
    app: State<'_, super::AppState>,
) -> Result<UsuarioAuth, ErrorAuth> {
    let datos = RegistroAuth {
        nombre_usuario,
        nombre_visible,
        correo,
        password,
    };
    respuesta(
        state
            .http_client
            .post(format!("{}/usuarios", app.server_url))
            .json(&datos),
        false,
    )
    .await
}

#[tauri::command]
pub async fn iniciar_sesion(
    correo: String,
    password: String,
    usar_libro_anterior: Option<bool>,
    state: State<'_, super::PingState>,
    auth: State<'_, AuthState>,
    app: State<'_, super::AppState>,
) -> Result<SesionAuth, ErrorAuth> {
    let datos = CredencialesAuth { correo, password };
    let sesion: SesionServidor = respuesta(
        state
            .http_client
            .post(format!("{}/sesiones", app.server_url))
            .json(&datos),
        false,
    )
    .await?;
    let _cambio = app
        .cambio_libro
        .try_lock()
        .map_err(|_| ErrorAuth::general("Espera a que termine la operacion del libro."))?;

    let mut guardia = auth
        .sesion
        .lock()
        .map_err(|_| ErrorAuth::general("No se pudo guardar la sesión."))?;

    let mut repo = app
        .repo
        .lock()
        .map_err(|_| ErrorAuth::general("No se pudo abrir el libro."))?;

    // Abrimos el archivo que le corresponde al usuario que acaba de entrar
    let nuevo = crate::sqlite_repo::RepositorioSqlite::abrir_libro_usuario(
        &app.app_dir,
        &sesion.usuario.id,
        usar_libro_anterior.unwrap_or(false),
    )
    .map_err(|e| ErrorAuth::general(&e))?;

    *repo = nuevo;

    // Guardamos la sesion cuando ya tenemos su libro abierto
    let id_sesion = uuid::Uuid::new_v4().to_string();
    *guardia = Some(SesionLocal {
        token: sesion.token,
        usuario_id: sesion.usuario.id.clone(),
        id_sesion: id_sesion.clone(),
    });
    Ok(SesionAuth {
        usuario: sesion.usuario,
        vencimiento: sesion.vencimiento,
        id_sesion,
    })
}

#[tauri::command]
pub async fn obtener_perfil(
    state: State<'_, super::PingState>,
    auth: State<'_, AuthState>,
    app: State<'_, super::AppState>,
) -> Result<UsuarioAuth, ErrorAuth> {
    let sesion = auth.sesion_actual()?;
    let resp = respuesta(
        state
            .http_client
            .get(format!("{}/usuarios/yo", app.server_url))
            .bearer_auth(&sesion.token),
        true,
    )
    .await;

    drop(auth.proteger_sesion(&sesion)?);
    resp
}

#[tauri::command]
pub fn cerrar_sesion(
    auth: State<'_, AuthState>,
    app: State<'_, super::AppState>,
    mantener_libro: Option<bool>,
    id_sesion: Option<String>,
) -> Result<(), ErrorAuth> {
    let _bloqueo = if mantener_libro == Some(true) {
        None
    } else {
        Some(
            app.cambio_libro
                .try_lock()
                .map_err(|_| ErrorAuth::general("Espera a que termine la operacion del libro."))?,
        )
    };

    let mut sesion = auth
        .sesion
        .lock()
        .map_err(|_| ErrorAuth::general("No se pudo cerrar la sesión."))?;

    // Vemos si seguimos en la sesion que queremos cerrar
    let actual = sesion.as_ref().map(|s| s.id_sesion.as_str());

    if actual != id_sesion.as_deref() {
        return Err(ErrorAuth {
            campo: "sesion_cambiada".into(),
            mensaje: "La sesión cambió.".into(),
        });
    }

    // Si solo vencio la sesion seguimos usando el libro
    if mantener_libro == Some(true) {
        *sesion = None;
        return Ok(());
    }

    let mut repo = app
        .repo
        .lock()
        .map_err(|_| ErrorAuth::general("No se pudo abrir el libro."))?;

    // Volvemos al libro que usamos sin iniciar sesion
    let libro = crate::sqlite_repo::RepositorioSqlite::abrir_libro_sin_sesion(&app.app_dir)
        .map_err(|e| ErrorAuth::general(&e))?;

    *repo = libro;

    // Cerramos la sesion despues de cambiar el libro
    *sesion = None;

    Ok(())
}
