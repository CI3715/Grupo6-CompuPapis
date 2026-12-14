//! Puerto de persistencia para búsqueda de usuarios y amistades
use crate::{
    amistades_db::{Amigo, SolicitudPendiente},
    usuarios_db::UsuarioBuscado,
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

pub struct EstadoSolicitud {
    pub destinatario_id: Uuid,
    pub estado: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorRepositorio {
    Almacenamiento,
}

#[allow(async_fn_in_trait)]
pub trait RepositorioSocial {
    async fn buscar_usuario_por_nombre(
        &self,
        nombre: &str,
    ) -> Result<Option<UsuarioBuscado>, ErrorRepositorio>;

    async fn guardar_solicitud(
        &self,
        id: Uuid,
        emisor: Uuid,
        destinatario: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio>;

    async fn obtener_solicitud(
        &self,
        id: Uuid,
    ) -> Result<Option<EstadoSolicitud>, ErrorRepositorio>;

    async fn aceptar_solicitud(
        &self,
        solicitud_id: Uuid,
        destinatario: Uuid,
        amistad_id: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio>;

    async fn rechazar_solicitud(
        &self,
        solicitud_id: Uuid,
        destinatario: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio>;

    async fn listar_amigos(&self, usuario_id: Uuid) -> Result<Vec<Amigo>, ErrorRepositorio>;

    async fn solicitudes_enviadas(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio>;

    async fn solicitudes_recibidas(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio>;

    async fn eliminar_amistad(
        &self,
        amistad_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<bool, ErrorRepositorio>;
}
