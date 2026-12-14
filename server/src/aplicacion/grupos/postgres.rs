//! Adaptador PostgreSQL del puerto de grupos.
use super::repositorio::{
    ErrorRepositorio, GrupoInfo, GrupoResumen, MiembroGrupo, RepositorioGrupos,
};
use crate::{
    amistades_db,
    gastos_db::{self, Balance, ErrorGasto, GastoGuardado},
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

impl RepositorioGrupos for PgPool {
    async fn es_miembro_admin(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<Option<bool>, ErrorRepositorio> {
        sqlx::query_scalar(
            "SELECT es_admin FROM grupo_miembros WHERE grupo_id=$1 AND usuario_id=$2 AND estado_invitacion='aceptada'",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .fetch_optional(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn crear_grupo(
        &self,
        id: Uuid,
        creador_id: Uuid,
        nombre: &str,
        descripcion: Option<&str>,
        moneda: &str,
        actividad: Option<&str>,
    ) -> Result<(), ErrorRepositorio> {
        let mut tx = self
            .begin()
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        sqlx::query(
            "INSERT INTO grupos(id,nombre,descripcion,moneda,creador_id,actividad) VALUES($1,$2,$3,$4,$5,$6)",
        )
        .bind(id)
        .bind(nombre)
        .bind(descripcion)
        .bind(moneda)
        .bind(creador_id)
        .bind(actividad)
        .execute(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        sqlx::query(
            "INSERT INTO grupo_miembros(grupo_id,usuario_id,es_admin,estado_invitacion) VALUES($1,$2,true,'aceptada')",
        )
        .bind(id)
        .bind(creador_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        tx.commit()
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: Uuid,
    ) -> Result<Vec<GrupoResumen>, ErrorRepositorio> {
        let rows = sqlx::query(
            "SELECT g.id,g.nombre,g.descripcion,g.moneda,g.actividad,m.estado_invitacion,m.es_admin FROM grupos g JOIN grupo_miembros m ON m.grupo_id=g.id WHERE m.usuario_id=$1 AND m.estado_invitacion IN ('aceptada','pendiente') ORDER BY g.fecha_creacion,g.id",
        )
        .bind(usuario_id)
        .fetch_all(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(rows
            .into_iter()
            .map(|r| GrupoResumen {
                id: r.get("id"),
                nombre: r.get("nombre"),
                descripcion: r.get("descripcion"),
                moneda: r.get("moneda"),
                actividad: r.get("actividad"),
                estado_invitacion: r.get("estado_invitacion"),
                es_admin: r.get("es_admin"),
            })
            .collect())
    }

    async fn son_amigos(&self, u1: Uuid, u2: Uuid) -> Result<bool, ErrorRepositorio> {
        amistades_db::son_amigos(self, u1, u2)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)
    }

    async fn invitar_miembro(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
    ) -> Result<bool, ErrorRepositorio> {
        let r = sqlx::query(
            "INSERT INTO grupo_miembros(grupo_id,usuario_id,estado_invitacion) VALUES($1,$2,'pendiente') ON CONFLICT(grupo_id,usuario_id) DO UPDATE SET estado_invitacion='pendiente' WHERE grupo_miembros.estado_invitacion='rechazada'",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .execute(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(r.rows_affected() > 0)
    }

    async fn responder_invitacion(
        &self,
        grupo_id: Uuid,
        usuario_id: Uuid,
        estado: &str,
    ) -> Result<bool, ErrorRepositorio> {
        let r = sqlx::query(
            "UPDATE grupo_miembros SET estado_invitacion=$3,fecha_union=now() WHERE grupo_id=$1 AND usuario_id=$2 AND estado_invitacion='pendiente'",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .bind(estado)
        .execute(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(r.rows_affected() > 0)
    }

    async fn obtener_info(&self, grupo_id: Uuid) -> Result<Option<GrupoInfo>, ErrorRepositorio> {
        let row = sqlx::query("SELECT nombre,descripcion,moneda,actividad FROM grupos WHERE id=$1")
            .bind(grupo_id)
            .fetch_optional(self)
            .await
            .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(row.map(|r| GrupoInfo {
            nombre: r.get("nombre"),
            descripcion: r.get("descripcion"),
            moneda: r.get("moneda"),
            actividad: r.get("actividad"),
        }))
    }

    async fn listar_miembros_aceptados(
        &self,
        grupo_id: Uuid,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorio> {
        let rows = sqlx::query(
            "SELECT u.id,u.nombre_usuario,u.nombre_visible,m.es_admin FROM grupo_miembros m JOIN usuarios u ON u.id=m.usuario_id WHERE m.grupo_id=$1 AND m.estado_invitacion='aceptada' ORDER BY u.nombre_usuario",
        )
        .bind(grupo_id)
        .fetch_all(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(rows
            .into_iter()
            .map(|r| MiembroGrupo {
                id: r.get("id"),
                nombre_usuario: r.get("nombre_usuario"),
                nombre_visible: r.get("nombre_visible"),
                es_admin: r.get("es_admin"),
            })
            .collect())
    }

    async fn consultar_gastos_y_balances(
        &self,
        solicitante: Uuid,
        grupo_id: Uuid,
    ) -> Result<(Vec<GastoGuardado>, Vec<Balance>), ErrorRepositorio> {
        gastos_db::consultar(self, solicitante, grupo_id)
            .await
            .map_err(|e| match e {
                ErrorGasto::SinAcceso => ErrorRepositorio::SinAcceso,
                _ => ErrorRepositorio::Almacenamiento,
            })
    }
}
