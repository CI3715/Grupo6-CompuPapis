//! Puerto, casos de uso, validaciones de idempotencia y handler HTTP para gastos de grupo.
use crate::auth;
use crate::division::Regla;
use crate::gastos_db::{self, ErrorGasto, GastoNuevo, ParticipanteNuevo, ResultadoRegistroGasto};
use axum::{
    Json,
    extract::{Path, State as AxumState, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

// Nombre estándar del encabezado HTTP para claves de idempotencia
pub const ENCABEZADO_IDEMPOTENCY_KEY: &str = "idempotency-key";

// Límite máximo de bytes permitidos para una clave de idempotencia
pub const LONGITUD_MAXIMA_CLAVE_IDEMPOTENCIA: usize = 128;

// Mensaje uniforme para ocultar si un grupo existe o falta membresía
const MENSAJE_GRUPO_NO_ENCONTRADO: &str = "Grupo no encontrado.";

// Mensaje uniforme cuando se reutiliza una clave con datos distintos
pub const MENSAJE_CONFLICTO_IDEMPOTENCIA: &str =
    "Clave Idempotency-Key ya usada con datos distintos.";

#[allow(async_fn_in_trait)]
pub trait RepositorioGastos {
    async fn es_miembro_aceptado(&self, grupo_id: Uuid, usuario_id: Uuid) -> Result<bool, ()>;
    async fn registrar_con_idempotencia(
        &self,
        solicitante_id: Uuid,
        datos: GastoNuevo,
        clave_idempotencia: Option<&str>,
    ) -> Result<ResultadoRegistroGasto, ErrorGasto>;
}

impl RepositorioGastos for PgPool {
    async fn es_miembro_aceptado(&self, grupo_id: Uuid, usuario_id: Uuid) -> Result<bool, ()> {
        let es_miembro: Option<bool> = sqlx::query_scalar(
            "SELECT es_admin FROM grupo_miembros WHERE grupo_id = $1 AND usuario_id = $2 AND estado_invitacion = 'aceptada'",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .fetch_optional(self)
        .await
        .map_err(|_| ())?;
        Ok(es_miembro.is_some())
    }

    async fn registrar_con_idempotencia(
        &self,
        solicitante_id: Uuid,
        datos: GastoNuevo,
        clave_idempotencia: Option<&str>,
    ) -> Result<ResultadoRegistroGasto, ErrorGasto> {
        gastos_db::registrar_con_idempotencia(self, solicitante_id, datos, clave_idempotencia).await
    }
}

// Clave de idempotencia HTTP para evitar gastos duplicados
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaveIdempotencia(String);

#[allow(dead_code)]
impl ClaveIdempotencia {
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

        if !valor.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(ErrorPrecondicionGasto::ClaveInvalida(
                "Idempotency-Key contiene caracteres inválidos.",
            ));
        }

        Ok(Self(valor.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecondicionesGasto {
    pub usuario_id: Uuid,
    pub clave_idempotencia: Option<ClaveIdempotencia>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorPrecondicionGasto {
    NoAutorizado,
    GrupoNoAccesible,
    ClaveInvalida(&'static str),
    ErrorInterno,
}

impl ErrorPrecondicionGasto {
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

pub fn extraer_clave_idempotencia(
    headers: &HeaderMap,
) -> Result<Option<ClaveIdempotencia>, ErrorPrecondicionGasto> {
    let mut valores = headers.get_all(ENCABEZADO_IDEMPOTENCY_KEY).iter();
    let Some(primero) = valores.next() else {
        return Ok(None);
    };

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

pub fn validar_acceso_grupo(es_miembro_aceptado: bool) -> Result<(), ErrorPrecondicionGasto> {
    if es_miembro_aceptado {
        Ok(())
    } else {
        Err(ErrorPrecondicionGasto::GrupoNoAccesible)
    }
}

pub async fn validar_precondiciones_gasto(
    estado: &auth::State,
    headers: &HeaderMap,
    grupo_id: Uuid,
) -> Result<PrecondicionesGasto, ErrorPrecondicionGasto> {
    let usuario_id =
        auth::autenticar(headers, estado).map_err(|_| ErrorPrecondicionGasto::NoAutorizado)?;

    let es_miembro = estado
        .pool
        .es_miembro_aceptado(grupo_id, usuario_id)
        .await
        .map_err(|_| ErrorPrecondicionGasto::ErrorInterno)?;

    validar_acceso_grupo(es_miembro)?;

    let clave_idempotencia = extraer_clave_idempotencia(headers)?;
    Ok(PrecondicionesGasto {
        usuario_id,
        clave_idempotencia,
    })
}

pub async fn registrar_gasto_con_puerto<R: RepositorioGastos>(
    repo: &R,
    precondiciones: &PrecondicionesGasto,
    datos: GastoNuevo,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let es_miembro = repo
        .es_miembro_aceptado(datos.grupo_id, precondiciones.usuario_id)
        .await
        .map_err(|_| ErrorGasto::SinAcceso)?;
    if !es_miembro {
        return Err(ErrorGasto::SinAcceso);
    }
    let clave = precondiciones
        .clave_idempotencia
        .as_ref()
        .map(ClaveIdempotencia::as_str);
    repo.registrar_con_idempotencia(precondiciones.usuario_id, datos, clave)
        .await
}

pub async fn registrar_gasto_idempotente(
    pool: &PgPool,
    precondiciones: &PrecondicionesGasto,
    datos: GastoNuevo,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let clave = precondiciones
        .clave_idempotencia
        .as_ref()
        .map(ClaveIdempotencia::as_str);
    pool.registrar_con_idempotencia(precondiciones.usuario_id, datos, clave)
        .await
}

#[derive(Deserialize)]
pub struct SolicitudParticipanteGasto {
    pub usuario_id: Uuid,
    pub valor: Option<String>,
}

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

pub async fn registrar_gasto_http(
    AxumState(estado): AxumState<auth::State>,
    headers: HeaderMap,
    Path(grupo_id): Path<Uuid>,
    cuerpo: Result<Json<SolicitudRegistrarGasto>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gastos_db::GastoGuardado;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct EstadoFake {
        miembros: Vec<(Uuid, Uuid)>,
        claves: HashMap<String, (String, GastoGuardado)>,
    }

    #[derive(Default)]
    struct FakeGastos(Mutex<EstadoFake>);

    impl RepositorioGastos for FakeGastos {
        async fn es_miembro_aceptado(&self, grupo_id: Uuid, usuario_id: Uuid) -> Result<bool, ()> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .miembros
                .contains(&(grupo_id, usuario_id)))
        }

        async fn registrar_con_idempotencia(
            &self,
            _solicitante_id: Uuid,
            datos: GastoNuevo,
            clave_idempotencia: Option<&str>,
        ) -> Result<ResultadoRegistroGasto, ErrorGasto> {
            let mut st = self.0.lock().unwrap();
            let huella = format!("{}|{}", datos.concepto, datos.monto);
            if let Some(clave) = clave_idempotencia
                && let Some((anterior, guardado)) = st.claves.get(clave)
            {
                if anterior == &huella {
                    return Ok(ResultadoRegistroGasto::Existente(GastoGuardado {
                        id: guardado.id,
                        pagado_por: guardado.pagado_por,
                        concepto: guardado.concepto.clone(),
                        monto: guardado.monto.clone(),
                        fecha: guardado.fecha.clone(),
                        regla: guardado.regla.clone(),
                        partes: Vec::new(),
                    }));
                }
                return Ok(ResultadoRegistroGasto::ConflictoIdempotencia);
            }
            let creado = GastoGuardado {
                id: Uuid::new_v4(),
                pagado_por: datos.pagado_por,
                concepto: datos.concepto,
                monto: datos.monto,
                fecha: datos.fecha.to_string(),
                regla: Some("iguales".into()),
                partes: Vec::new(),
            };
            if let Some(clave) = clave_idempotencia {
                st.claves.insert(
                    clave.into(),
                    (
                        huella,
                        GastoGuardado {
                            id: creado.id,
                            pagado_por: creado.pagado_por,
                            concepto: creado.concepto.clone(),
                            monto: creado.monto.clone(),
                            fecha: creado.fecha.clone(),
                            regla: creado.regla.clone(),
                            partes: Vec::new(),
                        },
                    ),
                );
            }
            Ok(ResultadoRegistroGasto::Creado(creado))
        }
    }

    #[tokio::test]
    async fn gastos_idempotencia_y_acceso_con_repositorio_falso() {
        let repo = FakeGastos::default();
        let grupo = Uuid::new_v4();
        let ana = Uuid::new_v4();
        let ajeno = Uuid::new_v4();
        repo.0.lock().unwrap().miembros.push((grupo, ana));

        let nuevo = |concepto: &str| GastoNuevo {
            grupo_id: grupo,
            pagado_por: ana,
            concepto: concepto.into(),
            monto: "50.00".into(),
            fecha: NaiveDate::from_ymd_opt(2026, 10, 20).unwrap(),
            regla: Regla::Iguales,
            participantes: vec![ParticipanteNuevo {
                usuario_id: ana,
                valor: None,
            }],
        };

        let pre_ajeno = PrecondicionesGasto {
            usuario_id: ajeno,
            clave_idempotencia: None,
        };
        assert!(matches!(
            registrar_gasto_con_puerto(&repo, &pre_ajeno, nuevo("Cena")).await,
            Err(ErrorGasto::SinAcceso)
        ));

        let pre = PrecondicionesGasto {
            usuario_id: ana,
            clave_idempotencia: Some(ClaveIdempotencia::nueva("clave-1").unwrap()),
        };
        assert!(matches!(
            registrar_gasto_con_puerto(&repo, &pre, nuevo("Cena")).await,
            Ok(ResultadoRegistroGasto::Creado(_))
        ));
        assert!(matches!(
            registrar_gasto_con_puerto(&repo, &pre, nuevo("Cena")).await,
            Ok(ResultadoRegistroGasto::Existente(_))
        ));
        assert!(matches!(
            registrar_gasto_con_puerto(&repo, &pre, nuevo("Almuerzo")).await,
            Ok(ResultadoRegistroGasto::ConflictoIdempotencia)
        ));
    }
}
