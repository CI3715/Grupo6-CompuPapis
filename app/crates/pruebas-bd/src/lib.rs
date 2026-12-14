#[cfg(test)]
mod domain {
    pub use cuentas_claras_dominio::*;
}

// Usamos los mismos adaptadores que usa la aplicacion
#[cfg(test)]
#[path = "../../../src-tauri/src/infraestructura/sqlite/mod.rs"]
pub mod sqlite_repo;

#[cfg(test)]
#[path = "../../../src-tauri/src/infraestructura/respaldo/mod.rs"]
pub mod respaldo;

#[cfg(test)]
#[path = "../../../src-tauri/src/infraestructura/sincronizacion/personal/mod.rs"]
pub mod sincronizacion_personal;

#[cfg(test)]
struct RelojSistema;

#[cfg(test)]
impl domain::Reloj for RelojSistema {
    fn ahora(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }
}

#[cfg(test)]
struct GeneradorUuid;

#[cfg(test)]
impl domain::GeneradorId for GeneradorUuid {
    fn nuevo_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

#[cfg(test)]
#[path = "../../../src-tauri/src/pruebas/cuentas_y_movimientos/pruebas_bd9.rs"]
mod pruebas_bd9;

#[cfg(test)]
#[path = "../../../src-tauri/src/pruebas/cuentas_y_movimientos/pruebas_bd10.rs"]
mod pruebas_bd10;
