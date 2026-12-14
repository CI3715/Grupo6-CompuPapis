//! Transporte Git sin ejecutables externos para Android.
use super::carpeta::{escribir_lote_atomico_en_carpeta, listar_lotes_en_carpeta};
use super::*;
use git2::{Cred, FetchOptions, PushOptions, RemoteCallbacks, Repository};

pub struct TransporteGitNativo {
    url: String,
    rama: String,
    directorio: PathBuf,
    credenciales: Option<CredencialesGit>,
}

impl TransporteGitNativo {
    #[cfg(target_os = "android")]
    fn preparar_certificados(&self) -> Result<(), ErrorTransporte> {
        use std::sync::Mutex;

        static TLS_LISTO: Mutex<bool> = Mutex::new(false);
        let mut listo = TLS_LISTO.lock().unwrap_or_else(|e| e.into_inner());
        if *listo {
            return Ok(());
        }
        // Dispara la inicialización global de libgit2/OpenSSL antes de cargar las raíces.
        let _ = git2::opts::strict_object_creation(true);

        let mut cargados = 0usize;
        for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
            let der: &[u8] = cert.as_ref();
            let mut ptr = der.as_ptr();
            // SAFETY: `d2i_X509` lee exactamente `der.len()` bytes válidos de DER y
            // devuelve un `*mut X509` propio. `GIT_OPT_ADD_SSL_X509_CERT` lo registra
            // con `X509_STORE_add_cert` (que incrementa su contador de referencias),
            // tras lo cual liberamos nuestra referencia con `X509_free`.
            let x509 = unsafe {
                openssl_sys::d2i_X509(
                    std::ptr::null_mut(),
                    &mut ptr,
                    der.len() as std::ffi::c_long,
                )
            };
            if x509.is_null() {
                continue;
            }
            let rc = unsafe {
                libgit2_sys::git_libgit2_opts(
                    libgit2_sys::GIT_OPT_ADD_SSL_X509_CERT as std::ffi::c_int,
                    x509,
                )
            };
            unsafe {
                openssl_sys::X509_free(x509);
            }
            if rc == 0 {
                cargados += 1;
            }
        }
        if cargados == 0 {
            return Err(ErrorTransporte::ErrorOperacion(
                "No se pudo cargar ningún certificado raíz TLS para Git en Android.".into(),
            ));
        }
        *listo = true;
        Ok(())
    }

    pub fn nuevo(
        url: String,
        rama: String,
        directorio: PathBuf,
        credenciales: Option<CredencialesGit>,
    ) -> Self {
        Self {
            url,
            rama: if rama.trim().is_empty() {
                "main".into()
            } else {
                rama.trim().into()
            },
            directorio,
            credenciales,
        }
    }

    fn callbacks(&self) -> RemoteCallbacks<'_> {
        let mut callbacks = RemoteCallbacks::new();
        let mut intentos = 0usize;
        callbacks.credentials(move |_, usuario, tipos| {
            if !tipos.contains(git2::CredentialType::USER_PASS_PLAINTEXT) || intentos >= 2 {
                return Err(git2::Error::from_str("Credenciales rechazadas"));
            }
            intentos += 1;
            let creds = self
                .credenciales
                .as_ref()
                .ok_or_else(|| git2::Error::from_str("No hay credenciales"))?;
            let nombre = if creds.usuario.is_empty() {
                usuario.unwrap_or("git")
            } else {
                &creds.usuario
            };
            Cred::userpass_plaintext(nombre, &creds.secreto)
        });
        callbacks
    }

    fn abrir(&self) -> Result<Repository, ErrorTransporte> {
        #[cfg(target_os = "android")]
        self.preparar_certificados()?;
        Repository::open(&self.directorio).map_err(|_| {
            ErrorTransporte::ErrorOperacion(
                "No se pudo abrir el repositorio local de sincronización.".into(),
            )
        })
    }

    fn error_red(error: git2::Error) -> ErrorTransporte {
        if error.code() == git2::ErrorCode::Auth {
            ErrorTransporte::CredencialesInvalidas
        } else {
            ErrorTransporte::DestinoInaccesible(
                "No se pudo acceder al repositorio Git; verifica la conexión y la configuración. Se reintentará."
                    .into(),
            )
        }
    }

    fn confirmar(&self, repo: &Repository, mensaje: &str) -> Result<(), ErrorTransporte> {
        let fallo = || {
            ErrorTransporte::ErrorOperacion(
                "No se pudieron confirmar los lotes locales de sincronización.".into(),
            )
        };
        let padre = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let mut indice = repo.index().map_err(|_| fallo())?;
        // Rehacer el índice del clon administrado evita publicar archivos temporales
        // o ajenos que hayan quedado preparados antes de una interrupción.
        if let Some(padre) = &padre {
            let arbol = padre.tree().map_err(|_| fallo())?;
            indice.read_tree(&arbol).map_err(|_| fallo())?;
        } else {
            indice.clear().map_err(|_| fallo())?;
        }
        for lote in listar_lotes_en_carpeta(&self.directorio.join("dispositivos"))? {
            let ruta = Path::new("dispositivos")
                .join(lote.dispositivo_id)
                .join(lote.nombre_archivo);
            indice.add_path(&ruta).map_err(|_| fallo())?;
        }
        indice.write().map_err(|_| fallo())?;
        let arbol_id = indice.write_tree().map_err(|_| fallo())?;
        let arbol = repo.find_tree(arbol_id).map_err(|_| fallo())?;
        if padre.as_ref().is_some_and(|p| p.tree_id() == arbol_id) {
            return Ok(());
        }
        let firma = git2::Signature::now("Cuentas Claras", "sync@cuentas-claras.local")
            .map_err(|_| fallo())?;
        let padres: Vec<&git2::Commit<'_>> = padre.iter().collect();
        repo.commit(Some("HEAD"), &firma, &firma, mensaje, &arbol, &padres)
            .map_err(|_| fallo())?;
        Ok(())
    }

    fn traer(&self, repo: &Repository) -> Result<(), ErrorTransporte> {
        let mut remoto = repo.find_remote("origin").map_err(Self::error_red)?;
        let mut opciones = FetchOptions::new();
        opciones.remote_callbacks(self.callbacks());
        let refspec = format!(
            "+refs/heads/{}:refs/remotes/origin/{}",
            self.rama, self.rama
        );
        remoto
            .fetch(&[&refspec], Some(&mut opciones), None)
            .map_err(Self::error_red)?;
        let ref_remota = match repo.find_reference(&format!("refs/remotes/origin/{}", self.rama)) {
            Ok(referencia) => referencia,
            Err(error) if error.code() == git2::ErrorCode::NotFound => return Ok(()),
            Err(error) => return Err(Self::error_red(error)),
        };
        let remoto = ref_remota.peel_to_commit().map_err(Self::error_red)?;
        let ref_local = format!("refs/heads/{}", self.rama);
        let local = match repo.head() {
            Ok(head) => match head.peel_to_commit() {
                Ok(commit) => commit,
                Err(error) if error.code() == git2::ErrorCode::UnbornBranch => {
                    repo.checkout_tree(remoto.as_object(), None)
                        .map_err(Self::error_red)?;
                    repo.reference(&ref_local, remoto.id(), true, "Sincronizar lotes")
                        .map_err(Self::error_red)?;
                    repo.set_head(&ref_local).map_err(Self::error_red)?;
                    return Ok(());
                }
                Err(error) => return Err(Self::error_red(error)),
            },
            Err(error) if error.code() == git2::ErrorCode::UnbornBranch => {
                repo.checkout_tree(remoto.as_object(), None)
                    .map_err(Self::error_red)?;
                repo.reference(&ref_local, remoto.id(), true, "Sincronizar lotes")
                    .map_err(Self::error_red)?;
                repo.set_head(&ref_local).map_err(Self::error_red)?;
                return Ok(());
            }
            Err(error) => return Err(Self::error_red(error)),
        };
        if local.id() == remoto.id()
            || repo
                .graph_descendant_of(local.id(), remoto.id())
                .map_err(Self::error_red)?
        {
            return Ok(());
        }
        if repo
            .graph_descendant_of(remoto.id(), local.id())
            .map_err(Self::error_red)?
        {
            repo.checkout_tree(remoto.as_object(), None)
                .map_err(Self::error_red)?;
            repo.reference(&ref_local, remoto.id(), true, "Sincronizar lotes")
                .map_err(Self::error_red)?;
            repo.set_head(&ref_local).map_err(Self::error_red)?;
            return Ok(());
        }
        let mut indice = repo
            .merge_commits(&local, &remoto, None)
            .map_err(Self::error_red)?;
        if indice.has_conflicts() {
            return Err(ErrorTransporte::ErrorOperacion(
                "El repositorio contiene cambios incompatibles; no se modificaron los lotes."
                    .into(),
            ));
        }
        let arbol_id = indice.write_tree_to(repo).map_err(Self::error_red)?;
        let arbol = repo.find_tree(arbol_id).map_err(Self::error_red)?;
        let firma = git2::Signature::now("Cuentas Claras", "sync@cuentas-claras.local")
            .map_err(Self::error_red)?;
        let commit_id = repo
            .commit(
                None,
                &firma,
                &firma,
                "Integrar lotes de sincronización",
                &arbol,
                &[&local, &remoto],
            )
            .map_err(Self::error_red)?;
        let commit = repo.find_commit(commit_id).map_err(Self::error_red)?;
        repo.checkout_tree(commit.as_object(), None)
            .map_err(Self::error_red)?;
        repo.reference(&ref_local, commit_id, true, "Integrar lotes")
            .map_err(Self::error_red)?;
        repo.set_head(&ref_local).map_err(Self::error_red)?;
        Ok(())
    }
}

