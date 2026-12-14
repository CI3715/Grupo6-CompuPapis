//! Adaptadores de reloj UTC y generación de identificadores UUID v4.

use crate::tasas_monedas;

/// Obtiene la fecha y hora UTC del sistema.
pub(crate) struct RelojSistema;

impl tasas_monedas::Reloj for RelojSistema {
    fn ahora(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }
}

/// Adaptador real que genera identificadores únicos UUID v4.
pub(crate) struct GeneradorUuid;

impl tasas_monedas::GeneradorId for GeneradorUuid {
    fn nuevo_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}
