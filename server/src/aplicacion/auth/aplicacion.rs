//! Casos de uso y validaciones de identidad independientes de HTTP y PostgreSQL.
use super::Usuario;
use super::criptografia::{HASH_SIMULADO, ServicioPassword, ServicioToken};
use super::repositorio::{ErrorRepositorio, RepositorioIdentidad};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorAplicacion {
    Invalido {
        campo: &'static str,
        mensaje: &'static str,
    },
    CorreoDuplicado,
    NombreDuplicado,
    CredencialesInvalidas,
    TokenInvalido,
    Interno,
}

pub fn correo_valido(correo: &str) -> bool {
    let Some((local, dominio)) = correo.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c))
        && dominio.len() <= 253
        && dominio.split('.').count() >= 2
        && dominio.split('.').all(|p| {
            !p.is_empty()
                && !p.starts_with('-')
                && !p.ends_with('-')
                && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

pub fn validar_registro(
    nombre_usuario: &str,
    nombre_visible: &str,
    correo: &str,
    password: &str,
) -> Result<(), ErrorAplicacion> {
    if !(3..=30).contains(&nombre_usuario.len())
        || !nombre_usuario
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'_')
    {
        return Err(ErrorAplicacion::Invalido {
            campo: "nombre_usuario",
            mensaje: "Usa entre 3 y 30 letras minúsculas, dígitos, puntos o guiones bajos.",
        });
    }
    if nombre_visible.trim().is_empty() {
        return Err(ErrorAplicacion::Invalido {
            campo: "nombre_visible",
            mensaje: "El nombre visible es obligatorio.",
        });
    }
    if !correo_valido(correo) {
        return Err(ErrorAplicacion::Invalido {
            campo: "correo",
            mensaje: "Introduce un correo válido.",
        });
    }
    if password.chars().count() < 10 {
        return Err(ErrorAplicacion::Invalido {
            campo: "password",
            mensaje: "La contraseña debe tener al menos 10 caracteres.",
        });
    }
    Ok(())
}

pub async fn registrar_usuario<R: RepositorioIdentidad, P: ServicioPassword>(
    repo: &R,
    passwords: &P,
    id: Uuid,
    nombre_usuario: &str,
    nombre_visible: &str,
    correo: &str,
    password: &str,
) -> Result<Usuario, ErrorAplicacion> {
    validar_registro(nombre_usuario, nombre_visible, correo, password)?;
    let hash = passwords
        .hashear(password)
        .await
        .map_err(|_| ErrorAplicacion::Interno)?;
    repo.crear(
        id,
        nombre_usuario,
        nombre_visible.trim(),
        &correo.to_lowercase(),
        &hash,
    )
    .await
    .map_err(|err| match err {
        ErrorRepositorio::CorreoDuplicado => ErrorAplicacion::CorreoDuplicado,
        ErrorRepositorio::NombreDuplicado => ErrorAplicacion::NombreDuplicado,
        ErrorRepositorio::Almacenamiento => ErrorAplicacion::Interno,
    })
}

pub async fn iniciar_sesion<R: RepositorioIdentidad, P: ServicioPassword, T: ServicioToken>(
    repo: &R,
    passwords: &P,
    tokens: &T,
    correo: &str,
    password: &str,
) -> Result<(String, DateTime<Utc>, Usuario), ErrorAplicacion> {
    let row = repo
        .por_correo(correo)
        .await
        .map_err(|_| ErrorAplicacion::Interno)?;
    let hash = row
        .as_ref()
        .map(|r| r.hash.as_str())
        .unwrap_or(HASH_SIMULADO);
    let valida = passwords
        .verificar(password, hash)
        .await
        .map_err(|_| ErrorAplicacion::Interno)?;
    let usuario = row
        .filter(|_| valida)
        .ok_or(ErrorAplicacion::CredencialesInvalidas)?
        .usuario;
    let (token, vencimiento) = tokens
        .emitir(usuario.id)
        .map_err(|_| ErrorAplicacion::Interno)?;
    Ok((token, vencimiento, usuario))
}

pub async fn obtener_perfil<R: RepositorioIdentidad, T: ServicioToken>(
    repo: &R,
    tokens: &T,
    token: &str,
) -> Result<Usuario, ErrorAplicacion> {
    let id = tokens
        .verificar(token)
        .map_err(|_| ErrorAplicacion::TokenInvalido)?;
    repo.por_id(id)
        .await
        .map_err(|_| ErrorAplicacion::Interno)?
        .ok_or(ErrorAplicacion::TokenInvalido)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::repositorio::UsuarioConClave;
    use chrono::Duration;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeRepo(Mutex<Vec<(Usuario, String)>>);

    impl RepositorioIdentidad for FakeRepo {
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
                fecha_alta: Utc::now(),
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

    struct FakePassword;
    impl ServicioPassword for FakePassword {
        async fn hashear(&self, password: &str) -> Result<String, ()> {
            Ok(format!("hash:{password}"))
        }
        async fn verificar(&self, password: &str, hash: &str) -> Result<bool, ()> {
            Ok(hash == format!("hash:{password}"))
        }
    }

    struct FakeToken;
    impl ServicioToken for FakeToken {
        fn emitir(&self, usuario_id: Uuid) -> Result<(String, DateTime<Utc>), ()> {
            Ok((
                format!("tok:{usuario_id}"),
                Utc::now() + Duration::minutes(60),
            ))
        }
        fn verificar(&self, token: &str) -> Result<Uuid, ()> {
            token
                .strip_prefix("tok:")
                .and_then(|raw| Uuid::parse_str(raw).ok())
                .ok_or(())
        }
    }

    #[tokio::test]
    async fn registro_inicio_sesion_y_perfil_con_puertos_falsos() {
        let repo = FakeRepo::default();
        let id = Uuid::new_v4();

        let usuario = registrar_usuario(
            &repo,
            &FakePassword,
            id,
            "ana_1",
            " Ana ",
            "ANA@example.com",
            "clave-segura-123",
        )
        .await
        .unwrap();
        assert_eq!(usuario.correo, "ana@example.com");
        assert_eq!(usuario.nombre_visible, "Ana");

        let (token, _, sesion_user) = iniciar_sesion(
            &repo,
            &FakePassword,
            &FakeToken,
            "ana@example.com",
            "clave-segura-123",
        )
        .await
        .unwrap();
        assert_eq!(sesion_user.id, id);

        let perfil = obtener_perfil(&repo, &FakeToken, &token).await.unwrap();
        assert_eq!(perfil.id, id);
    }

    #[tokio::test]
    async fn registro_rechaza_datos_invalidos_y_duplicados() {
        let repo = FakeRepo::default();

        assert!(matches!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "ab",
                "Ana",
                "ana@example.com",
                "1234567890"
            )
            .await,
            Err(ErrorAplicacion::Invalido {
                campo: "nombre_usuario",
                ..
            })
        ));
        assert!(matches!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "ana",
                "   ",
                "ana@example.com",
                "1234567890"
            )
            .await,
            Err(ErrorAplicacion::Invalido {
                campo: "nombre_visible",
                ..
            })
        ));
        assert!(matches!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "ana",
                "Ana",
                "correo-malo",
                "1234567890"
            )
            .await,
            Err(ErrorAplicacion::Invalido {
                campo: "correo",
                ..
            })
        ));
        assert!(matches!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "ana",
                "Ana",
                "ana@example.com",
                "corta"
            )
            .await,
            Err(ErrorAplicacion::Invalido {
                campo: "password",
                ..
            })
        ));

        registrar_usuario(
            &repo,
            &FakePassword,
            Uuid::new_v4(),
            "ana",
            "Ana",
            "ana@example.com",
            "1234567890",
        )
        .await
        .unwrap();

        assert_eq!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "otra",
                "Otra",
                "ANA@example.com",
                "1234567890"
            )
            .await
            .err(),
            Some(ErrorAplicacion::CorreoDuplicado)
        );
        assert_eq!(
            registrar_usuario(
                &repo,
                &FakePassword,
                Uuid::new_v4(),
                "ana",
                "Otra",
                "otra@example.com",
                "1234567890"
            )
            .await
            .err(),
            Some(ErrorAplicacion::NombreDuplicado)
        );
    }

    #[tokio::test]
    async fn credenciales_invalidas_y_token_invalido_son_rechazados() {
        let repo = FakeRepo::default();
        registrar_usuario(
            &repo,
            &FakePassword,
            Uuid::new_v4(),
            "beto",
            "Beto",
            "beto@example.com",
            "clave-correcta-1",
        )
        .await
        .unwrap();

        let err_clave = iniciar_sesion(
            &repo,
            &FakePassword,
            &FakeToken,
            "beto@example.com",
            "clave-incorrecta",
        )
        .await
        .err();
        let err_inexistente = iniciar_sesion(
            &repo,
            &FakePassword,
            &FakeToken,
            "noexiste@example.com",
            "clave-incorrecta",
        )
        .await
        .err();
        assert_eq!(err_clave, Some(ErrorAplicacion::CredencialesInvalidas));
        assert_eq!(err_inexistente, err_clave);

        assert_eq!(
            obtener_perfil(&repo, &FakeToken, "token-alterado")
                .await
                .err(),
            Some(ErrorAplicacion::TokenInvalido)
        );
        let token_huerfano = format!("tok:{}", Uuid::new_v4());
        assert_eq!(
            obtener_perfil(&repo, &FakeToken, &token_huerfano)
                .await
                .err(),
            Some(ErrorAplicacion::TokenInvalido)
        );
    }
}
