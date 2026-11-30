//! main.rs: Servidor HTTP de Cuentas Claras, rutas principales y modelos de eventos
//!
//! Dirigido al equipo backend para gestionar el arranque y contratos de sincronización

#[path = "infraestructura/amistades_db.rs"]
pub mod amistades_db;
mod auth;
#[path = "infraestructura/db.rs"]
mod db;
pub mod division;
#[path = "infraestructura/gastos_db.rs"]
pub mod gastos_db;
mod grupos;
#[path = "infraestructura/sincronizacion_db.rs"]
pub mod sincronizacion_db;
mod social;
#[path = "infraestructura/usuarios_db.rs"]
pub mod usuarios_db;

use axum::{
    Json, Router,
    extract::{
        Path, Query, State as AxumState,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    routing::get,
};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashSet;
use uuid::Uuid;

use crate::division::Regla;
use crate::gastos_db::{ErrorGasto, GastoNuevo, ParticipanteNuevo, ResultadoRegistroGasto};
use crate::sincronizacion_db::{EventoUsuario, PaginaCambiosDb};

#[derive(Serialize)]
struct PingResponse {
    estado: &'static str,
    mensaje: &'static str,
    version: &'static str,
    timestamp: String,
}

// Identificador textual fijo para eventos de gastos compartidos de grupo
#[allow(dead_code)]
pub const TIPO_EVENTO_GASTO_GRUPO: &str = "gasto_grupo";

// Carga útil inmutable con la parte de un gasto compartido por participante
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatosParteGasto {
    pub grupo_id: Uuid,
    pub gasto_id: Uuid,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub moneda: String,
    pub monto_parte: String,
    pub recibio_residuo: bool,
}

// Evento inmutable del registro de cambios por usuario, con id y cursor creciente
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoCambio {
    id: Uuid,
    /// Posición creciente por usuario usada como cursor de sincronización
    posicion: i64,
    /// Categoría textual del evento para soportar tipos futuros
    tipo: String,
    /// Carga útil con los datos del gasto compartido
    datos: DatosParteGasto,
}

#[allow(dead_code)]
impl EventoCambio {
    // Crea un evento inmutable de gasto grupal y falla si la posición no es positiva
    pub fn nuevo_gasto_grupo(
        id: Uuid,
        posicion: i64,
        datos: DatosParteGasto,
    ) -> Result<Self, &'static str> {
        // Replica la restricción CHECK (posicion > 0) de la tabla eventos_usuario.
        if posicion <= 0 {
            return Err("La posición del evento debe ser mayor que cero");
        }

        Ok(Self {
            id,
            posicion,
            tipo: String::from(TIPO_EVENTO_GASTO_GRUPO),
            datos,
        })
    }

    // Convierte un registro de base de datos en un evento inmutable validado
    pub fn desde_evento_db(evento: EventoUsuario) -> Result<Self, &'static str> {
        if evento.posicion <= 0 {
            return Err("La posición del evento debe ser mayor que cero");
        }

        // Agrupa los campos planos de SQLx en el payload del gasto
        let datos = DatosParteGasto {
            grupo_id: evento.grupo_id,
            gasto_id: evento.gasto_id,
            concepto: evento.concepto,
            fecha: evento.fecha,
            moneda: evento.moneda,
            monto_parte: evento.monto_parte,
            recibio_residuo: evento.recibio_residuo,
        };

        Ok(Self {
            id: evento.id,
            posicion: evento.posicion,
            tipo: evento.tipo,
            datos,
        })
    }

    // Devuelve el identificador del evento
    pub fn id(&self) -> Uuid {
        self.id
    }

    // Devuelve la posición usada como cursor
    pub fn posicion(&self) -> i64 {
        self.posicion
    }

    // Devuelve el tipo textual del evento
    pub fn tipo(&self) -> &str {
        &self.tipo
    }

    // Devuelve una referencia de solo lectura a los datos del gasto
    pub fn datos(&self) -> &DatosParteGasto {
        &self.datos
    }
}

