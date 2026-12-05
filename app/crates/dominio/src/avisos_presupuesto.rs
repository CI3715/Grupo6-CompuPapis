//! Reglas puras para detectar avisos únicos cuando un presupuesto cruza su umbral o límite.

use crate::{
    CategoriaJerarquica, EstadoPresupuesto, MesPresupuesto, Monto, PresupuestoMensual,
    ResultadoAvancePresupuesto,
};
use serde::{Deserialize, Serialize};

/// Tipo de aviso emitido al cruzar el umbral o exceder el límite mensual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoAvisoPresupuesto {
    CercaDelLimite,
    Excedido,
}

/// Aviso generado una sola vez cuando un gasto cruza un umbral o límite presupuestario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvisoPresupuesto {
    pub categoria_id: String,
    pub categoria_nombre: String,
    pub mes: String,
    pub tipo: TipoAvisoPresupuesto,
    pub gastado_en_base: Monto,
    pub limite: Monto,
    pub porcentaje_mostrado: u32,
    pub umbral_aviso: u8,
    pub monto_excedido: Option<Monto>,
    pub mensaje: String,
}

/// Construye un mensaje claro en español describiendo el cruce del presupuesto mensual.
fn construir_mensaje_aviso(
    tipo: TipoAvisoPresupuesto,
    presupuesto: &PresupuestoMensual,
    mes_texto: &str,
    gastado_en_base: &Monto,
    porcentaje_mostrado: u32,
    monto_excedido: Option<&Monto>,
) -> String {
    match tipo {
        TipoAvisoPresupuesto::CercaDelLimite => format!(
            "Llevas el {porcentaje_mostrado}% de tu presupuesto de {} en {mes_texto} ({} {} de {} {}).",
            presupuesto.categoria_nombre,
            gastado_en_base.cantidad(),
            gastado_en_base.moneda(),
            presupuesto.monto.cantidad(),
            presupuesto.monto.moneda()
        ),
        TipoAvisoPresupuesto::Excedido => match monto_excedido {
            Some(excedido) => format!(
                "Excediste tu presupuesto de {} en {mes_texto} por {} {} ({porcentaje_mostrado}% consumido).",
                presupuesto.categoria_nombre,
                excedido.cantidad(),
                excedido.moneda()
            ),
            None => format!(
                "Excediste tu presupuesto de {} en {mes_texto} ({porcentaje_mostrado}% consumido).",
                presupuesto.categoria_nombre
            ),
        },
    }
}

/// Detecta un aviso único cuando el avance presupuestario cruza el umbral o supera el límite.
pub fn detectar_aviso_por_cruce(
    presupuesto: &PresupuestoMensual,
    mes: MesPresupuesto,
    antes: &ResultadoAvancePresupuesto,
    despues: &ResultadoAvancePresupuesto,
) -> Option<AvisoPresupuesto> {
    // Evita emitir avisos cuando faltan tasas de cambio por resolver.
    let estado_antes = match antes {
        ResultadoAvancePresupuesto::Calculado { estado, .. } => *estado,
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. } => return None,
    };

    let (gastado_en_base, porcentaje_mostrado, estado_despues, monto_excedido_despues) =
        match despues {
            ResultadoAvancePresupuesto::Calculado {
                gastado_en_base,
                porcentaje_mostrado,
                estado,
                monto_excedido,
            } => (
                gastado_en_base.clone(),
                *porcentaje_mostrado,
                *estado,
                monto_excedido.clone(),
            ),
            ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. } => return None,
        };

    let (tipo, monto_excedido) = match (estado_antes, estado_despues) {
        (EstadoPresupuesto::EnOrden, EstadoPresupuesto::CercaDelLimite) => {
            (TipoAvisoPresupuesto::CercaDelLimite, None)
        }
        (EstadoPresupuesto::EnOrden, EstadoPresupuesto::Excedido)
        | (EstadoPresupuesto::CercaDelLimite, EstadoPresupuesto::Excedido) => {
            (TipoAvisoPresupuesto::Excedido, monto_excedido_despues)
        }
        (EstadoPresupuesto::EnOrden, EstadoPresupuesto::EnOrden)
        | (EstadoPresupuesto::CercaDelLimite, EstadoPresupuesto::CercaDelLimite)
        | (EstadoPresupuesto::Excedido, EstadoPresupuesto::Excedido)
        | (EstadoPresupuesto::CercaDelLimite, EstadoPresupuesto::EnOrden)
        | (EstadoPresupuesto::Excedido, EstadoPresupuesto::CercaDelLimite)
        | (EstadoPresupuesto::Excedido, EstadoPresupuesto::EnOrden) => return None,
    };

    let mes_texto = mes.como_texto();
    let mensaje = construir_mensaje_aviso(
        tipo,
        presupuesto,
        &mes_texto,
        &gastado_en_base,
        porcentaje_mostrado,
        monto_excedido.as_ref(),
    );

    Some(AvisoPresupuesto {
        categoria_id: presupuesto.categoria_id.clone(),
        categoria_nombre: presupuesto.categoria_nombre.clone(),
        mes: mes_texto,
        tipo,
        gastado_en_base,
        limite: presupuesto.monto.clone(),
        porcentaje_mostrado,
        umbral_aviso: presupuesto.umbral_aviso,
        monto_excedido,
        mensaje,
    })
}

