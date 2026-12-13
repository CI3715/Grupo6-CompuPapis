use super::{RepositorioSqlite, TABLAS_POR_USUARIO};
use crate::domain::RepositorioEventos;
use std::path::{Path, PathBuf};

fn ruta_libro(dir: &Path, usuario: &str) -> PathBuf {
    dir.join("libros")
        .join(usuario)
        .join("cuentas_claras.sqlite")
}

fn id_usuario(usuario: &str) -> Result<String, String> {
    let id = uuid::Uuid::parse_str(usuario).map_err(|_| "El usuario no es valido.".to_string())?;

    Ok(id.simple().to_string())
}

fn hay_otro_usuario(repo: &RepositorioSqlite, usuario: Option<&str>) -> Result<bool, String> {
    let conn = repo.abrir()?;
    let mut consulta = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .map_err(|e| e.to_string())?;

    let filas = consulta
        .query_map([], |fila| fila.get::<_, String>(0))
        .map_err(|e| e.to_string())?;

    // Revisamos las tablas que tenemos en el libro
    for fila in filas {
        let nombre = fila.map_err(|e| e.to_string())?;

        for tabla in TABLAS_POR_USUARIO {
            let prefijo = format!("{}_", tabla);

            if let Some(id) = nombre.strip_prefix(&prefijo)
                && let Ok(id) = uuid::Uuid::parse_str(id)
            {
                let id = id.simple().to_string();

                // Vemos si la tabla es de otro usuario
                if usuario != Some(id.as_str()) {
                    return Ok(true);
                }
            }
        }
    }

    Ok(false)
}

fn hay_datos_sociales_anteriores(repo: &RepositorioSqlite) -> Result<bool, String> {
    let conn = repo.abrir()?;

    // Vemos las tablas que se usaban antes de separar los usuarios
    for tabla in TABLAS_POR_USUARIO {
        let sql = format!("SELECT COUNT(*) FROM {}", tabla);
        let cant: i64 = conn
            .query_row(&sql, [], |fila| fila.get(0))
            .map_err(|e| e.to_string())?;

        // Con que una tenga datos ya sabemos que el libro no esta vacio
        if cant > 0 {
            return Ok(true);
        }
    }

    Ok(false)
}

impl RepositorioSqlite {
    pub fn directorio_libro(&self) -> PathBuf {
        self.ruta_db
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf()
    }

    pub fn usuario_libro(&self) -> Option<&str> {
        self.usuario.as_deref()
    }

    pub fn abrir_libro_usuario(
        dir: &Path,
        usuario: &str,
        usar_anterior: bool,
    ) -> Result<Self, String> {
        let usuario = id_usuario(usuario)?;
        let base = Self::inicializar(dir.join("cuentas_claras.sqlite"))?;
        let propietario = base.obtener_config_local("libro_propietario")?;
        let ruta = ruta_libro(dir, &usuario);

        // Si este usuario ya tenia asociado el libro viejo lo seguimos usando
        if propietario.as_deref() == Some(usuario.as_str()) {
            let repo = base.para_usuario(&usuario)?;
            base.guardar_config_local("libro_activo", &usuario)?;

            return Ok(repo);
        }

        if usar_anterior {
            if propietario.is_some() {
                return Err("El libro anterior ya pertenece a otro usuario.".into());
            }

            if ruta.exists() {
                return Err("Ya tienes otro libro guardado. No se va a reemplazar.".into());
            }

            if hay_otro_usuario(&base, Some(&usuario))? {
                return Err("El libro anterior tiene datos de otros usuarios. No se puede asociar directamente.".into());
            }

            // Vemos si podemos leer los eventos del libro viejo
            let eventos = base.obtener_eventos()?;
            crate::domain::validar_proyeccion_eventos(&eventos).map_err(|e| e.mensaje)?;

            // Asociamos los datos que aun no tienen usuario
            if hay_datos_sociales_anteriores(&base)? {
                base.vincular_datos_anteriores(&usuario)?;
            }

            let repo = base.para_usuario(&usuario)?;

            // Guardamos a quien pertenece el archivo, sin borrar sus eventos
            base.guardar_config_local("libro_propietario", &usuario)?;
            base.guardar_config_local("libro_activo", &usuario)?;

            return Ok(repo);
        }

        // Si es otro usuario abrimos su propia bd
        let existe = ruta.exists();
        let libro = Self::inicializar(ruta)?;

        if existe {
            let anterior = libro.obtener_config_local("libro_propietario")?;

            if anterior.as_deref() != Some(usuario.as_str()) {
                return Err("No se pudo comprobar a quien pertenece el libro.".into());
            }
        } else {
            libro.guardar_config_local("libro_propietario", &usuario)?;
        }

        let repo = libro.para_usuario(&usuario)?;
        base.guardar_config_local("libro_activo", &usuario)?;

        Ok(repo)
    }

    pub fn abrir_libro_sin_sesion(dir: &Path) -> Result<Self, String> {
        let base = Self::inicializar(dir.join("cuentas_claras.sqlite"))?;

        // Si el libro viejo tiene datos de usuarios no lo abrimos sin sesion
        let ruta = ruta_libro(dir, "sin-sesion");

        let repo = if ruta.exists()
            || base.obtener_config_local("libro_propietario")?.is_some()
            || hay_otro_usuario(&base, None)?
            || hay_datos_sociales_anteriores(&base)?
        {
            Self::inicializar(ruta)?
        } else {
            base.clone()
        };

        base.eliminar_config_local("libro_activo")?;

        Ok(repo)
    }

    pub fn abrir_libro_activo(dir: &Path) -> Result<Self, String> {
        let base = Self::inicializar(dir.join("cuentas_claras.sqlite"))?;

        // Al volver a abrir la app recuperamos el ultimo libro
        if let Some(usuario) = base.obtener_config_local("libro_activo")? {
            let usuario = id_usuario(&usuario)?;
            let propietario = base.obtener_config_local("libro_propietario")?;

            if propietario.as_deref() != Some(usuario.as_str())
                && !ruta_libro(dir, &usuario).exists()
            {
                return Err("No se encontro el archivo del libro anterior.".into());
            }

            return Self::abrir_libro_usuario(dir, &usuario, false);
        }

        Self::abrir_libro_sin_sesion(dir)
    }
}