// Errores de validación de membresía y destinatarios al emitir eventos de cambio
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorDestinatarios {
    // El grupo no existe o el solicitante no es miembro activo
    GrupoNoAccesible,
    // El gasto no contiene participantes para emitir eventos
    SinParticipantes,
    // Un participante aparece repetido en la división del gasto
    ParticipanteDuplicado(Uuid),
    // Un participante del gasto no pertenece activamente al grupo
    ParticipanteNoMiembro(Uuid),
}

#[allow(dead_code)]
impl ErrorDestinatarios {
    // Devuelve el código HTTP correspondiente, ocultando inexistencia o falta de membresía con 404
    #[allow(dead_code)]
    pub fn codigo_http(&self) -> StatusCode {
        match self {
            Self::GrupoNoAccesible => StatusCode::NOT_FOUND,
            Self::SinParticipantes
            | Self::ParticipanteDuplicado(_)
            | Self::ParticipanteNoMiembro(_) => StatusCode::BAD_REQUEST,
        }
    }

    // Convierte el error de validación al tipo compartido por la capa de gastos
    pub fn a_error_gasto(self) -> ErrorGasto {
        match self {
            Self::GrupoNoAccesible => ErrorGasto::SinAcceso,
            Self::SinParticipantes | Self::ParticipanteDuplicado(_) => {
                ErrorGasto::Invalido("Selecciona participantes únicos.".into())
            }
            Self::ParticipanteNoMiembro(_) => {
                ErrorGasto::Invalido("Cada participante debe ser miembro del grupo.".into())
            }
        }
    }
}

// Valida membresía del solicitante y devuelve solo los participantes activos para emitir eventos
pub fn filtrar_destinatarios_evento(
    solicitante_id: Uuid,
    miembros_activos: &HashSet<Uuid>,
    participantes_gasto: &[Uuid],
) -> Result<Vec<Uuid>, ErrorDestinatarios> {
    // Oculta si el grupo no existe o si el solicitante no pertenece
    if miembros_activos.is_empty() || !miembros_activos.contains(&solicitante_id) {
        return Err(ErrorDestinatarios::GrupoNoAccesible);
    }

    if participantes_gasto.is_empty() {
        return Err(ErrorDestinatarios::SinParticipantes);
    }

    // Evita emitir duplicados y rechaza usuarios ajenos al grupo
    let mut vistos = HashSet::with_capacity(participantes_gasto.len());
    let mut destinatarios = Vec::with_capacity(participantes_gasto.len());

    for &participante_id in participantes_gasto {
        if !miembros_activos.contains(&participante_id) {
            return Err(ErrorDestinatarios::ParticipanteNoMiembro(participante_id));
        }
        if !vistos.insert(participante_id) {
            return Err(ErrorDestinatarios::ParticipanteDuplicado(participante_id));
        }
        destinatarios.push(participante_id);
    }

    // Ordena los ids igual que sincronizacion_db para evitar bloqueos cruzados en PostgreSQL
    destinatarios.sort();
    Ok(destinatarios)
}

// Persiste eventos inmutables para participantes válidos en una transacción y devuelve sus destinatarios
pub async fn emitir_eventos_gasto(
    tx: &mut Transaction<'_, Postgres>,
    solicitante_id: Uuid,
    miembros_activos: &HashSet<Uuid>,
    participantes_gasto: &[Uuid],
    gasto_id: Uuid,
) -> Result<Vec<Uuid>, ErrorGasto> {
    // Verifica membresía y excluye no participantes antes de escribir en base de datos
    let destinatarios =
        filtrar_destinatarios_evento(solicitante_id, miembros_activos, participantes_gasto)
            .map_err(ErrorDestinatarios::a_error_gasto)?;
    // Delega el INSERT con UUID y cursor creciente, propagando errores SQLx
    sincronizacion_db::guardar_eventos_gasto(tx, gasto_id).await?;

    Ok(destinatarios)
}

async fn ping() -> Json<PingResponse> {
    Json(PingResponse {
        estado: "ok",
        mensaje: "Servidor Cuentas Claras activo",
        version: "0.1.0",
        timestamp: chrono::Utc::now().to_rfc3339(),
    })
}

// Nombre estándar del encabezado HTTP para claves de idempotencia
pub const ENCABEZADO_IDEMPOTENCY_KEY: &str = "idempotency-key";

