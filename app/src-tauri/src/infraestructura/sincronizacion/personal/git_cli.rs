//! Adaptador de transporte Git por CLI con credenciales efímeras via GIT_ASKPASS.

use super::carpeta::{escribir_lote_atomico_en_carpeta, listar_lotes_en_carpeta};
use super::{
    ErrorTransporte, ReferenciaLote, ResultadoPublicacion, TransporteSincronizacion,
    validar_segmento_seguro,
};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct CredencialesGit {
    pub usuario: String,
    pub secreto: String,
}

pub struct TransporteGit {
    url_remota: String,
    rama: String,
    directorio_clon: PathBuf,
    credenciales: Option<CredencialesGit>,
}

impl TransporteGit {
    pub fn nuevo(
        url_remota: String,
        rama: String,
        directorio_clon: PathBuf,
        credenciales: Option<CredencialesGit>,
    ) -> Self {
        let rama_limpia = if rama.trim().is_empty() {
            "main".to_string()
        } else {
            rama.trim().to_string()
        };
        Self {
            url_remota: url_remota.trim().to_string(),
            rama: rama_limpia,
            directorio_clon,
            credenciales,
        }
    }

    fn dir_dispositivos(&self) -> PathBuf {
        self.directorio_clon.join("dispositivos")
    }

    /// Ejecuta un comando `git` pasando credenciales solo por memoria/entorno efímero (GIT_ASKPASS),
    /// jamás guardando credenciales en `.git/config`, en la URL ni en archivos persistentes.
    fn ejecutar_git(
        &self,
        cwd: Option<&Path>,
        args: &[&str],
    ) -> Result<(bool, String, String), ErrorTransporte> {
        let mut cmd = Command::new("git");
        #[cfg(target_os = "linux")]
        if let (Some(appdir), Some(rutas)) = (
            std::env::var_os("APPDIR"),
            std::env::var_os("LD_LIBRARY_PATH"),
        ) {
            let rutas_sistema = rutas_fuera_del_appimage(&rutas, Path::new(&appdir));
            if rutas_sistema.is_empty() {
                cmd.env_remove("LD_LIBRARY_PATH");
            } else if let Ok(valor) = std::env::join_paths(rutas_sistema) {
                cmd.env("LD_LIBRARY_PATH", valor);
            }
        }
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        cmd.args(args);
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        // Evita prompts interactivos de SSH o helpers externos si ya se proveen credenciales
        cmd.env("GCM_INTERACTIVE", "never");

        let mut script_temporal: Option<PathBuf> = None;
        if let Some(creds) = &self.credenciales {
            let ruta_askpass = crear_script_askpass_temporal()?;
            cmd.env("GIT_ASKPASS", &ruta_askpass);
            cmd.env("CC_GIT_USER", &creds.usuario);
            cmd.env("CC_GIT_PASS", &creds.secreto);
            script_temporal = Some(ruta_askpass);
        }

        let salida = cmd.output();
        if let Some(tmp) = script_temporal {
            let _ = std::fs::remove_file(tmp);
        }

        let output = salida.map_err(|_| {
            ErrorTransporte::ErrorOperacion(
                "No se encontró Git instalado en este dispositivo. Instala Git para sincronizar con un repositorio."
                    .into(),
            )
        })?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        Ok((output.status.success(), stdout, stderr))
    }

    fn clasificar_error_git(&self, stderr: &str) -> ErrorTransporte {
        let lower = stderr.to_lowercase();
        if lower.contains("authentication failed")
            || lower.contains("invalid username")
            || lower.contains("could not read username")
            || lower.contains("could not read password")
            || lower.contains("permission denied (publickey")
            || lower.contains("returned error: 401")
            || lower.contains("returned error: 403")
            || lower.contains("access denied")
        {
            return ErrorTransporte::CredencialesInvalidas;
        }
        ErrorTransporte::DestinoInaccesible(
            "No se pudo llegar al repositorio Git; verifica tu conexión y la dirección configurada. Se reintentará."
                .into(),
        )
    }

    fn rama_remota_existe(&self) -> Result<bool, ErrorTransporte> {
        let ref_remota = format!("refs/remotes/origin/{}", self.rama);
        let (ok, _, _) = self.ejecutar_git(
            Some(&self.directorio_clon),
            &["rev-parse", "--verify", &ref_remota],
        )?;
        Ok(ok)
    }

