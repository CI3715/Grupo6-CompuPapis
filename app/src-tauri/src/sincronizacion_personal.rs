//! sincronizacion_personal.rs: Adaptadores concretos (keyring del SO, TransporteCarpeta,
//! TransporteGit, TransporteMemoria) y wrappers con RelojSistema y GeneradorUuid.
//! Los contratos y casos de uso viven en cuentas_claras_aplicacion::sincronizacion_personal.

pub use cuentas_claras_aplicacion::sincronizacion_personal::*;

use crate::domain::ErrorDominio;
use crate::respaldo::{
    CifradorArgon2AesGcm, CifradorRespaldo, ParametrosKdf, escribir_archivo_atomico,
};
use crate::sqlite_repo::RepositorioSqlite;
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "android", test))]
pub(crate) mod git_nativo;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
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

// =========================================================
// PUERTO TransporteSincronizacion (RNF-14, RNF-15)
// =========================================================

pub use cuentas_claras_aplicacion::transporte_sincronizacion::{
    ErrorTransporte, ReferenciaLote, ResultadoPublicacion, TransporteSincronizacion,
};

fn validar_segmento_seguro(segmento: &str) -> Result<(), ErrorTransporte> {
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
// ADAPTADOR 1: TRANSPORTE EN MEMORIA (PRUEBAS)
// =========================================================

#[derive(Default)]
struct EstadoMemoriaCompartida {
    /// dispositivo_id -> (nombre_archivo -> contenido cifrado)
    lotes: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    inaccesible: bool,
    credenciales_invalidas: bool,
    simular_remoto_actualizado_veces: usize,
}

#[derive(Clone, Default)]
pub struct TransporteMemoria {
    estado: Arc<Mutex<EstadoMemoriaCompartida>>,
}

impl TransporteMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn establecer_inaccesible(&self, valor: bool) {
        if let Ok(mut e) = self.estado.lock() {
            e.inaccesible = valor;
        }
    }

    pub fn establecer_credenciales_invalidas(&self, valor: bool) {
        if let Ok(mut e) = self.estado.lock() {
            e.credenciales_invalidas = valor;
        }
    }

    pub fn simular_conflicto_remoto(&self, veces: usize) {
        if let Ok(mut e) = self.estado.lock() {
            e.simular_remoto_actualizado_veces = veces;
        }
    }

    pub fn total_lotes(&self) -> usize {
        self.estado
            .lock()
            .map(|e| e.lotes.values().map(BTreeMap::len).sum())
            .unwrap_or(0)
    }

    pub fn todos_los_bytes(&self) -> Vec<Vec<u8>> {
        self.estado
            .lock()
            .map(|e| e.lotes.values().flat_map(|m| m.values().cloned()).collect())
            .unwrap_or_default()
    }
}

impl TransporteSincronizacion for TransporteMemoria {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.credenciales_invalidas {
            return Err(ErrorTransporte::CredencialesInvalidas);
        }
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        Ok(())
    }

    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        let mut salida = Vec::new();
        for (disp, archivos) in &e.lotes {
            for nombre in archivos.keys() {
                salida.push(ReferenciaLote {
                    dispositivo_id: disp.clone(),
                    nombre_archivo: nombre.clone(),
                });
            }
        }
        Ok(salida)
    }

    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        e.lotes
            .get(&lote.dispositivo_id)
            .and_then(|m| m.get(&lote.nombre_archivo))
            .cloned()
            .ok_or_else(|| {
                ErrorTransporte::ErrorOperacion("No se encontró el lote solicitado.".into())
            })
    }

    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        validar_segmento_seguro(dispositivo_id)?;
        validar_segmento_seguro(nombre_archivo)?;
        let mut e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        let carpeta = e.lotes.entry(dispositivo_id.to_string()).or_default();
        if carpeta.contains_key(nombre_archivo) {
            return Err(ErrorTransporte::ErrorOperacion(
                "Los archivos de lote son inmutables y no pueden sobrescribirse.".into(),
            ));
        }
        carpeta.insert(nombre_archivo.to_string(), contenido.to_vec());
        Ok(())
    }

    fn publicar(&mut self, _mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        let mut e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.credenciales_invalidas {
            return Err(ErrorTransporte::CredencialesInvalidas);
        }
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        if e.simular_remoto_actualizado_veces > 0 {
            e.simular_remoto_actualizado_veces -= 1;
            return Ok(ResultadoPublicacion::RemotoActualizado);
        }
        Ok(ResultadoPublicacion::Publicado)
    }
}

// =========================================================
// ADAPTADOR 2: TRANSPORTE CARPETA COMPARTIDA (Syncthing, Dropbox, Drive)
// =========================================================

pub struct TransporteCarpeta {
    raiz: PathBuf,
}