// Límite máximo de bytes permitidos para una clave de idempotencia
pub const LONGITUD_MAXIMA_CLAVE_IDEMPOTENCIA: usize = 128;

// Mensaje uniforme para ocultar si un grupo existe o falta membresía
const MENSAJE_GRUPO_NO_ENCONTRADO: &str = "Grupo no encontrado.";

// Clave de idempotencia HTTP para evitar gastos duplicados
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaveIdempotencia(String);

#[allow(dead_code)]
impl ClaveIdempotencia {
    // Construye una clave válida y rechaza textos vacíos, extensos o inválidos
    pub fn nueva(valor: &str) -> Result<Self, ErrorPrecondicionGasto> {
        if valor.is_empty() {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key no puede estar vacío.",
            ));
        }

        if valor.len() > LONGITUD_MAXIMA_CLAVE_IDEMPOTENCIA {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key excede el límite permitido.",
            ));
        }

        // Rechaza espacios y caracteres de control para evitar claves ambiguas
        if !valor.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key contiene caracteres inválidos.",
            ));
        }

        Ok(Self(valor.to_owned()))
    }

    // Devuelve la clave validada como referencia de texto
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Resultado validado de sesion, acceso al grupo y clave opcional
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecondicionesGasto {
    pub usuario_id: Uuid,
    pub clave_idempotencia: Option<ClaveIdempotencia>,
}

// Errores de precondiciones HTTP al registrrar un gasto de grupo
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorPrecondicionGasto {
    // Sesión ausente, inválida o expirada
    NoAutorizado,
    // Grupo inexistente o usuario sin membresía aceptada
    GrupoNoAccesible,
    // Encabezado Idempotency-Key con formato o cantidad inválidos
    ClaveInvalida(&'static str),
    // Fallo inesperado al consultar la base de datos
    ErrorInterno,
}

impl ErrorPrecondicionGasto {
    // Traduce el error a código HTTP y se representa en JSON
    pub fn a_respuesta_http(&self) -> (StatusCode, Json<Value>) {
        match self {
            Self::NoAutorizado => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "mensaje": "Sesión inválida o vencida." })),
            ),
            Self::GrupoNoAccesible => (
                StatusCode::NOT_FOUND,
                Json(json!({ "mensaje": MENSAJE_GRUPO_NO_ENCONTRADO })),
            ),
            Self::ClaveInvalida(mensaje) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "mensaje": mensaje })))
            }
            Self::ErrorInterno => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "mensaje": "No se pudo completar la operación." })),
            ),
        }
    }
}

// Extrae y valida el encabezado Idempotency-Key opcional desde la petición
pub fn extraer_clave_idempotencia(
    headers: &HeaderMap,
) -> Result<Option<ClaveIdempotencia>, ErrorPrecondicionGasto> {
    let mut valores = headers.get_all(ENCABEZADO_IDEMPOTENCY_KEY).iter();
    let Some(primero) = valores.next() else {
        return Ok(None);
    };

    // Rechaza múltiples encabezados para evitar ambigüedad en la deduplicación
    if valores.next().is_some() {
        return Err(ErrorPrecondicionGasto::ClaveInvalida(
            "Envía un solo encabezado Idempotency-Key.",
        ));
    }

    let texto = primero.to_str().map_err(|_| {
        ErrorPrecondicionGasto::ClaveInvalida("Idempotency-Key debe contener texto ASCII válido.")
    })?;

    ClaveIdempotencia::nueva(texto).map(Some)
}

// Verifica membresía aceptada y devuelve 404 uniforme si no existe acceso
pub fn validar_acceso_grupo(es_miembro_aceptado: bool) -> Result<(), ErrorPrecondicionGasto> {
    if es_miembro_aceptado {
        Ok(())
    } else {
        Err(ErrorPrecondicionGasto::GrupoNoAccesible)
    }
}