/// Devuelve las categorías cuyo presupuesto puede verse afectado por un gasto en la categoría dada.
pub fn categorias_presupuesto_afectadas(
    categoria_id: &str,
    categorias: &[CategoriaJerarquica],
) -> Vec<String> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Vec::new();
    }

    let mut afectadas = vec![id.to_string()];

    for categoria in categorias {
        if categoria.id == id {
            if let Some(padre_id) = &categoria.padre_id {
                let padre_limpio = padre_id.trim();
                if !padre_limpio.is_empty() && padre_limpio != id {
                    afectadas.push(padre_limpio.to_string());
                }
            }
            break;
        }
    }

    afectadas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Moneda, ResumenGastoMensual, SubtotalMoneda, TasaFaltanteGasto, TipoMovimiento,
        evaluar_avance_presupuesto,
    };
    use rust_decimal::Decimal;

    fn moneda_usd() -> Moneda {
        Moneda {
            codigo: "USD".to_string(),
            nombre: "Dólar estadounidense".to_string(),
            simbolo: "$".to_string(),
            decimales: 2,
        }
    }

    fn monto_usd(texto: &str) -> Monto {
        Monto::nuevo(texto.parse::<Decimal>().unwrap(), "USD").unwrap()
    }

    fn presupuesto_ejemplo() -> PresupuestoMensual {
        PresupuestoMensual {
            categoria_id: "cat-comida".to_string(),
            categoria_nombre: "Alimentación".to_string(),
            monto: monto_usd("100.00"),
            umbral_aviso: 80,
            vigente_desde: "2026-05".to_string(),
        }
    }

    fn mes_ejemplo() -> MesPresupuesto {
        MesPresupuesto::desde_str("2026-05").unwrap()
    }

    fn avance_calculado(
        presupuesto: &PresupuestoMensual,
        mes: MesPresupuesto,
        gastado: &str,
    ) -> ResultadoAvancePresupuesto {
        let total = gastado.parse::<Decimal>().unwrap();
        let resumen = ResumenGastoMensual {
            categoria_id: presupuesto.categoria_id.clone(),
            categoria_nombre: presupuesto.categoria_nombre.clone(),
            mes: mes.como_texto(),
            moneda_base: "USD".to_string(),
            total_en_base: Some(monto_usd(gastado)),
            total_exacto_en_base: Some(total),
            subtotales_por_moneda: Vec::new(),
            cantidad_gastos: 1,
            tasas_faltantes: Vec::new(),
            detalle: Vec::new(),
        };
        evaluar_avance_presupuesto(presupuesto, &resumen, &moneda_usd()).unwrap()
    }

    fn avance_pendiente() -> ResultadoAvancePresupuesto {
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes: vec![TasaFaltanteGasto {
                origen: "EUR".to_string(),
                destino: "USD".to_string(),
                fecha: "2026-05-10".to_string(),
                mensaje: "Falta tasa EUR -> USD".to_string(),
            }],
            subtotales_por_moneda: vec![SubtotalMoneda {
                codigo: "EUR".to_string(),
                simbolo: "€".to_string(),
                subtotal: "20.00".to_string(),
            }],
        }
    }

    fn crear_categoria(
        id: &str,
        nombre: &str,
        padre_id: Option<&str>,
    ) -> CategoriaJerarquica {
        CategoriaJerarquica {
            id: id.to_string(),
            nombre: nombre.to_string(),
            tipo: TipoMovimiento::Gasto,
            padre_id: padre_id.map(str::to_string),
            archivada: false,
            eliminada: false,
            duplicada: false,
        }
    }

    #[test]
    fn cruce_en_orden_a_cerca_del_limite_emite_aviso() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let antes = avance_calculado(&presupuesto, mes, "50.00");
        let despues = avance_calculado(&presupuesto, mes, "85.00");

        let aviso = detectar_aviso_por_cruce(&presupuesto, mes, &antes, &despues).unwrap();

        assert_eq!(aviso.categoria_id, "cat-comida");
        assert_eq!(aviso.categoria_nombre, "Alimentación");
        assert_eq!(aviso.mes, "2026-05");
        assert_eq!(aviso.tipo, TipoAvisoPresupuesto::CercaDelLimite);
        assert_eq!(aviso.gastado_en_base, monto_usd("85.00"));
        assert_eq!(aviso.limite, monto_usd("100.00"));
        assert_eq!(aviso.porcentaje_mostrado, 85);
        assert_eq!(aviso.umbral_aviso, 80);
        assert_eq!(aviso.monto_excedido, None);
        assert!(aviso.mensaje.contains("Alimentación"));
        assert!(aviso.mensaje.contains("85%"));
    }

    #[test]
    fn cruce_cerca_del_limite_a_excedido_emite_aviso_con_excedente() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let antes = avance_calculado(&presupuesto, mes, "90.00");
        let despues = avance_calculado(&presupuesto, mes, "115.00");

        let aviso = detectar_aviso_por_cruce(&presupuesto, mes, &antes, &despues).unwrap();

        assert_eq!(aviso.tipo, TipoAvisoPresupuesto::Excedido);
        assert_eq!(aviso.gastado_en_base, monto_usd("115.00"));
        assert_eq!(aviso.porcentaje_mostrado, 115);
        assert_eq!(aviso.monto_excedido, Some(monto_usd("15.00")));
        assert!(aviso.mensaje.contains("Excediste"));
        assert!(aviso.mensaje.contains("15.00"));
    }

    #[test]
    fn salto_directo_en_orden_a_excedido_emite_aviso_excedido() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let antes = avance_calculado(&presupuesto, mes, "20.00");
        let despues = avance_calculado(&presupuesto, mes, "125.00");

        let aviso = detectar_aviso_por_cruce(&presupuesto, mes, &antes, &despues).unwrap();

        assert_eq!(aviso.tipo, TipoAvisoPresupuesto::Excedido);
        assert_eq!(aviso.gastado_en_base, monto_usd("125.00"));
        assert_eq!(aviso.porcentaje_mostrado, 125);
        assert_eq!(aviso.monto_excedido, Some(monto_usd("25.00")));
    }

    #[test]
    fn sin_repeticion_en_mismo_estado() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let en_orden_1 = avance_calculado(&presupuesto, mes, "20.00");
        let en_orden_2 = avance_calculado(&presupuesto, mes, "40.00");
        let cerca_1 = avance_calculado(&presupuesto, mes, "80.00");
        let cerca_2 = avance_calculado(&presupuesto, mes, "95.00");
        let excedido_1 = avance_calculado(&presupuesto, mes, "105.00");
        let excedido_2 = avance_calculado(&presupuesto, mes, "130.00");

        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &en_orden_1, &en_orden_2),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &cerca_1, &cerca_2),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &excedido_1, &excedido_2),
            None
        );
    }

    #[test]
    fn retrocesos_de_estado_no_emiten_aviso() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let en_orden = avance_calculado(&presupuesto, mes, "40.00");
        let cerca = avance_calculado(&presupuesto, mes, "85.00");
        let excedido = avance_calculado(&presupuesto, mes, "120.00");

        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &excedido, &cerca),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &excedido, &en_orden),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &cerca, &en_orden),
            None
        );
    }

    #[test]
    fn pendiente_por_tasas_faltantes_nunca_emite_aviso() {
        let presupuesto = presupuesto_ejemplo();
        let mes = mes_ejemplo();
        let en_orden = avance_calculado(&presupuesto, mes, "20.00");
        let excedido = avance_calculado(&presupuesto, mes, "120.00");
        let pendiente = avance_pendiente();

        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &pendiente, &excedido),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &en_orden, &pendiente),
            None
        );
        assert_eq!(
            detectar_aviso_por_cruce(&presupuesto, mes, &pendiente, &pendiente),
            None
        );
    }

    #[test]
    fn categorias_presupuesto_afectadas_raiz_y_subcategoria() {
        let categorias = vec![
            crear_categoria("cat-comida", "Alimentación", None),
            crear_categoria("cat-super", "Supermercado", Some("cat-comida")),
        ];

        assert_eq!(
            categorias_presupuesto_afectadas("cat-comida", &categorias),
            vec!["cat-comida".to_string()]
        );
        assert_eq!(
            categorias_presupuesto_afectadas("cat-super", &categorias),
            vec!["cat-super".to_string(), "cat-comida".to_string()]
        );
    }

    #[test]
    fn serializacion_tipo_aviso_usa_snake_case() {
        assert_eq!(
            serde_json::to_string(&TipoAvisoPresupuesto::CercaDelLimite).unwrap(),
            "\"cerca_del_limite\""
        );
        assert_eq!(
            serde_json::to_string(&TipoAvisoPresupuesto::Excedido).unwrap(),
            "\"excedido\""
        );
    }
}
