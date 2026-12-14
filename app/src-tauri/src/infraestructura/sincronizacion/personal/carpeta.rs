//! Adaptador de transporte por carpeta compartida (Syncthing, Dropbox, Google Drive).

use super::{
    EXTENSION_LOTE, ErrorTransporte, ReferenciaLote, ResultadoPublicacion,
    TransporteSincronizacion, validar_segmento_seguro,
};
use crate::respaldo::escribir_archivo_atomico;
use std::path::{Path, PathBuf};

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

pub(super) fn listar_lotes_en_carpeta(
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

pub(super) fn escribir_lote_atomico_en_carpeta(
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