// Comprueba sesión, membresía uniforme del grupo y encabezado de idempotencia
pub async fn validar_precondiciones_gasto(
    estado: &auth::State,
    headers: &HeaderMap,
    grupo_id: Uuid,
) -> Result<PrecondicionesGasto, ErrorPrecondicionGasto> {
    let usuario_id =
        auth::autenticar(headers, estado).map_err(|_| ErrorPrecondicionGasto::NoAutorizado)?;

    // Valida acceso al grupo antes del encabezado para no filtrar información.
    let es_miembro: Option<bool> = sqlx::query_scalar(
        "SELECT es_admin FROM grupo_miembros WHERE grupo_id = $1 AND usuario_id = $2 AND estado_invitacion = 'aceptada'",
    )
    .bind(grupo_id)
    .bind(usuario_id)
    .fetch_optional(&estado.pool)
    .await
    .map_err(|_| ErrorPrecondicionGasto::ErrorInterno)?;

    validar_acceso_grupo(es_miembro.is_some())?;

    let clave_idempotencia = extraer_clave_idempotencia(headers)?;
    Ok(PrecondicionesGasto {
        usuario_id,
        clave_idempotencia,
    })
}

// Ejecuta el registro atómico del gasto aplicando la clave validada
pub async fn registrar_gasto_idempotente(
    pool: &PgPool,
    precondiciones: &PrecondicionesGasto,
    datos: GastoNuevo,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let clave = precondiciones
        .clave_idempotencia
        .as_ref()
        .map(ClaveIdempotencia::as_str);

    // Delega la reserva de clave, inserción y eventos en una sola transacción
    gastos_db::registrar_con_idempotencia(pool, precondiciones.usuario_id, datos, clave).await
}

// Mensjae uniforme cuando se reutiliza una clave con datos distintos
const MENSAJE_CONFLICTO_IDEMPOTENCIA: &str = "Clave Idempotency-Key ya usada con datos distintos.";

// Participante recibido en el cuerpo JSON para registrar un gasto
#[derive(Deserialize)]
pub struct SolicitudParticipanteGasto {
    pub usuario_id: Uuid,
    pub valor: Option<String>,
}

// Solicitud HTTP para crear un gasto compartido en un grupo
#[derive(Deserialize)]
pub struct SolicitudRegistrarGasto {
    pub concepto: String,
    pub monto: String,
    pub fecha: NaiveDate,
    pub pagado_por: Uuid,
    pub regla: Regla,
    pub participantes: Vec<SolicitudParticipanteGasto>,
}

impl SolicitudRegistrarGasto {
    // Convierte la solicitud HTTP en un gasto listo para persistir
    fn a_gasto_nuevo(self, grupo_id: Uuid) -> GastoNuevo {
        GastoNuevo {
            grupo_id,
            pagado_por: self.pagado_por,
            concepto: self.concepto,
            monto: self.monto,
            fecha: self.fecha,
            regla: self.regla,
            participantes: self
                .participantes
                .into_iter()
                .map(|p| ParticipanteNuevo {
                    usuario_id: p.usuario_id,
                    valor: p.valor,
                })
                .collect(),
        }
    }
}

// Traduce el resultado de persistencia a 201, 200 o 409
pub fn mapear_resultado_gasto_http(resultado: ResultadoRegistroGasto) -> (StatusCode, Json<Value>) {
    match resultado {
        ResultadoRegistroGasto::Creado(gasto) => (StatusCode::CREATED, Json(json!(gasto))),
        ResultadoRegistroGasto::Existente(gasto) => (StatusCode::OK, Json(json!(gasto))),
        ResultadoRegistroGasto::ConflictoIdempotencia => (
            StatusCode::CONFLICT,
            Json(json!({ "mensaje": MENSAJE_CONFLICTO_IDEMPOTENCIA })),
        ),
    }
}

// Traduce errores de dominio o base de datos a respuestas HTTP
pub fn mapear_error_gasto_http(error: ErrorGasto) -> (StatusCode, Json<Value>) {
    match error {
        ErrorGasto::SinAcceso => (
            StatusCode::NOT_FOUND,
            Json(json!({ "mensaje": MENSAJE_GRUPO_NO_ENCONTRADO })),
        ),
        ErrorGasto::Invalido(mensaje) => {
            (StatusCode::BAD_REQUEST, Json(json!({ "mensaje": mensaje })))
        }
        ErrorGasto::Base(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "mensaje": "No se pudo completar la operación." })),
        ),
    }
}

