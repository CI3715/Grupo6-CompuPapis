//! Eventos inmutables, orden y comparación del libro.
use crate::{Monto, TipoCuenta, TipoMovimiento};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

// ==========================================
// EVENTOS INMUTABLES DEL LIBRO (Sección 2.4, INV-04, INV-13)
// ==========================================
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosCuentaCreada {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    pub saldo_inicial: Monto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fecha_creacion: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosCategoriaCreada {
    pub nombre: String,
    pub tipo: TipoMovimiento,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosMovimientoRegistrado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub tipo: TipoMovimiento,
    pub monto: Monto,
    pub fecha: String, // YYYY-MM-DD
    pub categoria: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categoria_id: Option<String>,
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosMovimientoCorregido {
    pub ajuste_id: String,
    pub movimiento_original_id: String,
    pub cuenta_id: String,
    pub monto_correcto: Monto,
    pub diferencia: Decimal, // Con signo sobre el saldo (+ sube el saldo, - baja el saldo)
    pub fecha: String,
    pub nota: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosGastoDeGrupoAplicado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub evento_servidor_id: String,
    pub grupo_id: String,
    pub gasto_id: String,
    pub concepto: String,
    pub fecha: String,
    pub monto: Monto,
    pub incluye_centimos_redondeo: bool,
    /// Identificador opcional de la categoría asignada al gasto de grupo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categoria_id: Option<String>,
    /// Categoría de gasto con la que se clasificó la parte al aplicarla.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categoria: Option<String>,
}

/// Decisión del usuario sobre a qué cuenta se aplica un gasto de grupo. Es un evento
/// nuevo e inmutable: no reemplaza ni borra el gasto original, solo indica a qué cuenta
/// debe proyectarse. Si hay varias resoluciones del mismo gasto, gana la última en el
/// orden determinista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosGastoDeGrupoCuentaResuelta {
    pub evento_servidor_id: String,
    pub cuenta_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoLibro {
    pub id: String,
    pub tipo: String,
    pub momento_registro: DateTime<Utc>,
    pub dispositivo_origen: String,
    pub datos_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventoRechazado {
    pub evento_id: String,
    pub motivo: String,
    /// La ultima resolucion del gasto es valida y quedo aplicada en el libro.
    /// Se sigue informando el conflicto porque el evento original no se reemplaza.
    #[serde(default)]
    pub resuelto: bool,
    /// Tipo del evento rechazado (por ejemplo, "GastoDeGrupoAplicado"). Permite que la
    /// interfaz ofrezca «Resolver» solo en los conflictos que se pueden resolver.
    #[serde(default)]
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoFusion {
    pub nuevos: usize,
    pub ya_existian: usize,
    pub rechazados: Vec<EventoRechazado>,
}

/// Ordena los eventos de forma determinista según la Sección 2.1:
/// momento de registro, luego dispositivo de origen, luego identificador.
pub fn ordenar_eventos_determinista(eventos: &[EventoLibro]) -> Vec<&EventoLibro> {
    let mut ordenados: Vec<&EventoLibro> = eventos.iter().collect();
    ordenar_referencias_eventos(&mut ordenados);
    ordenados
}

pub(crate) fn ordenar_referencias_eventos(ordenados: &mut [&EventoLibro]) {
    ordenados.sort_by(|a, b| {
        a.momento_registro
            .cmp(&b.momento_registro)
            .then_with(|| a.dispositivo_origen.cmp(&b.dispositivo_origen))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Compara si dos eventos con el mismo identificador tienen el mismo contenido lógico.
pub fn eventos_equivalentes(a: &EventoLibro, b: &EventoLibro) -> bool {
    if a.id != b.id
        || a.tipo != b.tipo
        || a.momento_registro != b.momento_registro
        || a.dispositivo_origen != b.dispositivo_origen
    {
        return false;
    }
    if a.datos_json == b.datos_json {
        return true;
    }
    match (
        serde_json::from_str::<serde_json::Value>(&a.datos_json),
        serde_json::from_str::<serde_json::Value>(&b.datos_json),
    ) {
        (Ok(va), Ok(vb)) => va == vb,
        _ => false,
    }
}
/// Identificador del gasto del servidor al que se refiere un evento `GastoDeGrupoAplicado`.
pub fn servidor_id_de_gasto_de_grupo(evento: &EventoLibro) -> Option<String> {
    if evento.tipo != "GastoDeGrupoAplicado" {
        return None;
    }
    serde_json::from_str::<DatosGastoDeGrupoAplicado>(&evento.datos_json)
        .ok()
        .map(|d| d.evento_servidor_id)
}

/// Muestra si la ultima resolucion de este gasto realmente se puede aplicar
pub fn gasto_de_grupo_tiene_resolucion(eventos: &[EventoLibro], evento_servidor_id: &str) -> bool {
    match crate::estado_resoluciones_gastos(eventos) {
        Ok(estados) => matches!(estados.get(evento_servidor_id), Some(Ok(()))),
        Err(_) => false,
    }
}

/// Deriva un UUID determinista a partir del identificador de un evento del servidor (Sección 2.1),
/// de modo que dos dispositivos que descargan la misma parte generen el mismo evento.
pub fn id_derivado_evento_servidor(prefijo: &str, evento_servidor_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(prefijo.as_bytes());
    hasher.update(b":");
    hasher.update(evento_servidor_id.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    // Versión 5 (determinista) y variante RFC 4122
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(bytes).to_string()
}

/// Identificador del evento local de un gasto de grupo. Incluye la cuenta elegida:
/// dos dispositivos que eligieron cuentas distintas generan eventos con ids distintos
/// (ambos se aceptan al fusionar y la proyección aplica uno solo). Si eligieron la misma
/// cuenta, el id coincide y el evento se reconoce como el mismo.
pub fn id_evento_gasto_grupo(evento_servidor_id: &str, cuenta_id: &str) -> String {
    id_derivado_evento_servidor(
        "cuentas-claras:gasto-grupo-ev-cuenta",
        &format!("{cuenta_id}:{evento_servidor_id}"),
    )
}

/// Igual que id_evento_gasto_grupo, diferenciando por categoría elegida.
pub fn id_evento_gasto_grupo_con_categoria(
    evento_servidor_id: &str,
    cuenta_id: &str,
    categoria: &str,
) -> String {
    id_derivado_evento_servidor(
        "cuentas-claras:gasto-grupo-ev-cuenta-categoria",
        &format!("{cuenta_id}:{categoria}:{evento_servidor_id}"),
    )
}

pub fn momento_causal(
    ahora: DateTime<Utc>,
    eventos: &[EventoLibro],
) -> Result<DateTime<Utc>, String> {
    match eventos.iter().map(|e| e.momento_registro).max() {
        Some(ultimo) if ahora <= ultimo => ultimo
            .checked_add_signed(chrono::Duration::nanoseconds(1))
            .ok_or_else(|| {
                "No se puede asignar un momento posterior al último evento.".to_string()
            }),
        _ => Ok(ahora),
    }
}

#[cfg(test)]
mod pruebas_categoria_gasto_grupo {
    use super::*;
    use crate::proyectar_libro;

    fn momento(texto: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(texto)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn cuenta() -> EventoLibro {
        let datos = DatosCuentaCreada {
            cuenta_id: "cta-1".into(),
            nombre: "Efectivo".into(),
            tipo: TipoCuenta::Efectivo,
            saldo_inicial: Monto::nuevo(Decimal::new(10000, 2), "USD").unwrap(),
            fecha_creacion: None,
        };
        EventoLibro {
            id: "ev-cuenta".into(),
            tipo: "CuentaCreada".into(),
            momento_registro: momento("2026-01-01T00:00:00Z"),
            dispositivo_origen: "pc".into(),
            datos_json: serde_json::to_string(&datos).unwrap(),
        }
    }

    fn parte(categoria: Option<&str>, centavos: i64) -> EventoLibro {
        let id = match categoria {
            Some(c) => id_evento_gasto_grupo_con_categoria("srv-1", "cta-1", c),
            None => id_evento_gasto_grupo("srv-1", "cta-1"),
        };
        let datos = DatosGastoDeGrupoAplicado {
            movimiento_id: id_derivado_evento_servidor("cuentas-claras:gasto-grupo-mov", "srv-1"),
            cuenta_id: "cta-1".into(),
            evento_servidor_id: "srv-1".into(),
            grupo_id: "grupo".into(),
            gasto_id: "gasto".into(),
            concepto: "Viaje · Hotel".into(),
            fecha: "2026-01-02".into(),
            monto: Monto::nuevo(Decimal::new(centavos, 2), "USD").unwrap(),
            incluye_centimos_redondeo: false,
            categoria: categoria.map(str::to_string),
            categoria_id: None,
        };
        EventoLibro {
            id,
            tipo: "GastoDeGrupoAplicado".into(),
            momento_registro: momento("2026-01-02T00:00:00Z"),
            dispositivo_origen: "servidor".into(),
            datos_json: serde_json::to_string(&datos).unwrap(),
        }
    }

    #[test]
    fn sin_categoria_se_serializa_como_antes_y_con_categoria_se_conserva() {
        let anterior = parte(None, 1000);
        let json: serde_json::Value = serde_json::from_str(&anterior.datos_json).unwrap();
        assert!(json.get("categoria").is_none());

        let nuevo = parte(Some("Transporte"), 1000);
        let json: serde_json::Value = serde_json::from_str(&nuevo.datos_json).unwrap();
        assert_eq!(json["categoria"], "Transporte");
    }

    #[test]
    fn categorias_distintas_para_la_misma_parte_se_aplican_una_sola_vez() {
        let libro = proyectar_libro(&[
            cuenta(),
            parte(Some("Transporte"), 1000),
            parte(Some("Salud"), 1000),
        ])
        .unwrap();
        let cta = &libro.cuentas["cta-1"];
        assert_eq!(cta.movimientos.len(), 1);
        assert_eq!(cta.saldo_actual().unwrap(), Decimal::new(9000, 2));
    }
}