    fn head_tiene_commits(&self) -> Result<bool, ErrorTransporte> {
        let (ok, _, _) = self.ejecutar_git(
            Some(&self.directorio_clon),
            &["rev-parse", "--verify", "HEAD"],
        )?;
        Ok(ok)
    }
    // Guardamos en un commit los lotes completos que quedaron en el clon
    fn confirmar_lotes_locales(&self, mensaje: &str) -> Result<(), ErrorTransporte> {
        if listar_lotes_en_carpeta(&self.dir_dispositivos())?.is_empty() {
            return Ok(());
        }

        let ruta = ":(glob)dispositivos/*/*.ccsync";

        let (ok, _, _) = self.ejecutar_git(Some(&self.directorio_clon), &["add", "--", ruta])?;

        if !ok {
            return Err(ErrorTransporte::ErrorOperacion(
                "No se pudieron preparar los lotes de Git.".into(),
            ));
        }

        let (ok, cambios, _) = self.ejecutar_git(
            Some(&self.directorio_clon),
            &["diff", "--cached", "--name-only", "--", ruta],
        )?;

        if !ok {
            return Err(ErrorTransporte::ErrorOperacion(
                "No se pudieron revisar los lotes de Git.".into(),
            ));
        }

        if !cambios.trim().is_empty() {
            let (ok, _, _) = self.ejecutar_git(
                Some(&self.directorio_clon),
                &[
                    "-c",
                    "user.name=Cuentas Claras",
                    "-c",
                    "user.email=sync@cuentas-claras.local",
                    "commit",
                    "-m",
                    mensaje,
                    "--",
                    ruta,
                ],
            )?;

            if !ok {
                return Err(ErrorTransporte::ErrorOperacion(
                    "No se pudieron confirmar los lotes de Git.".into(),
                ));
            }
        }

        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn rutas_fuera_del_appimage(rutas: &std::ffi::OsStr, appdir: &Path) -> Vec<PathBuf> {
    std::env::split_paths(rutas)
        .filter(|ruta| !ruta.starts_with(appdir))
        .collect()
}

#[cfg(all(test, target_os = "linux"))]
mod pruebas_entorno_git {
    use super::*;

    #[test]
    fn excluye_bibliotecas_del_appimage_y_conserva_las_del_sistema() {
        let rutas = std::ffi::OsStr::new(
            "/tmp/.mount_app/usr/lib:/opt/lib:/tmp/.mount_app/lib:/tmp/.mount_app-otro/lib",
        );
        assert_eq!(
            rutas_fuera_del_appimage(rutas, Path::new("/tmp/.mount_app")),
            vec![
                PathBuf::from("/opt/lib"),
                PathBuf::from("/tmp/.mount_app-otro/lib")
            ]
        );
    }
}

fn crear_script_askpass_temporal() -> Result<PathBuf, ErrorTransporte> {
    let dir = std::env::temp_dir();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ruta = dir.join(format!("cc_askpass_{}.sh", uuid::Uuid::new_v4()));
        let contenido = "#!/bin/sh\ncase \"$1\" in\n  *Username*|*username*) printf '%s\\n' \"$CC_GIT_USER\" ;;\n  *) printf '%s\\n' \"$CC_GIT_PASS\" ;;\nesac\n";
        std::fs::write(&ruta, contenido).map_err(|_| {
            ErrorTransporte::ErrorOperacion("No se pudo preparar la autenticación de Git.".into())
        })?;
        std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o700)).map_err(|_| {
            ErrorTransporte::ErrorOperacion("No se pudo preparar la autenticación de Git.".into())
        })?;
        Ok(ruta)
    }
    #[cfg(windows)]
    {
        let ruta = dir.join(format!("cc_askpass_{}.cmd", uuid::Uuid::new_v4()));
        let contenido = "@echo off\r\necho %~1 | findstr /I \"username\" >nul\r\nif %errorlevel%==0 (\r\n  echo %CC_GIT_USER%\r\n) else (\r\n  echo %CC_GIT_PASS%\r\n)\r\n";
        std::fs::write(&ruta, contenido).map_err(|_| {
            ErrorTransporte::ErrorOperacion("No se pudo preparar la autenticación de Git.".into())
        })?;
        Ok(ruta)
    }
}

impl TransporteSincronizacion for TransporteGit {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        if self.url_remota.is_empty() {
            return Err(ErrorTransporte::DestinoInaccesible(
                "Configura la dirección del repositorio Git antes de sincronizar.".into(),
            ));
        }

        if let Some(padre) = self.directorio_clon.parent() {
            let _ = std::fs::create_dir_all(padre);
        }