// Procesa POST /grupos/{id}/gastos aplicando idempotencia y códigos HTTP requeridos
pub async fn registrar_gasto_http(
    AxumState(estado): AxumState<auth::State>,
    headers: HeaderMap,
    Path(grupo_id): Path<Uuid>,
    cuerpo: Result<Json<SolicitudRegistrarGasto>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    // Valida sesión (401), membresía uniforme (404) y formato de clave (400).
    let precondiciones = validar_precondiciones_gasto(&estado, &headers, grupo_id)
        .await
        .map_err(|error| error.a_respuesta_http())?;

    let Json(solicitud) = cuerpo.map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "mensaje": "Datos de gasto inválidos." })),
        )
    })?;

    let resultado = registrar_gasto_idempotente(
        &estado.pool,
        &precondiciones,
        solicitud.a_gasto_nuevo(grupo_id),
    )
    .await
    .map_err(mapear_error_gasto_http)?;

    Ok(mapear_resultado_gasto_http(resultado))
}

// Límite máximo de eventos devueltos en cada lote de GET /cambios
#[allow(dead_code)]
pub const LIMITE_EVENTOS_CAMBIOS: usize = 100;

// Parámetros de consulta HTTP recibidos en GET /cambios
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub struct ParametrosCambios {
    pub desde: Option<String>,
}

// Errores de validación al interpretar el cursor de consulta desde
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCursorCambios {
    // Cursor vacío, negativo, no numérico o fuera de rango
    CursorInvalido(&'static str),
}

#[allow(dead_code)]
impl ErrorCursorCambios {
    // Traduce el error del cursor a una respuesta HTTP 400 en JSON
    pub fn a_respuesta_http(&self) -> (StatusCode, Json<Value>) {
        match self {
            Self::CursorInvalido(mensaje) => (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "codigo": "cursor_invalido",
                    "mensaje": mensaje
                })),
            ),
        }
    }
}

// Valida el parámetro desde y devuelve un cursor no negativo o error
#[allow(dead_code)]
pub fn validar_cursor_desde(desde: Option<&str>) -> Result<i64, ErrorCursorCambios> {
    // Si se omite el parámetro, la sincronización inicia desde cero
    let Some(texto) = desde else {
        return Ok(0);
    };

    // Exige dígitos ASCII para rechazar negativos, signos, espacios o texto
    if texto.is_empty() || !texto.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ErrorCursorCambios::CursorInvalido(
            "El cursor desde debe ser un entero mayor o igual a cero.",
        ));
    }

    texto.parse::<i64>().map_err(|_| {
        ErrorCursorCambios::CursorInvalido("El cursor desde excede el rango permitido.")
    })
}

// Evento compartido en JSON con la parte del gasto sin datos personales
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoCambioRespuesta {
    pub id: Uuid,
    pub cursor: i64,
    pub tipo: String,
    pub grupo_id: Uuid,
    pub grupo_nombre: String,
    pub gasto_id: Uuid,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub moneda: String,
    pub monto_parte: String,
    pub incluye_centimos_redondeo: bool,
}

#[allow(dead_code)]
impl EventoCambioRespuesta {
    // Convierte una fila de base de datos en un evento HTTP validado
    pub fn desde_evento_db(
        evento: EventoUsuario,
        grupo_nombre: String,
    ) -> Result<Self, &'static str> {
        // Conserva la regla de posición positiva definida en eventos_usuario
        if evento.posicion <= 0 {
            return Err("El cursor del evento debe ser mayor que cero");
        }

        Ok(Self {
            id: evento.id,
            cursor: evento.posicion,
            tipo: evento.tipo,
            grupo_id: evento.grupo_id,
            grupo_nombre,
            gasto_id: evento.gasto_id,
            concepto: evento.concepto,
            fecha: evento.fecha,
            moneda: evento.moneda,
            monto_parte: evento.monto_parte,
            incluye_centimos_redondeo: evento.recibio_residuo,
        })
    }
}

// Respuesta JSON paginada de GET /cambios con eventos, nuevo cursor y continuidad
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RespuestaCambios {
    pub eventos: Vec<EventoCambioRespuesta>,
    pub nuevo_cursor: i64,
    pub hay_mas: bool,
}

