use super::{RepositorioSqlite, leer_eventos_categorias};
use crate::domain::ErrorDominio;
use cuentas_claras_aplicacion::sugerencias::{DatosSugerencias, RepositorioSugerencias};
use rusqlite::Connection;
use std::sync::Arc;

pub(super) struct CacheSugerencias {
    conexion: Connection,
    datos: Option<(i64, Arc<DatosSugerencias>)>,
}

impl RepositorioSugerencias for RepositorioSqlite {
    fn datos_sugerencias(&self) -> Result<Arc<DatosSugerencias>, ErrorDominio> {
        let error_lectura = || {
            ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudo consultar el historial local de gastos.",
            )
        };
        let mut cache = self.cache_sugerencias.lock().map_err(|_| error_lectura())?;
        let cache = match cache.as_mut() {
            Some(cache) => cache,
            None => {
                let conexion = self.abrir().map_err(|_| error_lectura())?;
                // El mapeo es opcional. SQLite usa lecturas normales si no lo soporta.
                let _ = conexion.pragma_update(None, "mmap_size", 64 * 1024 * 1024);
                cache.insert(CacheSugerencias {
                    conexion,
                    datos: None,
                })
            }
        };

        // SQLite compara data_version en la misma conexión. Los escritores del
        // libro usan otras conexiones, incluidas las de importación y sincronización.
        let version: i64 = cache
            .conexion
            .pragma_query_value(None, "data_version", |fila| fila.get(0))
            .map_err(|_| error_lectura())?;
        if let Some((version_cache, datos)) = &cache.datos
            && *version_cache == version
        {
            return Ok(Arc::clone(datos));
        }

        // Una sola sentencia lee una versión coherente del catálogo y el historial.
        // Si hay una escritura concurrente, la próxima consulta vuelve a validar.
        let eventos = leer_eventos_categorias(&cache.conexion).map_err(|_| error_lectura())?;
        let datos = Arc::new(DatosSugerencias::desde_eventos(&eventos)?);
        cache.datos = Some((version, Arc::clone(&datos)));
        Ok(datos)
    }
}
