//! Datos que devuelve el puerto de lectura incremental.
use chrono::NaiveDate;
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoUsuario {
    pub id: Uuid,
    pub posicion: i64,
    pub tipo: String,
    pub gasto_id: Uuid,
    pub grupo_id: Uuid,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub moneda: String,
    pub monto_parte: String,
    pub recibio_residuo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventoCambioDb {
    pub evento: EventoUsuario,
    pub grupo_nombre: String,
}

// Página de eventos ordenados de un usuario con cursor y continuidad
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaginaCambiosDb {
    pub eventos: Vec<EventoCambioDb>,
    pub nuevo_cursor: i64,
    pub hay_mas: bool,
}
