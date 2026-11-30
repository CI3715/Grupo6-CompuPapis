//! Puerto de persistencia de identidad y adaptador PostgreSQL.
use super::Usuario;
use uuid::Uuid;

pub struct UsuarioConClave {
    pub usuario: Usuario,
    pub hash: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorRepositorio {
    CorreoDuplicado,
    NombreDuplicado,
    Almacenamiento,
}

#[allow(async_fn_in_trait)]
pub trait RepositorioIdentidad {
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
