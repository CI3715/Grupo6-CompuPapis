//! Adaptador de salida para copias de seguridad cifradas y en texto claro.

pub(crate) mod cifrado;

pub use cifrado::{
    CifradorArgon2AesGcm, CifradorMemoria, cifrar, cifrar_con_parametros, descifrar,
};
pub use cuentas_claras_aplicacion::respaldo::*;

use crate::domain::{ErrorDominio, RepositorioEventos, ResultadoFusion};
use crate::sqlite_repo::RepositorioSqlite;
use std::path::Path;

/// Exporta eventos a bytes usando el puerto de cifrado y el reloj del sistema.
pub fn exportar_bytes_con_cifrador(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    cifrador: &dyn CifradorRespaldo,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    exportar_bytes_con_cifrador_y_reloj(
        repo,
        cifrado,
        frase,
        confirmacion,
        cifrador,
        &crate::RelojSistema,
    )
}

/// Exporta eventos a bytes delegando el cifrado al adaptador real.
pub fn exportar_bytes(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    params_kdf: ParametrosKdf,
) -> Result<(Vec<u8>, usize, String), ErrorDominio> {
    let adaptador = CifradorArgon2AesGcm::con_parametros(params_kdf);
    exportar_bytes_con_cifrador(repo, cifrado, frase, confirmacion, &adaptador)
}

/// Exporta eventos a bytes y adjunta la advertencia del modo elegido.
pub fn exportar_bytes_con_advertencia(
    repo: &impl RepositorioEventos,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
    params_kdf: ParametrosKdf,
) -> Result<ExportacionBytes, ErrorDominio> {
    let (bytes, cantidad_eventos, fecha_exportacion) =
        exportar_bytes(repo, cifrado, frase, confirmacion, params_kdf)?;
    Ok(ExportacionBytes {
        bytes,
        cantidad_eventos,
        fecha_exportacion,
        advertencia: advertencia_exportacion(cifrado).to_string(),
    })
}

/// Valida, descifra e importa eventos delegando al adaptador real.
pub fn importar_bytes(
    repo: &mut RepositorioSqlite,
    contenido: &[u8],
    frase: Option<&str>,
) -> Result<ResultadoFusion, ErrorDominio> {
    let adaptador = CifradorArgon2AesGcm::estandar();
    importar_bytes_con_cifrador(repo, contenido, frase, &adaptador)
}

/// Escribe un archivo de forma atómica (temporal + rename) para evitar archivos a medio escribir.
pub fn escribir_archivo_atomico(ruta: &Path, contenido: &[u8]) -> Result<(), ErrorDominio> {
    if let Some(padre) = ruta.parent()
        && !padre.as_os_str().is_empty()
    {
        std::fs::create_dir_all(padre).map_err(|_| {
            ErrorDominio::nuevo(
                "ruta",
                "No se pudo crear la carpeta de destino para el archivo.",
            )
        })?;
    }
    let nombre = ruta
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("respaldo");
    let temporal = ruta.with_file_name(format!(".{nombre}.tmp-{}", uuid::Uuid::new_v4()));
    if std::fs::write(&temporal, contenido).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(ErrorDominio::nuevo(
            "ruta",
            "No se pudo escribir el archivo en la ruta indicada.",
        ));
    }
    if std::fs::rename(&temporal, ruta).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(ErrorDominio::nuevo(
            "ruta",
            "No se pudo guardar el archivo en la ruta indicada.",
        ));
    }
    Ok(())
}

/// Exporta el libro completo a un archivo en disco devolviendo su advertencia.
pub fn exportar_a_archivo(
    repo: &impl RepositorioEventos,
    ruta: &Path,
    cifrado: bool,
    frase: Option<&str>,
    confirmacion: Option<&str>,
) -> Result<ResumenExportacion, ErrorDominio> {
    let resultado = exportar_bytes_con_advertencia(
        repo,
        cifrado,
        frase,
        confirmacion,
        ParametrosKdf::estandar(),
    )?;
    escribir_archivo_atomico(ruta, &resultado.bytes)?;
    Ok(ResumenExportacion {
        ruta: ruta.to_string_lossy().to_string(),
        cantidad_eventos: resultado.cantidad_eventos,
        cifrado,
        fecha_exportacion: resultado.fecha_exportacion,
        advertencia: resultado.advertencia,
    })
}

/// Importa un respaldo desde un archivo en disco, aplicando todos los eventos válidos en una sola transacción.
pub fn importar_desde_archivo(
    repo: &mut RepositorioSqlite,
    ruta: &Path,
    frase: Option<&str>,
) -> Result<ResultadoFusion, ErrorDominio> {
    let bytes = std::fs::read(ruta).map_err(|_| {
        ErrorDominio::nuevo(
            "ruta",
            "No se pudo abrir el archivo de copia de seguridad indicado.",
        )
    })?;
    importar_bytes(repo, &bytes, frase)
}
