//! Puertos y adaptadores de criptografía de contraseñas y tokens JWT.
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Hash dummy para mantener el mismo trabajo de verificación cuando el usuario no existe.
pub const HASH_SIMULADO: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$u6B8ACMG5q7AnDYaOAYTL3R4cO3l5EfE0rZp8Qm8STI";

#[derive(Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub exp: usize,
}

#[allow(async_fn_in_trait)]
pub trait ServicioPassword {
    async fn hashear(&self, password: &str) -> Result<String, ()>;
    async fn verificar(&self, password: &str, hash: &str) -> Result<bool, ()>;
}

#[allow(clippy::result_unit_err)]
pub trait ServicioToken {
    fn emitir(&self, usuario_id: Uuid) -> Result<(String, DateTime<Utc>), ()>;
    fn verificar(&self, token: &str) -> Result<Uuid, ()>;
}

pub struct PasswordArgon2;

impl ServicioPassword for PasswordArgon2 {
    async fn hashear(&self, password: &str) -> Result<String, ()> {
        let clave = password.to_string();
        tokio::task::spawn_blocking(move || {
            Argon2::default()
                .hash_password(clave.as_bytes(), &SaltString::generate(&mut OsRng))
                .map(|h| h.to_string())
                .map_err(|_| ())
        })
        .await
        .map_err(|_| ())?
    }

    async fn verificar(&self, password: &str, hash: &str) -> Result<bool, ()> {
        let clave = password.to_string();
        let hash_guardado = hash.to_string();
        tokio::task::spawn_blocking(move || {
            PasswordHash::new(&hash_guardado).ok().is_some_and(|h| {
                Argon2::default()
                    .verify_password(clave.as_bytes(), &h)
                    .is_ok()
            })
        })
        .await
        .map_err(|_| ())
    }
}

pub struct TokenJwt<'a> {
    secret: &'a str,
    duracion: Duration,
}

impl<'a> TokenJwt<'a> {
    pub fn new(secret: &'a str, duracion: Duration) -> Self {
        Self { secret, duracion }
    }
}

impl ServicioToken for TokenJwt<'_> {
    fn emitir(&self, usuario_id: Uuid) -> Result<(String, DateTime<Utc>), ()> {
        let vencimiento = Utc::now() + self.duracion;
        let token = encode(
            &Header::default(),
            &Claims {
                sub: usuario_id,
                exp: vencimiento.timestamp() as usize,
            },
            &EncodingKey::from_secret(self.secret.as_bytes()),
        )
        .map_err(|_| ())?;
        Ok((token, vencimiento))
    }

    fn verificar(&self, token: &str) -> Result<Uuid, ()> {
        let mut validation = Validation::default();
        validation.leeway = 0;
        let claims = decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map_err(|_| ())?
        .claims;
        if claims.exp <= Utc::now().timestamp() as usize {
            return Err(());
        }
        Ok(claims.sub)
    }
}
