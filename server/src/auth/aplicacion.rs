//! Operaciones de identidad independientes del adaptador de persistencia.
use super::Usuario;
use super::repositorio::{ErrorRepositorio, RepositorioIdentidad, UsuarioConClave};
use uuid::Uuid;

pub(super) async fn registrar<R: RepositorioIdentidad>(
    repo: &R,
    id: Uuid,
    nombre: &str,
    visible: &str,
    correo: &str,
    hash: &str,
) -> Result<Usuario, ErrorRepositorio> {
    repo.crear(id, nombre, visible.trim(), &correo.to_lowercase(), hash)
        .await
}

pub(super) async fn buscar_por_correo<R: RepositorioIdentidad>(
    repo: &R,
    correo: &str,
) -> Result<Option<UsuarioConClave>, ErrorRepositorio> {
    repo.por_correo(correo).await
}

pub(super) async fn buscar_por_id<R: RepositorioIdentidad>(
    repo: &R,
    id: Uuid,
) -> Result<Option<Usuario>, ErrorRepositorio> {
    repo.por_id(id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Vec<(Usuario, String)>>);
    impl RepositorioIdentidad for Fake {
        async fn crear(
            &self,
            id: Uuid,
            nombre: &str,
            visible: &str,
            correo: &str,
            hash: &str,
        ) -> Result<Usuario, ErrorRepositorio> {
            let mut usuarios = self.0.lock().unwrap();
            if usuarios
                .iter()
                .any(|(u, _)| u.correo.eq_ignore_ascii_case(correo))
            {
                return Err(ErrorRepositorio::CorreoDuplicado);
            }
            if usuarios.iter().any(|(u, _)| u.nombre_usuario == nombre) {
                return Err(ErrorRepositorio::NombreDuplicado);
            }
            let usuario = Usuario {
                id,
                nombre_usuario: nombre.into(),
                nombre_visible: visible.into(),
                correo: correo.into(),
                fecha_alta: chrono::Utc::now(),
            };
            usuarios.push((usuario.clone(), hash.into()));
            Ok(usuario)
        }
        async fn por_correo(
            &self,
            correo: &str,
        ) -> Result<Option<UsuarioConClave>, ErrorRepositorio> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|(u, _)| u.correo.eq_ignore_ascii_case(correo))
                .map(|(u, hash)| UsuarioConClave {
                    usuario: u.clone(),
                    hash: hash.clone(),
                }))
        }
        async fn por_id(&self, id: Uuid) -> Result<Option<Usuario>, ErrorRepositorio> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|(u, _)| u.id == id)
                .map(|(u, _)| u.clone()))
        }
    }

    #[tokio::test]
    async fn casos_de_identidad_funcionan_con_repositorio_falso() {
        let repo = Fake::default();
        let id = Uuid::new_v4();
        let usuario = registrar(&repo, id, "ana", " Ana ", "ANA@example.com", "hash")
            .await
            .unwrap();
        assert_eq!(usuario.correo, "ana@example.com");
        assert_eq!(usuario.nombre_visible, "Ana");
        assert_eq!(
            buscar_por_correo(&repo, "ANA@example.com")
                .await
                .unwrap()
                .unwrap()
                .hash,
            "hash"
        );
        assert_eq!(buscar_por_id(&repo, id).await.unwrap().unwrap().id, id);
        assert!(matches!(
            registrar(
                &repo,
                Uuid::new_v4(),
                "otro",
                "Otro",
                "ANA@example.com",
                "hash"
            )
            .await,
            Err(ErrorRepositorio::CorreoDuplicado)
        ));
        assert!(
            buscar_por_id(&repo, Uuid::new_v4())
                .await
                .unwrap()
                .is_none()
        );
    }
    
#[tokio::test]
    async fn nombre_de_usuario_duplicado_es_rechazado() {
        let repo = Fake::default();
        registrar(&repo, Uuid::new_v4(), "ana", "Ana", "ana@example.com", "h1")
            .await
            .unwrap();

        let resultado = registrar(
            &repo,
            Uuid::new_v4(),
            "ana",
            "Otra Ana",
            "otra@example.com",
            "h2",
        )
        .await;

        assert!(matches!(resultado, Err(ErrorRepositorio::NombreDuplicado)));
    }

    #[tokio::test]
    async fn buscar_por_correo_inexistente_devuelve_none() {
        let repo = Fake::default();
        let encontrado = buscar_por_correo(&repo, "nadie@example.com").await.unwrap();
        assert!(encontrado.is_none());
    }

    #[tokio::test]
    async fn buscar_por_correo_es_insensible_a_mayusculas() {
        let repo = Fake::default();
        registrar(&repo, Uuid::new_v4(), "beto", "Beto", "Beto@Example.com", "h1")
            .await
            .unwrap();

        let encontrado = buscar_por_correo(&repo, "BETO@EXAMPLE.COM")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(encontrado.usuario.nombre_usuario, "beto");
        assert_eq!(encontrado.usuario.correo, "beto@example.com");
    }
}
