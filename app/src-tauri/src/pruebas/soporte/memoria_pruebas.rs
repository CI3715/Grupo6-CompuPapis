//! Adaptador en memoria para pruebas del núcleo local.
use crate::domain::{EventoLibro, GeneradorIdDominio, RelojDominio, RepositorioEventos};

#[derive(Default)]
pub struct RepositorioEnMemoria {
    eventos: Vec<EventoLibro>,
}

impl RelojDominio for RepositorioEnMemoria {
    fn ahora(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }
}
impl GeneradorIdDominio for RepositorioEnMemoria {
    fn nuevo_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}
impl RepositorioEventos for RepositorioEnMemoria {
    fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
        if let Some(existente) = self.eventos.iter().find(|e| e.id == evento.id) {
            if existente != evento {
                return Err("El identificador ya pertenece a otro evento.".into());
            }
        } else {
            self.eventos.push(evento.clone());
        }
        Ok(())
    }
    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
        Ok(self.eventos.clone())
    }
}
