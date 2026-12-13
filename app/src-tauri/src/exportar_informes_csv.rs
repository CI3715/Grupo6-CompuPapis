use crate::{AppState, domain::ErrorDominio};
use cuentas_claras_aplicacion::exportar_informes_csv::generar_csv;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::State;

pub(crate) fn guardar_csv(ruta: &Path, texto: &str) -> Result<(), ErrorDominio> {
    // No queremos borrar un archivo que ya existe
    let mut archivo = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ruta)
    {
        Ok(a) => a,
        Err(e) => {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(ErrorDominio::nuevo(
                    "ruta",
                    "Ya existe un archivo con ese nombre.",
                ));
            }

            return Err(ErrorDominio::nuevo(
                "ruta",
                "No se pudo crear el archivo en esa ruta.",
            ));
        }
    };

    let fallo = archivo.write_all(texto.as_bytes()).is_err() || archivo.sync_all().is_err();

    drop(archivo);

    // Si no se guardo bien intentamos borrar el archivo incompleto
    if fallo {
        let _ = std::fs::remove_file(ruta);
        return Err(ErrorDominio::nuevo(
            "ruta",
            "No se pudo guardar el informe.",
        ));
    }

    Ok(())
}

pub(crate) fn destino_csv(
    carpeta: &Path,
    ruta: Option<&str>,
    nombre: &str,
) -> Result<PathBuf, ErrorDominio> {
    let ruta = ruta.unwrap_or("").trim();

    // Si no nos dan una ruta usamos la carpeta de informes
    let destino = if ruta.is_empty() {
        if std::fs::create_dir_all(carpeta).is_err() {
            return Err(ErrorDominio::nuevo(
                "ruta",
                "No se pudo crear la carpeta de informes.",
            ));
        }

        carpeta.join(nombre)
    } else {
        PathBuf::from(ruta)
    };

    let mut ext = "";

    if let Some(e) = destino.extension() {
        ext = e.to_str().unwrap_or("");
    }

    // Vemos si la ruta esta completa y si termina en csv
    if !destino.is_absolute() || !ext.eq_ignore_ascii_case("csv") {
        return Err(ErrorDominio::nuevo(
            "ruta",
            "Indica una ruta completa que termine en .csv.",
        ));
    }

    Ok(destino)
}

#[tauri::command]
pub async fn exportar_informe_csv(
    state: State<'_, AppState>,
    tipo: String,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
    ruta: Option<String>,
) -> Result<String, ErrorDominio> {
    let repo = match state.repo.lock() {
        Ok(r) => r.clone(),
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "Error de acceso al almacenamiento.",
            ));
        }
    };

    let carpeta = repo.directorio_libro().join("informes");

    // Hacemos esto aparte para no dejar pegada la interfaz
    tokio::task::spawn_blocking(move || {
        let hoy = chrono::Local::now().date_naive();

        let csv = generar_csv(&repo, &tipo, &desde, &hasta, cuenta_id.as_deref(), hoy)?;

        let nombre = format!("{}-{}-{}.csv", tipo, hoy, uuid::Uuid::new_v4());

        let destino = destino_csv(&carpeta, ruta.as_deref(), &nombre)?;
        guardar_csv(&destino, &csv)?;

        Ok(destino.to_string_lossy().to_string())
    })
    .await
    .map_err(|_| ErrorDominio::nuevo("general", "No se pudo exportar el informe."))?
}
