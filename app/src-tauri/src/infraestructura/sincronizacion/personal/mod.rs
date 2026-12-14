//! Adaptadores de sincronización personal entre dispositivos (secretos, carpeta, Git CLI y libgit2).

mod carpeta;
mod git_cli;
#[cfg(any(target_os = "android", test))]
pub(crate) mod git_nativo;
mod memoria;
mod secretos;

pub use carpeta::TransporteCarpeta;
pub use cuentas_claras_aplicacion::sincronizacion_personal::*;
pub use git_cli::{CredencialesGit, TransporteGit};
pub use memoria::TransporteMemoria;
pub use secretos::{AlmacenSecretosMemoria, AlmacenSecretosSo};

use crate::domain::ErrorDominio;
use crate::respaldo::{CifradorArgon2AesGcm, CifradorRespaldo, ParametrosKdf};
use crate::sqlite_repo::RepositorioSqlite;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub use cuentas_claras_aplicacion::transporte_sincronizacion::{
    ErrorTransporte, ReferenciaLote, ResultadoPublicacion, TransporteSincronizacion,
};

pub(super) fn validar_segmento_seguro(segmento: &str) -> Result<(), ErrorTransporte> {
    if segmento.is_empty()
        || segmento.contains('/')
        || segmento.contains('\\')
        || segmento.contains("..")
        || segmento.starts_with('.')
    {
        return Err(ErrorTransporte::ErrorOperacion(
            "Nombre de dispositivo o lote inválido.".into(),
        ));
    }
    Ok(())
}


// =========================================================
// CONFIGURACIÓN Y MOTOR DE SINCRONIZACIÓN INCREMENTAL
// =========================================================

struct TransportePorLibro<'a> {
    base: &'a mut dyn TransporteSincronizacion,
    prefijo: Option<String>,
}

impl TransportePorLibro<'_> {
    fn nombre_dispositivo(&self, id: &str) -> Result<String, ErrorTransporte> {
        validar_segmento_seguro(id)?;

        // Si tenemos un usuario le agregamos su prefijo
        if let Some(prefijo) = &self.prefijo {
            let nombre = format!("{}{}", prefijo, id);
            return Ok(nombre);
        }

        // El libro sin sesion no debe usar lotes de otros libros
        if id.starts_with("libro-") {
            return Err(ErrorTransporte::ErrorOperacion(
                "El lote pertenece a otro libro.".into(),
            ));
        }

        Ok(id.to_string())
    }
}

impl TransporteSincronizacion for TransportePorLibro<'_> {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        self.base.preparar()
    }

    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        let lotes = self.base.listar_lotes()?;
        let mut resp = Vec::new();

        // Vamos revisando cada lote
        for mut lote in lotes {
            if let Some(prefijo) = &self.prefijo {
                let id = match lote.dispositivo_id.strip_prefix(prefijo) {
                    Some(id) => id,
                    None => continue,
                };

                if id.is_empty() {
                    continue;
                }

                // Quitamos el prefijo y dejamos el id que tenia antes
                lote.dispositivo_id = id.to_string();
            } else {
                // Saltamos los lotes que son de algun usuario
                if lote.dispositivo_id.starts_with("libro-") {
                    continue;
                }
            }

            resp.push(lote);
        }

        Ok(resp)
    }

    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
        let mut copia = lote.clone();
        let id = self.nombre_dispositivo(&lote.dispositivo_id)?;

        copia.dispositivo_id = id;

        self.base.leer_lote(&copia)
    }

    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        // Buscamos donde tenemos que guardar el lote
        let id = self.nombre_dispositivo(dispositivo_id)?;

        self.base.escribir_lote(&id, nombre_archivo, contenido)
    }

    fn publicar(&mut self, mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        self.base.publicar(mensaje)
    }
}

