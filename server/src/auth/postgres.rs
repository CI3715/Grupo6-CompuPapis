//! Adaptador PostgreSQL del puerto de identidad.
use super::Usuario;
use super::repositorio::{ErrorRepositorio, RepositorioIdentidad, UsuarioConClave};
use sqlx::{PgPool, Row};
use uuid::Uuid;

fn convertir(row: &sqlx::postgres::PgRow) -> Usuario {
    Usuario {
        id: row.get("id"),
        nombre_usuario: row.get("nombre_usuario"),
        nombre_visible: row.get("nombre_visible"),
        correo: row.get("correo"),
        fecha_alta: row.get("fecha_alta"),
    }
}

impl RepositorioIdentidad for PgPool {
    async fn crear(
        &self,
        id: Uuid,
        nombre: &str,
        visible: &str,
        correo: &str,
        hash: &str,
    ) -> Result<Usuario, ErrorRepositorio> {
        let result = sqlx::query("INSERT INTO usuarios (id,nombre_usuario,nombre_visible,correo,password_hash) VALUES ($1,$2,$3,$4,$5) RETURNING id,nombre_usuario,nombre_visible,correo,fecha_alta")
            .bind(id).bind(nombre).bind(visible).bind(correo).bind(hash).fetch_one(self).await;
        match result {
            Ok(row) => Ok(convertir(&row)),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                if e.constraint() == Some("usuarios_correo_normalizado") {
                    Err(ErrorRepositorio::CorreoDuplicado)
                } else {
                    Err(ErrorRepositorio::NombreDuplicado)
                }
            }
            Err(_) => Err(ErrorRepositorio::Almacenamiento),
        }
    }
    async fn por_correo(&self, correo: &str) -> Result<Option<UsuarioConClave>, ErrorRepositorio> {
        let row = sqlx::query("SELECT id,nombre_usuario,nombre_visible,correo,fecha_alta,password_hash FROM usuarios WHERE lower(correo) = lower($1)")
            .bind(correo).fetch_optional(self).await.map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(row.map(|r| UsuarioConClave {
            usuario: convertir(&r),
            hash: r.get("password_hash"),
        }))
    }
    async fn por_id(&self, id: Uuid) -> Result<Option<Usuario>, ErrorRepositorio> {
        let row = sqlx::query(
            "SELECT id,nombre_usuario,nombre_visible,correo,fecha_alta FROM usuarios WHERE id=$1",
        )
        .bind(id)
        .fetch_optional(self)
        .await
        .map_err(|_| ErrorRepositorio::Almacenamiento)?;
        Ok(row.as_ref().map(convertir))
    }
}
