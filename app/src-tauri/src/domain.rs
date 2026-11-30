//! Compatibilidad de rutas para el dominio independiente.
#[cfg(test)]
pub use crate::memoria_pruebas::RepositorioEnMemoria;
pub use cuentas_claras_dominio::*;

#[cfg(test)]
#[path = "domain/tests.rs"]
mod tests;