#[allow(dead_code)]
impl RespuestaCambios {
    // Construye una respuesta paginada validando cursor no negativo y límite del lote
    pub fn nueva(
        eventos: Vec<EventoCambioRespuesta>,
        nuevo_cursor: i64,
        hay_mas: bool,
    ) -> Result<Self, &'static str> {
        if nuevo_cursor < 0 {
            return Err("El nuevo cursor no puede ser negativo");
        }
        if eventos.len() > LIMITE_EVENTOS_CAMBIOS {
            return Err("El lote supera el máximo de 100 eventos");
        }

        Ok(Self {
            eventos,
            nuevo_cursor,
            hay_mas,
        })
    }
}

// Convierte una página de base de datos en la respuesta HTTP validada
fn construir_respuesta_cambios(pagina: PaginaCambiosDb) -> Result<RespuestaCambios, &'static str> {
    let eventos = pagina
        .eventos
        .into_iter()
        .map(|item| EventoCambioRespuesta::desde_evento_db(item.evento, item.grupo_nombre))
        .collect::<Result<Vec<_>, _>>()?;

    RespuestaCambios::nueva(eventos, pagina.nuevo_cursor, pagina.hay_mas)
}

// Responde errores internos de sincronización con estado HTTP 500
fn error_interno_cambios() -> (StatusCode, Json<Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({
            "codigo": "error_interno",
            "mensaje": "No se pudo completar la operación."
        })),
    )
}

// Procesa GET /cambios validando sesión, cursor y devolviendo hasta cien eventos
pub async fn obtener_cambios_http(
    AxumState(estado): AxumState<auth::State>,
    headers: HeaderMap,
    parametros: Result<Query<ParametrosCambios>, QueryRejection>,
) -> Result<(StatusCode, Json<RespuestaCambios>), (StatusCode, Json<Value>)> {
    // Valida el token JWT antes del cursor para proteger el recurso
    let usuario_id = auth::autenticar(&headers, &estado).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "codigo": "no_autorizado",
                "mensaje": "Sesión inválida o vencida."
            })),
        )
    })?;

    let Query(consulta) = parametros.map_err(|_| {
        ErrorCursorCambios::CursorInvalido("El parámetro de consulta desde es inválido.")
            .a_respuesta_http()
    })?;

    let desde =
        validar_cursor_desde(consulta.desde.as_deref()).map_err(|e| e.a_respuesta_http())?;

    let pagina = sincronizacion_db::consultar_cambios_paginados(&estado.pool, usuario_id, desde)
        .await
        .map_err(|_| error_interno_cambios())?;

    let respuesta = construir_respuesta_cambios(pagina).map_err(|_| error_interno_cambios())?;
    Ok((StatusCode::OK, Json(respuesta)))
}

// Construye el enrutador HTTP principal con todas las rutas del servidor
pub fn construir_app(estado: auth::State) -> Router {
    Router::new()
        .route("/ping", get(ping))
        .route("/cambios", get(obtener_cambios_http))
        .with_state(estado.clone())
        .merge(grupos::routes(estado.clone()))
        .merge(social::routes(estado.clone()))
        .merge(auth::routes(estado))
}

// Carga variables desde .env (CWD o directorio de server/) sin sobrescribir las ya exportadas
fn cargar_entorno() {
    if dotenvy::dotenv().is_err() {
        let ruta_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
        let _ = dotenvy::from_path(ruta_manifest);
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    cargar_entorno();

    let database_url = std::env::var("DATABASE_URL").map_err(|_| "Falta DATABASE_URL")?;
    let secret = std::env::var("JWT_SECRET").map_err(|_| "Falta JWT_SECRET")?;
    if secret.len() < 32 {
        return Err("JWT_SECRET debe tener al menos 32 bytes".into());
    }

    let pool = db::conectar_y_migrar(&database_url).await?;

    let modo_demostracion = std::env::var("TOKEN_DEMO_1_MINUTO").as_deref() == Ok("1");
    let estado = auth::State::new(pool, secret).con_modo_demostracion(modo_demostracion);
    let app = construir_app(estado);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8000").await?;
    println!("Servidor activo en http://127.0.0.1:8000");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
#[path = "pruebas/servidor.rs"]
mod tests;