/// Sincroniza lotes cifrados en cuatro pasos usando el puerto de cifrado, RelojSistema y GeneradorUuid.
pub fn ejecutar_sincronizacion_personal_con_cifrador(
    repo: &mut RepositorioSqlite,
    transporte: &mut dyn TransporteSincronizacion,
    cifrador: &dyn CifradorRespaldo,
    destino_clave: &str,
    frase: &str,
) -> Result<InformeSyncPersonal, ErrorDominio> {
    let mut clave = destino_clave.to_string();
    let mut prefijo = None;

    // Si tenemos un usuario usamos una clave distinta para su libro
    if let Some(usuario) = repo.usuario_libro() {
        let id = format!("{:x}", Sha256::digest(usuario.as_bytes()));

        prefijo = Some(format!("libro-{}-", id));

        let texto = format!("{}:{}", destino_clave, usuario);
        clave = format!("{:x}", Sha256::digest(texto.as_bytes()));
    }

    let mut transporte_libro = TransportePorLibro {
        base: transporte,
        prefijo,
    };

    ejecutar_sincronizacion_personal_con_puertos(
        repo,
        &mut transporte_libro,
        cifrador,
        &clave,
        frase,
        &crate::RelojSistema,
        &crate::GeneradorUuid,
    )
}

/// Ejecuta el motor de sincronización delegando el cifrado al adaptador real.
pub fn ejecutar_sincronizacion_personal(
    repo: &mut RepositorioSqlite,
    transporte: &mut dyn TransporteSincronizacion,
    destino_clave: &str,
    frase: &str,
    params_kdf: ParametrosKdf,
) -> Result<InformeSyncPersonal, ErrorDominio> {
    let adaptador = CifradorArgon2AesGcm::con_parametros(params_kdf);
    ejecutar_sincronizacion_personal_con_cifrador(
        repo,
        transporte,
        &adaptador,
        destino_clave,
        frase,
    )
}

/// Construye el transporte real (Carpeta o Git) a partir de la configuración guardada y ejecuta la sincronización.
pub fn sincronizar_con_destino_configurado(
    repo: &mut RepositorioSqlite,
    secretos: &dyn AlmacenSecretos,
    directorio_datos_app: &Path,
    params_kdf: ParametrosKdf,
) -> Result<InformeSyncPersonal, ErrorDominio> {
    let cfg = obtener_configuracion_sync(repo)?.ok_or_else(|| {
        ErrorDominio::nuevo(
            "destino",
            "No hay ningún destino de sincronización configurado todavía.",
        )
    })?;
    let frase = secretos.leer(CLAVE_SECRETO_FRASE)?.ok_or_else(|| {
        ErrorDominio::nuevo(
            "frase",
            "No se encontró la frase de paso en el almacén de secretos. Configúrala nuevamente.",
        )
    })?;
    let clave_destino = cfg.clave_destino();

    match cfg.tipo {
        TipoDestinoSync::Carpeta => {
            let mut transporte = TransporteCarpeta::nuevo(PathBuf::from(&cfg.destino));
            ejecutar_sincronizacion_personal(
                repo,
                &mut transporte,
                &clave_destino,
                &frase,
                params_kdf,
            )
        }
        TipoDestinoSync::Git => {
            let cred_secreto = secretos.leer(CLAVE_SECRETO_GIT_TOKEN)?;
            let credenciales = cred_secreto.map(|secreto| CredencialesGit {
                usuario: cfg.usuario_git.clone().unwrap_or_else(|| "git".to_string()),
                secreto,
            });
            let dir_clon = directorio_datos_app
                .join("sync_git_clones")
                .join(&clave_destino[..16]);
            #[cfg(not(target_os = "android"))]
            let mut transporte = TransporteGit::nuevo(
                cfg.destino.clone(),
                cfg.rama.clone().unwrap_or_else(|| "main".to_string()),
                dir_clon,
                credenciales,
            );
            #[cfg(target_os = "android")]
            let mut transporte = git_nativo::TransporteGitNativo::nuevo(
                cfg.destino.clone(),
                cfg.rama.clone().unwrap_or_else(|| "main".to_string()),
                dir_clon,
                credenciales,
            );
            ejecutar_sincronizacion_personal(
                repo,
                &mut transporte,
                &clave_destino,
                &frase,
                params_kdf,
            )
        }
    }
}