        let git_dir = self.directorio_clon.join(".git");
        if !git_dir.exists() {
            if self.directorio_clon.exists() {
                return Err(ErrorTransporte::ErrorOperacion(
                    "La carpeta local de sincronización ya existe y no es un repositorio Git. Revisa su contenido antes de continuar.".into(),
                ));
            }
            let ruta_str = self.directorio_clon.to_string_lossy().to_string();
            let (ok, _, stderr) =
                self.ejecutar_git(None, &["clone", &self.url_remota, &ruta_str])?;
            if !ok {
                return Err(self.clasificar_error_git(&stderr));
            }
            // Asegurar que la rama local activa sea la configurada
            let _ = self.ejecutar_git(Some(&self.directorio_clon), &["checkout", "-B", &self.rama]);
            if self.rama_remota_existe()? {
                let origen = format!("origin/{}", self.rama);
                let _ =
                    self.ejecutar_git(Some(&self.directorio_clon), &["reset", "--hard", &origen]);
            }
        } else {
            // Actualizar URL remota por si el usuario la cambió (sin credenciales incrustadas)
            let _ = self.ejecutar_git(
                Some(&self.directorio_clon),
                &["remote", "set-url", "origin", &self.url_remota],
            );
            // Puede que haya quedado un lote sin publicar al cerrar la aplicacion
            self.confirmar_lotes_locales("Recuperar lotes de sincronizacion")?;
            let (ok_fetch, _, stderr_fetch) =
                self.ejecutar_git(Some(&self.directorio_clon), &["fetch", "origin"])?;
            if !ok_fetch {
                return Err(self.clasificar_error_git(&stderr_fetch));
            }

            if self.rama_remota_existe()? {
                let origen = format!("origin/{}", self.rama);
                if self.head_tiene_commits()? {
                    let (ok_rebase, _, _) =
                        self.ejecutar_git(Some(&self.directorio_clon), &["rebase", &origen])?;
                    if !ok_rebase {
                        let _ =
                            self.ejecutar_git(Some(&self.directorio_clon), &["rebase", "--abort"]);
                        // Fallback limpio: merge no destructivo (los lotes viven en archivos únicos por dispositivo)
                        let (ok_merge, _, stderr_merge) = self.ejecutar_git(
                            Some(&self.directorio_clon),
                            &[
                                "-c",
                                "user.name=Cuentas Claras",
                                "-c",
                                "user.email=sync@cuentas-claras.local",
                                "merge",
                                "--no-edit",
                                &origen,
                            ],
                        )?;
                        if !ok_merge {
                            return Err(self.clasificar_error_git(&stderr_merge));
                        }
                    }
                } else {
                    let _ = self.ejecutar_git(
                        Some(&self.directorio_clon),
                        &["checkout", "-B", &self.rama, &origen],
                    );
                }
            }
        }

        std::fs::create_dir_all(self.dir_dispositivos()).map_err(|_| {
            ErrorTransporte::ErrorOperacion(
                "No se pudo preparar la carpeta local del repositorio Git.".into(),
            )
        })?;
        Ok(())
    }

    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        listar_lotes_en_carpeta(&self.dir_dispositivos())
    }

    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
        validar_segmento_seguro(&lote.dispositivo_id)?;
        validar_segmento_seguro(&lote.nombre_archivo)?;
        let ruta = self
            .dir_dispositivos()
            .join(&lote.dispositivo_id)
            .join(&lote.nombre_archivo);
        std::fs::read(&ruta).map_err(|_| {
            ErrorTransporte::DestinoInaccesible(
                "No se pudo leer el lote desde el repositorio local.".into(),
            )
        })
    }

    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        escribir_lote_atomico_en_carpeta(
            &self.dir_dispositivos(),
            dispositivo_id,
            nombre_archivo,
            contenido,
        )
    }

    fn publicar(&mut self, mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        self.confirmar_lotes_locales(mensaje)?;

        if !self.head_tiene_commits()? {
            return Ok(ResultadoPublicacion::Publicado);
        }

        let refspec = format!("HEAD:{}", self.rama);
        let (ok_push, _, stderr_push) = self.ejecutar_git(
            Some(&self.directorio_clon),
            &["push", "-u", "origin", &refspec],
        )?;
        if ok_push {
            return Ok(ResultadoPublicacion::Publicado);
        }

        let lower = stderr_push.to_lowercase();
        if lower.contains("non-fast-forward")
            || lower.contains("fetch first")
            || lower.contains("[rejected]")
            || lower.contains("failed to push some refs")
        {
            return Ok(ResultadoPublicacion::RemotoActualizado);
        }

        Err(self.clasificar_error_git(&stderr_push))
    }
}
