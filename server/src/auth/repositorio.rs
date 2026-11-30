//! Puerto de persistencia de identidad y adaptador PostgreSQL.
use super::Usuario;
use uuid::Uuid;

pub(super) struct UsuarioConClave {
    pub usuario: Usuario,
    pub hash: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ErrorRepositorio {
    CorreoDuplicado,
    NombreDuplicado,
    Almacenamiento,
}

pub(super) trait RepositorioIdentidad {
    async fn crear(
        &self,
        id: Uuid,
        nombre: &str,
        visible: &str,
        correo: &str,
        hash: &str,
    ) -> Result<Usuario, ErrorRepositorio>;
    async fn por_correo(&self, correo: &str) -> Result<Option<UsuarioConClave>, ErrorRepositorio>;
    async fn por_id(&self, id: Uuid) -> Result<Option<Usuario>, ErrorRepositorio>;
}