impl TransporteSincronizacion for TransporteGitNativo {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        #[cfg(target_os = "android")]
        self.preparar_certificados()?;
        if !cfg!(test) {
            let url = reqwest::Url::parse(&self.url).map_err(|_| {
                ErrorTransporte::ErrorOperacion("Indica una URL Git HTTPS válida.".into())
            })?;
            if url.scheme() != "https"
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
            {
                return Err(ErrorTransporte::ErrorOperacion(
                    "Indica una URL Git HTTPS sin credenciales ni parámetros.".into(),
                ));
            }
        }
        if !self.directorio.join(".git").exists() {
            if self.directorio.exists() {
                return Err(ErrorTransporte::ErrorOperacion(
                    "La carpeta local ya existe y no es un repositorio Git.".into(),
                ));
            }
            let padre = self.directorio.parent().ok_or_else(|| {
                ErrorTransporte::ErrorOperacion(
                    "No se pudo determinar el directorio de sincronización.".into(),
                )
            })?;
            std::fs::create_dir_all(padre).map_err(|_| {
                ErrorTransporte::DestinoInaccesible(
                    "No se pudo preparar el directorio local.".into(),
                )
            })?;
            let temporal = padre.join(format!(".clon-sincronizacion-{}", uuid::Uuid::new_v4()));
            let resultado = (|| {
                let mut fetch = FetchOptions::new();
                fetch.remote_callbacks(self.callbacks());
                let mut builder = git2::build::RepoBuilder::new();
                builder.fetch_options(fetch);
                let repo = builder
                    .clone(&self.url, &temporal)
                    .map_err(Self::error_red)?;
                let local = format!("refs/heads/{}", self.rama);
                let referencia_remota = format!("refs/remotes/origin/{}", self.rama);
                if let Ok(remota) = repo.find_reference(&referencia_remota) {
                    let commit = remota.peel_to_commit().map_err(Self::error_red)?;
                    repo.checkout_tree(commit.as_object(), None)
                        .map_err(Self::error_red)?;
                    repo.reference(&local, commit.id(), true, "Seleccionar rama")
                        .map_err(Self::error_red)?;
                    repo.set_head(&local).map_err(Self::error_red)?;
                } else if repo.is_empty().map_err(Self::error_red)? {
                    repo.set_head(&local).map_err(Self::error_red)?;
                } else {
                    return Err(ErrorTransporte::ErrorOperacion(
                        "No existe la rama configurada en el repositorio remoto.".into(),
                    ));
                }
                drop(repo);
                std::fs::rename(&temporal, &self.directorio).map_err(|_| {
                    ErrorTransporte::DestinoInaccesible(
                        "No se pudo finalizar el repositorio local; se reintentará.".into(),
                    )
                })?;
                Ok(())
            })();
            if resultado.is_err() {
                let _ = std::fs::remove_dir_all(&temporal);
            }
            resultado?;
        } else {
            let repo = self.abrir()?;
            self.confirmar(&repo, "Recuperar lotes de sincronización")?;
            self.traer(&repo)?;
        }
        std::fs::create_dir_all(self.directorio.join("dispositivos")).map_err(|_| {
            ErrorTransporte::DestinoInaccesible(
                "No se pudo preparar el directorio local de sincronización.".into(),
            )
        })?;
        Ok(())
    }
    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        listar_lotes_en_carpeta(&self.directorio.join("dispositivos"))
    }
    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
        validar_segmento_seguro(&lote.dispositivo_id)?;
        validar_segmento_seguro(&lote.nombre_archivo)?;
        std::fs::read(
            self.directorio
                .join("dispositivos")
                .join(&lote.dispositivo_id)
                .join(&lote.nombre_archivo),
        )
        .map_err(|_| {
            ErrorTransporte::DestinoInaccesible("No se pudo leer el lote del repositorio.".into())
        })
    }
    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        escribir_lote_atomico_en_carpeta(
            &self.directorio.join("dispositivos"),
            dispositivo_id,
            nombre_archivo,
            contenido,
        )
    }
    fn publicar(&mut self, mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        let repo = self.abrir()?;
        self.confirmar(&repo, mensaje)?;
        let mut remoto = repo.find_remote("origin").map_err(Self::error_red)?;
        let mut callbacks = self.callbacks();
        let mut rechazado = false;
        callbacks.push_update_reference(|_, estado| {
            if estado.is_some() {
                rechazado = true;
            }
            Ok(())
        });
        let mut opciones = PushOptions::new();
        opciones.remote_callbacks(callbacks);
        let refspec = format!("refs/heads/{0}:refs/heads/{0}", self.rama);
        let resultado = remoto.push(&[&refspec], Some(&mut opciones));
        drop(opciones);
        if rechazado {
            return Ok(ResultadoPublicacion::RemotoActualizado);
        }
        match resultado {
            Ok(()) => Ok(ResultadoPublicacion::Publicado),
            Err(error)
                if matches!(
                    error.code(),
                    git2::ErrorCode::NotFastForward | git2::ErrorCode::Modified
                ) =>
            {
                Ok(ResultadoPublicacion::RemotoActualizado)
            }
            Err(error) => Err(Self::error_red(error)),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    #[ignore = "requiere acceso HTTPS a GitHub"]
    fn consulta_repositorio_publico_por_https_con_validacion_tls() {
        let ruta = std::env::temp_dir().join(format!("cc-git-https-{}", uuid::Uuid::new_v4()));
        let repo = Repository::init(&ruta).unwrap();
        let mut remoto = repo
            .remote_anonymous("https://github.com/CI3715/Grupo6-CompuPapis.git")
            .unwrap();
        remoto.connect(git2::Direction::Fetch).unwrap();
        assert!(!remoto.list().unwrap().is_empty());
        remoto.disconnect().unwrap();
        drop(remoto);
        drop(repo);
        std::fs::remove_dir_all(ruta).unwrap();
    }
}
