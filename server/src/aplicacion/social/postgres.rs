//! Adaptador PostgreSQL del puerto social (usuarios y amistades)
use super::repositorio::{ErrorRepositorio, EstadoSolicitud, RepositorioSocial};
use crate::{
    amistades_db::{self, Amigo, SolicitudPendiente},
    usuarios_db::{self, UsuarioBuscado},
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

impl RepositorioSocial for PgPool {
    async fn buscar_usuario_por_nombre(
        &self,
        nombre: &str,
    ) -> Result<Option<UsuarioBuscado>, ErrorRepositorio> {
        usuarios_db::buscar_usuario_por_nombre(self, nombre)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn guardar_solicitud(
        &self,
        id: Uuid,
        emisor: Uuid,
        destinatario: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio> {
        amistades_db::guardar_solicitud(self, id, emisor, destinatario, ahora)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn obtener_solicitud(
        &self,
        id: Uuid,
    ) -> Result<Option<EstadoSolicitud>, ErrorRepositorio> {
        let row: Option<(Uuid, String)> =
            sqlx::query_as("SELECT destinatario_id,estado FROM solicitudes_amistad WHERE id=$1")
                .bind(id)
                .fetch_optional(self)
                .await
                .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(row.map(|(destinatario_id, estado)| EstadoSolicitud {
            destinatario_id,
            estado,
        }))
    }

    async fn aceptar_solicitud(
        &self,
        solicitud_id: Uuid,
        destinatario: Uuid,
        amistad_id: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio> {
        amistades_db::aceptar_solicitud(self, solicitud_id, destinatario, amistad_id, ahora)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn rechazar_solicitud(
        &self,
        solicitud_id: Uuid,
        destinatario: Uuid,
        ahora: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio> {
        amistades_db::rechazar_solicitud(self, solicitud_id, destinatario, ahora)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn listar_amigos(&self, usuario_id: Uuid) -> Result<Vec<Amigo>, ErrorRepositorio> {
        amistades_db::listar_amigos(self, usuario_id)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn solicitudes_enviadas(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio> {
        amistades_db::solicitudes_enviadas(self, usuario_id)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn solicitudes_recibidas(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio> {
        amistades_db::solicitudes_recibidas(self, usuario_id)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn eliminar_amistad(
        &self,
        amistad_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<bool, ErrorRepositorio> {
        amistades_db::eliminar_amistad(self, amistad_id, usuario_id)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }
}
