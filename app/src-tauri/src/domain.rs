//! Compatibilidad de rutas para el dominio independiente.
pub use cuentas_claras_dominio::*;

#[cfg(test)]
#[path = "domain/tests.rs"]
mod tests;
