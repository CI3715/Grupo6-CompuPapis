//! Almacén de secretos del sistema operativo (keyring / Android Keystore) y en memoria.

use crate::domain::ErrorDominio;
use cuentas_claras_aplicacion::sincronizacion_personal::AlmacenSecretos;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SERVICIO_KEYRING: &str = "cuentas-claras-sync-personal";

/// Adaptador real respaldado por el almacén de secretos del sistema operativo (keyring).
/// En Android se usa un almacén cifrado con una clave de Android Keystore.
pub struct AlmacenSecretosSo {
    servicio: String,
}

impl AlmacenSecretosSo {
    pub fn nuevo(prefijo_instancia: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(prefijo_instancia.as_bytes());
        let sufijo = format!("{:x}", hasher.finalize());
        Self {
            servicio: format!("{SERVICIO_KEYRING}-{}", &sufijo[..12]),
        }
    }

    #[cfg(all(test, not(target_os = "android")))]
    pub fn comprobar_escritura_para_prueba(&self) -> Result<(), keyring::Error> {
        let entrada = keyring::Entry::new(&self.servicio, "sonda-de-prueba")?;
        entrada.set_password("secreto-temporal-de-prueba")?;
        entrada
            .delete_credential()
            .expect("El llavero debe permitir borrar el secreto temporal de prueba");
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
impl AlmacenSecretos for AlmacenSecretosSo {
    fn guardar(&self, clave: &str, valor: &str) -> Result<(), ErrorDominio> {
        let entry = keyring::Entry::new(&self.servicio, clave).map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo acceder al almacén de secretos del sistema operativo.",
            )
        })?;
        entry.set_password(valor).map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo guardar el secreto en el almacén del sistema operativo. Verifica que el llavero del sistema esté desbloqueado.",
            )
        })
    }

    fn leer(&self, clave: &str) -> Result<Option<String>, ErrorDominio> {
        let entry = keyring::Entry::new(&self.servicio, clave).map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo acceder al almacén de secretos del sistema operativo.",
            )
        })?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(ErrorDominio::nuevo(
                "secretos",
                "No se pudo leer el secreto desde el almacén del sistema operativo.",
            )),
        }
    }

    fn eliminar(&self, clave: &str) -> Result<(), ErrorDominio> {
        let entry = keyring::Entry::new(&self.servicio, clave).map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo acceder al almacén de secretos del sistema operativo.",
            )
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(ErrorDominio::nuevo(
                "secretos",
                "No se pudo eliminar el secreto del almacén del sistema operativo.",
            )),
        }
    }
}

/// Android protege los secretos con una clave del Keystore del dispositivo.
#[cfg(target_os = "android")]
impl AlmacenSecretos for AlmacenSecretosSo {
    fn guardar(&self, clave: &str, valor: &str) -> Result<(), ErrorDominio> {
        self.entrada_android(clave)?
            .set_password(valor)
            .map_err(|_| {
                ErrorDominio::nuevo(
                    "secretos",
                    "No se pudo guardar el secreto en Android Keystore.",
                )
            })
    }

    fn leer(&self, clave: &str) -> Result<Option<String>, ErrorDominio> {
        match self.entrada_android(clave)?.get_password() {
            Ok(valor) => Ok(Some(valor)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(_) => Err(ErrorDominio::nuevo(
                "secretos",
                "No se pudo leer el secreto en Android Keystore.",
            )),
        }
    }

    fn eliminar(&self, clave: &str) -> Result<(), ErrorDominio> {
        match self.entrada_android(clave)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(_) => Err(ErrorDominio::nuevo(
                "secretos",
                "No se pudo eliminar el secreto de Android Keystore.",
            )),
        }
    }
}

#[cfg(target_os = "android")]
impl AlmacenSecretosSo {
    fn entrada_android(&self, clave: &str) -> Result<keyring_core::Entry, ErrorDominio> {
        let almacen: Arc<keyring_core::CredentialStore> =
            android_native_keyring_store::Store::new().map_err(|_| {
                ErrorDominio::nuevo("secretos", "No se pudo abrir Android Keystore.")
            })?;
        keyring_core::Entry::new_in_store(&almacen, &self.servicio, clave).map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo acceder al secreto en Android Keystore.",
            )
        })
    }
}

/// Adaptador en memoria para pruebas unitarias e integración sin depender del llavero del SO.
#[derive(Default, Clone)]
pub struct AlmacenSecretosMemoria {
    datos: Arc<Mutex<HashMap<String, String>>>,
}

impl AlmacenSecretos for AlmacenSecretosMemoria {
    fn guardar(&self, clave: &str, valor: &str) -> Result<(), ErrorDominio> {
        self.datos
            .lock()
            .map_err(|_| ErrorDominio::nuevo("secretos", "Error interno en almacén de secretos."))?
            .insert(clave.to_string(), valor.to_string());
        Ok(())
    }

    fn leer(&self, clave: &str) -> Result<Option<String>, ErrorDominio> {
        Ok(self
            .datos
            .lock()
            .map_err(|_| ErrorDominio::nuevo("secretos", "Error interno en almacén de secretos."))?
            .get(clave)
            .cloned())
    }

    fn eliminar(&self, clave: &str) -> Result<(), ErrorDominio> {
        self.datos
            .lock()
            .map_err(|_| ErrorDominio::nuevo("secretos", "Error interno en almacén de secretos."))?
            .remove(clave);
        Ok(())
    }
}
