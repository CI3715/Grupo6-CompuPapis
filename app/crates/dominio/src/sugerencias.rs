//! Contrato del historial que consume el motor de sugerencias (Entrega 9).
use super::*;

/// Un gasto registrado a mano con su categoría confirmada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaHistorial {
    pub evento_id: String,
    pub movimiento_id: String,
    /// Nota del gasto tal como se guardó (sin normalizar).
    pub texto: String,
    /// Nombre de la categoría con la que se guardó el gasto.
    pub categoria: String,
    /// Fecha del gasto (YYYY-MM-DD); los movimientos antiguos pueden no traerla.
    pub fecha: Option<String>,
    pub momento_registro: DateTime<Utc>,
    pub dispositivo_origen: String,
}

/// Historial para el motor de sugerencias.
/// - Solo gastos registrados a mano con nota (sin ingresos ni partes de grupo).
/// - Incluye categorías archivadas: el motor filtra con el catálogo activo.
/// - Orden ascendente (momento, dispositivo, evento): la última entrada es la más reciente.
pub trait HistorialSugerencias {
    fn historial_para_sugerencias(&self) -> Result<Vec<EntradaHistorial>, String>;
}

/// Convierte un evento del libro en una entrada del historial, si corresponde.
pub fn entrada_historial_desde_evento(ev: &EventoLibro) -> Option<EntradaHistorial> {
    if ev.tipo != "MovimientoRegistrado" {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&ev.datos_json).ok()?;
    // Movimientos actuales usan "tipo"; los históricos, "tipo_movimiento".
    let tipo = v.get("tipo").or_else(|| v.get("tipo_movimiento"))?.as_str()?;
    if !tipo.trim().eq_ignore_ascii_case("gasto") {
        return None;
    }
    let texto = v.get("nota")?.as_str()?.trim();
    if texto.is_empty() || texto.starts_with("[gasto-grupo]") {
        return None;
    }
    let categoria = v.get("categoria")?.as_str()?.trim();
    if categoria.is_empty() {
        return None;
    }
    Some(EntradaHistorial {
        evento_id: ev.id.clone(),
        movimiento_id: v.get("movimiento_id")?.as_str()?.to_string(),
        texto: texto.to_string(),
        categoria: categoria.to_string(),
        fecha: v
            .get("fecha")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        momento_registro: ev.momento_registro,
        dispositivo_origen: ev.dispositivo_origen.clone(),
    })
}

/// Orden determinista del historial (el mismo criterio que el libro).
pub fn ordenar_historial(entradas: &mut [EntradaHistorial]) {
    entradas.sort_by(|a, b| {
        a.momento_registro
            .cmp(&b.momento_registro)
            .then_with(|| a.dispositivo_origen.cmp(&b.dispositivo_origen))
            .then_with(|| a.evento_id.cmp(&b.evento_id))
    });
}

/// Historial a partir de una lista de eventos (para pruebas del motor sin base de datos).
pub fn historial_desde_eventos(eventos: &[EventoLibro]) -> Vec<EntradaHistorial> {
    let mut entradas: Vec<EntradaHistorial> = eventos
        .iter()
        .filter_map(entrada_historial_desde_evento)
        .collect();
    ordenar_historial(&mut entradas);
    entradas
}

#[cfg(test)]
mod pruebas_historial {
    use super::*;

    fn ev(id: &str, momento: &str, dispositivo: &str, datos: serde_json::Value) -> EventoLibro {
        EventoLibro {
            id: id.into(),
            tipo: "MovimientoRegistrado".into(),
            momento_registro: DateTime::parse_from_rfc3339(momento)
                .unwrap()
                .with_timezone(&Utc),
            dispositivo_origen: dispositivo.into(),
            datos_json: datos.to_string(),
        }
    }

    fn gasto(nota: Option<&str>, categoria: &str) -> serde_json::Value {
        serde_json::json!({
            "movimiento_id": "m", "tipo": "gasto", "fecha": "2026-01-01",
            "categoria": categoria, "nota": nota
        })
    }

    #[test]
    fn historial_vacio() {
        assert!(historial_desde_eventos(&[]).is_empty());
    }

    #[test]
    fn solo_entran_gastos_manuales_con_nota_y_categoria() {
        let t = "2026-01-01T00:00:00Z";
        let mut otro_tipo = ev("e7", t, "pc", gasto(Some("Pan"), "Alimentación"));
        otro_tipo.tipo = "CuentaCreada".into();
        let eventos = vec![
            ev("e1", t, "pc", gasto(Some("Pan"), "Alimentación")),
            ev("e2", t, "pc", serde_json::json!({
                "movimiento_id": "m", "tipo": "ingreso", "fecha": "2026-01-01",
                "categoria": "Salario", "nota": "Quincena"
            })),
            ev("e3", t, "pc", gasto(None, "Alimentación")),
            ev("e4", t, "pc", gasto(Some("   "), "Alimentación")),
            ev("e5", t, "pc", gasto(Some("[gasto-grupo] Viaje Hotel"), "Otros gastos")),
            ev("e6", t, "pc", gasto(Some("Pan"), "")),
            otro_tipo,
        ];
        let h = historial_desde_eventos(&eventos);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].evento_id, "e1");
        assert_eq!(h[0].texto, "Pan");
        assert_eq!(h[0].categoria, "Alimentación");
        assert_eq!(h[0].fecha.as_deref(), Some("2026-01-01"));
    }

    #[test]
    fn acepta_movimientos_historicos_sin_fecha() {
        let datos = serde_json::json!({
            "movimiento_id": "h", "cuenta_id": "c", "tipo_movimiento": "gasto",
            "monto": "5", "categoria": "Transporte", "nota": "Taxi"
        });
        let h = historial_desde_eventos(&[ev("e1", "2026-01-01T00:00:00Z", "pc", datos)]);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].fecha, None);
    }

    #[test]
    fn orden_ascendente_y_desempate_determinista() {
        let eventos = vec![
            ev("z", "2026-01-02T00:00:00Z", "a", gasto(Some("Tercero"), "Salud")),
            ev("b", "2026-01-01T00:00:00Z", "pc-b", gasto(Some("Segundo"), "Salud")),
            ev("c", "2026-01-01T00:00:00Z", "pc-a", gasto(Some("Primero B"), "Salud")),
            ev("a", "2026-01-01T00:00:00Z", "pc-a", gasto(Some("Primero A"), "Salud")),
        ];
        let textos: Vec<String> = historial_desde_eventos(&eventos)
            .into_iter()
            .map(|e| e.texto)
            .collect();
        assert_eq!(textos, ["Primero A", "Primero B", "Segundo", "Tercero"]);
    }
}
