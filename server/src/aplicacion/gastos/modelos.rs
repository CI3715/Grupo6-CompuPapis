//! Datos y resultados del puerto de gastos.
use crate::division::Regla;
use chrono::NaiveDate;
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug)]
pub enum ErrorGasto {
    SinAcceso,
    Invalido(String),
    Base(Box<dyn std::error::Error + Send + Sync>),
}
#[derive(Debug)]
pub struct ParticipanteNuevo {
    pub usuario_id: Uuid,
    pub valor: Option<String>,
}
#[derive(Debug)]
pub struct GastoNuevo {
    pub grupo_id: Uuid,
    pub pagado_por: Uuid,
    pub concepto: String,
    pub monto: String,
    pub fecha: NaiveDate,
    pub regla: Regla,
    pub participantes: Vec<ParticipanteNuevo>,
}
#[derive(Debug, Serialize)]
pub struct ParteGuardada {
    pub usuario_id: Uuid,
    pub nombre_usuario: String,
    pub monto: String,
    pub recibio_residuo: Option<bool>,
}
#[derive(Debug, Serialize)]
pub struct GastoGuardado {
    pub id: Uuid,
    pub pagado_por: Uuid,
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub regla: Option<String>,
    pub partes: Vec<ParteGuardada>,
}
#[derive(Debug, Serialize)]
pub struct Balance {
    pub usuario_id: Uuid,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub pagado: String,
    pub corresponde: String,
    pub balance: String,
}

// Desenlace del registro de un gasto con control de idempotencia
#[derive(Debug)]
pub enum ResultadoRegistroGasto {
    // Gasto recién creado y persistido junto con su clave opcional
    Creado(GastoGuardado),
    // Gasto previamente registrado recuperado por coincidencia exacta de clave
    Existente(GastoGuardado),
    // Clave ya procesada anteriormente con grupo o datos distintos
    ConflictoIdempotencia,
}
