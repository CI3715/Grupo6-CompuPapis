use crate::autenticacion::ErrorAuth;
use crate::domain::{ErrorDominio, GeneradorId};
use crate::exportar_informes_csv::{destino_csv, guardar_csv};
use crate::GeneradorUuid;
use cuentas_claras_aplicacion::exportar_resumen_grupo::{
    ArchivoResumenGrupo, exportar_resumen_grupo,
};
use serde_json::{Value, json};
use std::path::PathBuf;

struct ArchivoGrupo {
    ruta: PathBuf,
}

impl ArchivoResumenGrupo for ArchivoGrupo {
    fn guardar(&self, texto: &str) -> Result<(), ErrorDominio> {
        guardar_csv(&self.ruta, texto)
    }
}

pub(crate) async fn guardar_resumen_grupo(
    datos: Value,
    grupo_id: String,
    ruta: Option<String>,
    carpeta: PathBuf,
) -> Result<Value, ErrorAuth> {

    // Hacemos el guardado aparte para no dejar pegada la interfaz
    let resultado = tokio::task::spawn_blocking(move || -> Result<String, ErrorDominio> {

        // Usamos el id del grupo para saber a cual pertenece el archivo
        let nombre = format!("grupo-{}-{}.csv", grupo_id, GeneradorUuid.nuevo_id());

        let destino = destino_csv(&carpeta, ruta.as_deref(), &nombre)?;

        let archivo = ArchivoGrupo {
            ruta: destino.clone(),
        };

        // Mandamos los datos que recibimos del servidor al exportador
        exportar_resumen_grupo(&grupo_id, datos, &archivo)?;

        Ok(destino.to_string_lossy().to_string())
    })
    .await
    .map_err(|_| ErrorAuth::general("No se pudo exportar el grupo."))?;

    // Pasamos el error al mismo formato que usamos en la parte social
    let ruta = resultado.map_err(|e| ErrorAuth {
        campo: e.campo,
        mensaje: e.mensaje,
    })?;

    Ok(json!({ "ruta": ruta }))
}

#[cfg(test)]
#[path = "../../crates/aplicacion/src/contrato_archivo_csv.rs"]
mod contrato;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrato_archivo_en_disco() {
        let ruta = std::env::temp_dir().join(
            format!("grupo-prueba-{}.csv", GeneradorUuid.nuevo_id()),
        );

        let archivo = ArchivoGrupo {
            ruta: ruta.clone(),
        };

        contrato::comprobar_archivo(&archivo, || {
            std::fs::read_to_string(&ruta).unwrap()
        });

        std::fs::remove_file(ruta).unwrap();
    }
}