//! Adaptador de transporte en memoria para pruebas deterministas de sincronización.

use super::{
    ErrorTransporte, ReferenciaLote, ResultadoPublicacion, TransporteSincronizacion,
    validar_segmento_seguro,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct EstadoMemoriaCompartida {
    /// dispositivo_id -> (nombre_archivo -> contenido cifrado)
    lotes: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    inaccesible: bool,
    credenciales_invalidas: bool,
    simular_remoto_actualizado_veces: usize,
}

#[derive(Clone, Default)]
pub struct TransporteMemoria {
    estado: Arc<Mutex<EstadoMemoriaCompartida>>,
}

impl TransporteMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn establecer_inaccesible(&self, valor: bool) {
        if let Ok(mut e) = self.estado.lock() {
            e.inaccesible = valor;
        }
    }

    pub fn establecer_credenciales_invalidas(&self, valor: bool) {
        if let Ok(mut e) = self.estado.lock() {
            e.credenciales_invalidas = valor;
        }
    }

    pub fn simular_conflicto_remoto(&self, veces: usize) {
        if let Ok(mut e) = self.estado.lock() {
            e.simular_remoto_actualizado_veces = veces;
        }
    }

    pub fn total_lotes(&self) -> usize {
        self.estado
            .lock()
            .map(|e| e.lotes.values().map(BTreeMap::len).sum())
            .unwrap_or(0)
    }

    pub fn todos_los_bytes(&self) -> Vec<Vec<u8>> {
        self.estado
            .lock()
            .map(|e| e.lotes.values().flat_map(|m| m.values().cloned()).collect())
            .unwrap_or_default()
    }
}

impl TransporteSincronizacion for TransporteMemoria {
    fn preparar(&mut self) -> Result<(), ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.credenciales_invalidas {
            return Err(ErrorTransporte::CredencialesInvalidas);
        }
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        Ok(())
    }

    fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        let mut salida = Vec::new();
        for (disp, archivos) in &e.lotes {
            for nombre in archivos.keys() {
                salida.push(ReferenciaLote {
                    dispositivo_id: disp.clone(),
                    nombre_archivo: nombre.clone(),
                });
            }
        }
        Ok(salida)
    }

    fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
        let e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        e.lotes
            .get(&lote.dispositivo_id)
            .and_then(|m| m.get(&lote.nombre_archivo))
            .cloned()
            .ok_or_else(|| {
                ErrorTransporte::ErrorOperacion("No se encontró el lote solicitado.".into())
            })
    }

    fn escribir_lote(
        &mut self,
        dispositivo_id: &str,
        nombre_archivo: &str,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporte> {
        validar_segmento_seguro(dispositivo_id)?;
        validar_segmento_seguro(nombre_archivo)?;
        let mut e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        let carpeta = e.lotes.entry(dispositivo_id.to_string()).or_default();
        if carpeta.contains_key(nombre_archivo) {
            return Err(ErrorTransporte::ErrorOperacion(
                "Los archivos de lote son inmutables y no pueden sobrescribirse.".into(),
            ));
        }
        carpeta.insert(nombre_archivo.to_string(), contenido.to_vec());
        Ok(())
    }

    fn publicar(&mut self, _mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
        let mut e = self
            .estado
            .lock()
            .map_err(|_| ErrorTransporte::ErrorOperacion("Error interno de memoria.".into()))?;
        if e.credenciales_invalidas {
            return Err(ErrorTransporte::CredencialesInvalidas);
        }
        if e.inaccesible {
            return Err(ErrorTransporte::DestinoInaccesible(
                "No se pudo llegar al repositorio o a la carpeta; se reintentará.".into(),
            ));
        }
        if e.simular_remoto_actualizado_veces > 0 {
            e.simular_remoto_actualizado_veces -= 1;
            return Ok(ResultadoPublicacion::RemotoActualizado);
        }
        Ok(ResultadoPublicacion::Publicado)
    }
}