impl TransporteCarpeta {
    pub fn nuevo(raiz: PathBuf) -> Self {
        Self { raiz }
    }

    fn dir_dispositivos(&self) -> PathBuf {
        self.raiz.join("dispositivos")
    }
}

fn listar_lotes_en_carpeta(
    dir_dispositivos: &Path,
) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
    if !dir_dispositivos.exists() {
        return Ok(Vec::new());
    }
    let mut salida = Vec::new();
    let entradas_disp = std::fs::read_dir(dir_dispositivos).map_err(|_| {
        ErrorTransporte::DestinoInaccesible(
            "No se pudo leer la carpeta de sincronización; se reintentará.".into(),
        )
    })?;

    for ent in entradas_disp {
        let ent = ent.map_err(|_| {
            ErrorTransporte::DestinoInaccesible(
                "No se pudo leer la carpeta de sincronización; se reintentará.".into(),
            )
        })?;
        let path_disp = ent.path();
        if !path_disp.is_dir() {
            continue;
        }
        let Some(dispositivo_id) = ent.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if dispositivo_id.starts_with('.') {
            continue;
        }

        let archivos = std::fs::read_dir(&path_disp).map_err(|_| {
            ErrorTransporte::DestinoInaccesible(
                "No se pudieron leer todos los lotes de sincronización; se reintentará.".into(),
            )
        })?;
        for arch in archivos {
            let arch = arch.map_err(|_| {
                ErrorTransporte::DestinoInaccesible(
                    "No se pudieron leer todos los lotes de sincronización; se reintentará.".into(),
                )
            })?;
            let path_arch = arch.path();
            if !path_arch.is_file() {
                continue;
            }
            let Some(nombre) = arch.file_name().to_str().map(str::to_string) else {
                continue;
            };
            // Ignora archivos temporales a medio escribir (.tmp-*) o archivos ocultos
            if nombre.starts_with('.') || !nombre.ends_with(EXTENSION_LOTE) {
                continue;
            }
            salida.push(ReferenciaLote {
                dispositivo_id: dispositivo_id.clone(),
                nombre_archivo: nombre,
            });
        }
    }

    salida.sort();
    Ok(salida)
}

fn escribir_lote_atomico_en_carpeta(
    dir_dispositivos: &Path,
    dispositivo_id: &str,
    nombre_archivo: &str,
    contenido: &[u8],
) -> Result<(), ErrorTransporte> {
    validar_segmento_seguro(dispositivo_id)?;
    validar_segmento_seguro(nombre_archivo)?;
    let carpeta_disp = dir_dispositivos.join(dispositivo_id);
    std::fs::create_dir_all(&carpeta_disp).map_err(|_| {
        ErrorTransporte::DestinoInaccesible(
            "No se pudo acceder a la carpeta de destino; se reintentará.".into(),
        )
    })?;
    let destino = carpeta_disp.join(nombre_archivo);
    if destino.exists() {
        return Err(ErrorTransporte::ErrorOperacion(
            "Los archivos de lote son inmutables y no pueden sobrescribirse.".into(),
        ));
    }
    // Escritura atómica: archivo temporal oculto + rename (Sección 2.5.2)
    escribir_archivo_atomico(&destino, contenido).map_err(|_| {
        ErrorTransporte::DestinoInaccesible(
            "No se pudo escribir el lote en la carpeta de destino; se reintentará.".into(),
        )
    })
}

impl TransporteSincronizacion for TransporteCarpeta {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        if !self.raiz.exists() || !self.raiz.is_dir() {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar a la carpeta compartida configurada; verifica que exista y sea accesible. Se reintentará."
                    .into(),
            ));
        }
        std::fs::create_dir_all(self.dir_dispositivos()).map_err(|_| {
            ErrorTransporte::DestinoInaccesible(
                "No se pudo preparar la carpeta compartida; verifica los permisos. Se reintentará."
                    .into(),
            )
        })?;
        Ok(())
    }

    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        if !self.raiz.exists() {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar a la carpeta compartida; se reintentará.".into(),
            ));
        }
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
                "No se pudo leer un lote desde la carpeta compartida; se reintentará.".into(),
            )
        })
    }

    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        if !self.raiz.exists() {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar a la carpeta compartida; se reintentará.".into(),
            ));
        }
        escribir_lote_atomico_en_carpeta(
            &self.dir_dispositivos(),
            dispositivo_id,
            nombre_archivo,
            contenido,
        )
    }

    fn publicar(&mut self, _mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        // En carpeta compartida los archivos ya fueron renombrados atómicamente;
        // el servicio externo (Syncthing, Dropbox, Drive) los propaga.
        Ok(ResultadoPublicacion::Publicado)
    }
}

// =========================================================
// ADAPTADOR 3: TRANSPORTE GIT (CLI git, credenciales efímeras via GIT_ASKPASS)
// =========================================================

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
