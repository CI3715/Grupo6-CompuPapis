//! Puerto de persistencia para grupos y membresías.
use crate::gastos_db::{Balance, GastoGuardado};
use uuid::Uuid;

pub struct GrupoResumen {
    pub id: Uuid,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub actividad: Option<String>,
    pub estado_invitacion: String,
    pub es_admin: bool,
}

pub struct GrupoInfo {
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub actividad: Option<String>,
}

pub struct MiembroGrupo {
    pub id: Uuid,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub es_admin: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorRepositorio {
    SinAcceso,
    Almacenamiento,
}

#[allow(async_fn_in_trait)]
pub trait RepositorioGrupos {
    async fn es_miembro_admin(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<Option<bool>, ErrorRepositorio>;

    async fn crear_grupo(
        &self,
        id: Uuid,
        creador_id: Uuid,
        nombre: &str,
        descripcion: Option<&str>,
        moneda: &str,
        actividad: Option<&str>,
    ) -> Result<(), ErrorRepositorio>;

    async fn listar_por_usuario(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<GrupoResumen>, ErrorRepositorio>;

    async fn son_amigos(&self, u1: Uuid, u2: Uuid) -> Result<bool, ErrorRepositorio>;

    async fn invitar_miembro(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<bool, ErrorRepositorio>;

    async fn responder_invitacion(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
        estado: &str,
    ) -> Result<bool, ErrorRepositorio>;

    async fn obtener_info(&self, grupo_id: Uuid) -> Result<Option<GrupoInfo>, ErrorRepositorio>;

    async fn listar_miembros_aceptados(
        &self,
        grupo_id: Uuid,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorio>;

    async fn consultar_gastos_y_balances(
        &self,
        solicitante: Uuid,
        grupo_id: Uuid,
    ) -> Result<(Vec<GastoGuardado>, Vec<Balance>), ErrorRepositorio>;
}
