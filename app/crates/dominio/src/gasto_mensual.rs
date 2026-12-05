//! Extractor y filtros mensuales de gastos vigentes del libro por categoría.
use crate::{
    CategoriaJerarquica, DatosGastoDeGrupoAplicado, DatosMovimientoCorregido,
    DatosMovimientoRegistrado, ErrorDominio, EventoLibro, MesPresupuesto, TipoMovimiento,
    error_libro, id_categoria_historica, ordenar_eventos_determinista, proyectar_libro,
    sumar_exacto,
};
use chrono::{Local, NaiveDate};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::HashSet;
use thiserror::Error;

/// Errores posibles al validar o consultar gastos mensuales por categoría.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorGastoMensual {
    #[error("La categoría es obligatoria.")]
    CategoriaVacia,

    #[error("La categoría seleccionada no existe.")]
    CategoriaInexistente,

    #[error("Solo se pueden consultar gastos mensuales de categorías de gasto.")]
    CategoriaDeIngreso,

    #[error("El mes debe tener el formato YYYY-MM.")]
    MesInvalido,

    #[error("Falta una tasa de cambio de {origen} a {destino} para la fecha {fecha}.")]
    TasaFaltante {
        origen: String,
        destino: String,
        fecha: String,
    },

    #[error("El monto calculado excede el rango decimal permitido.")]
    DesbordamientoDecimal,
}

impl From<ErrorGastoMensual> for ErrorDominio {
    /// Convierte el error de gasto mensual en `ErrorDominio` con su campo.
    fn from(error: ErrorGastoMensual) -> Self {
        let campo = match error {
            ErrorGastoMensual::CategoriaVacia
            | ErrorGastoMensual::CategoriaInexistente
            | ErrorGastoMensual::CategoriaDeIngreso => "categoria",
            ErrorGastoMensual::MesInvalido => "mes",
            ErrorGastoMensual::TasaFaltante { .. } => "tasa",
            ErrorGastoMensual::DesbordamientoDecimal => "monto",
        };
        ErrorDominio::nuevo(campo, &error.to_string())
    }
}

/// Resuelve la categoría consultada y los identificadores que incluye, fallando si es inválida o de ingreso.
pub fn ids_categoria_con_subcategorias(
    categoria_id: &str,
    categorias: &[CategoriaJerarquica],
) -> Result<(CategoriaJerarquica, HashSet<String>), ErrorGastoMensual> {
    let id = categoria_id.trim();
    if id.is_empty() {
        return Err(ErrorGastoMensual::CategoriaVacia);
    }

    let mut encontrada: Option<&CategoriaJerarquica> = None;
    for cat in categorias {
        if cat.id == id {
            encontrada = Some(cat);
            break;
        }
    }
    let categoria = match encontrada {
        Some(c) => c,
        None => return Err(ErrorGastoMensual::CategoriaInexistente),
    };

    if let Some(padre_id) = &categoria.padre_id {
        let mut padre_encontrado: Option<&CategoriaJerarquica> = None;
        for cat in categorias {
            if cat.id == *padre_id {
                padre_encontrado = Some(cat);
                break;
            }
        }
        let padre = match padre_encontrado {
            Some(p) => p,
            None => return Err(ErrorGastoMensual::CategoriaInexistente),
        };
        // Revisa el tipo del padre para heredar la restricción de ingreso.
        if padre.tipo == TipoMovimiento::Ingreso {
            return Err(ErrorGastoMensual::CategoriaDeIngreso);
        }
    }

    if categoria.tipo == TipoMovimiento::Ingreso {
        return Err(ErrorGastoMensual::CategoriaDeIngreso);
    }

    let mut ids = HashSet::new();
    ids.insert(categoria.id.clone());

    if categoria.padre_id.is_none() {
        // Incluye subcategorías archivadas para conservar los gastos históricos del mes.
        for cat in categorias {
            if cat.padre_id.as_deref() == Some(categoria.id.as_str()) {
                ids.insert(cat.id.clone());
            }
        }
    }

    Ok((categoria.clone(), ids))
}

/// Filtra gastos vigentes positivos del mes calendario para las categorías indicadas.
pub fn filtrar_gastos_de_categoria_en_mes(
    gastos: &[GastoVigenteLibro],
    mes: MesPresupuesto,
    ids_categoria: &HashSet<String>,
) -> Vec<GastoVigenteLibro> {
    let mut filtrados = Vec::new();

    for gasto in gastos {
        if MesPresupuesto::desde_fecha(gasto.fecha) != mes {
            continue;
        }
        if !ids_categoria.contains(&gasto.categoria_id) {
            continue;
        }
        if gasto.monto_vigente <= Decimal::ZERO {
            continue;
        }
        filtrados.push(gasto.clone());
    }

    filtrados
}

/// Registro de un gasto vigente del libro con su fecha, categoría, moneda y monto actual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoVigenteLibro {
    pub movimiento_id: String,
    pub fecha: NaiveDate,
    pub categoria_id: String,
    pub moneda: String,
    pub monto_vigente: Decimal,
    pub es_gasto_de_grupo: bool,
}

#[derive(Deserialize)]
struct MovimientoHistorico {
    movimiento_id: String,
    cuenta_id: String,
    tipo_movimiento: String,
    monto: Decimal,
    categoria: String,
}

#[derive(Deserialize)]
struct CorreccionHistorica {
    movimiento_original_id: String,
    monto_ajuste: Decimal,
}

/// Extrae los gastos vigentes del libro desde eventos inmutables y falla si el libro es inconsistente.
pub fn extraer_gastos_vigentes_del_libro(
    eventos: &[EventoLibro],
) -> Result<Vec<GastoVigenteLibro>, ErrorDominio> {
    // Valida la consistencia completa del libro antes de extraer gastos.
    let libro = proyectar_libro(eventos)?;

    let mut eventos_vistos: HashSet<String> = HashSet::new();
    let mut eventos_servidor_vistos: HashSet<String> = HashSet::new();
    let mut gastos: Vec<GastoVigenteLibro> = Vec::new();

    for ev in ordenar_eventos_determinista(eventos) {
        if !eventos_vistos.insert(ev.id.clone()) {
            continue;
        }

        match ev.tipo.as_str() {
            "MovimientoRegistrado" => {
                if let Ok(d) = serde_json::from_str::<DatosMovimientoRegistrado>(&ev.datos_json) {
                    if d.tipo != TipoMovimiento::Gasto {
                        continue;
                    }
                    let fecha = NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d")
                        .map_err(|_| error_libro())?;
                    let categoria_id = match d.categoria_id {
                        Some(id) => id,
                        None => id_categoria_historica(&d.categoria, &TipoMovimiento::Gasto),
                    };
                    gastos.push(GastoVigenteLibro {
                        movimiento_id: d.movimiento_id,
                        fecha,
                        categoria_id,
                        moneda: d.monto.moneda().to_string(),
                        monto_vigente: d.monto.cantidad(),
                        es_gasto_de_grupo: false,
                    });
                } else {
                    let h: MovimientoHistorico =
                        serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                    let tipo =
                        TipoMovimiento::desde_str(&h.tipo_movimiento).map_err(|_| error_libro())?;
                    if tipo != TipoMovimiento::Gasto {
                        continue;
                    }
                    let cuenta = libro.cuentas.get(&h.cuenta_id).ok_or_else(error_libro)?;
                    let fecha = ev.momento_registro.with_timezone(&Local).date_naive();
                    let categoria_id = id_categoria_historica(&h.categoria, &TipoMovimiento::Gasto);
                    gastos.push(GastoVigenteLibro {
                        movimiento_id: h.movimiento_id,
                        fecha,
                        categoria_id,
                        moneda: cuenta.moneda.clone(),
                        monto_vigente: h.monto,
                        es_gasto_de_grupo: false,
                    });
                }
            }
            "MovimientoCorregido" => {
                if let Ok(d) = serde_json::from_str::<DatosMovimientoCorregido>(&ev.datos_json) {
                    // Conserva la fecha original del gasto aunque la corrección ocurra en otro mes.
                    for gasto in &mut gastos {
                        if gasto.movimiento_id == d.movimiento_original_id {
                            gasto.monto_vigente = d.monto_correcto.cantidad();
                            break;
                        }
                    }
                } else {
                    let h: CorreccionHistorica =
                        serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                    for gasto in &mut gastos {
                        if gasto.movimiento_id == h.movimiento_original_id {
                            gasto.monto_vigente = sumar_exacto(gasto.monto_vigente, -h.monto_ajuste)?;
                            break;
                        }
                    }
                }
            }
            "GastoDeGrupoAplicado" => {
                let d: DatosGastoDeGrupoAplicado =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Solo entra la primera copia en orden determinista por evento del servidor.
                if !eventos_servidor_vistos.insert(d.evento_servidor_id.clone()) {
                    continue;
                }
                let fecha =
                    NaiveDate::parse_from_str(&d.fecha, "%Y-%m-%d").map_err(|_| error_libro())?;
                let categoria_id = match d.categoria_id {
                    Some(id) => id,
                    None => id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto),
                };
                gastos.push(GastoVigenteLibro {
                    movimiento_id: d.movimiento_id,
                    fecha,
                    categoria_id,
                    moneda: d.monto.moneda().to_string(),
                    monto_vigente: d.monto.cantidad(),
                    es_gasto_de_grupo: true,
                });
            }
            _ => {}
        }
    }

    Ok(gastos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DatosCuentaCreada, Monto, TipoCuenta};
    use chrono::{DateTime, Duration, Utc};
    use serde::Serialize;

    fn momento(segundos: i64) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-03-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
            + Duration::seconds(segundos)
    }

    fn monto_usd(texto: &str) -> Monto {
        Monto::nuevo(texto.parse::<Decimal>().unwrap(), "USD").unwrap()
    }

    fn crear_evento<T: Serialize>(id: &str, tipo: &str, seg: i64, datos: &T) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            tipo: tipo.to_string(),
            momento_registro: momento(seg),
            dispositivo_origen: "dev-1".to_string(),
            datos_json: serde_json::to_string(datos).unwrap(),
        }
    }

    fn evento_cuenta(id: &str, cuenta_id: &str, nombre: &str, seg: i64) -> EventoLibro {
        crear_evento(
            id,
            "CuentaCreada",
            seg,
            &DatosCuentaCreada {
                cuenta_id: cuenta_id.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoCuenta::Efectivo,
                saldo_inicial: monto_usd("1000.00"),
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn evento_movimiento(
        ev_id: &str,
        mov_id: &str,
        cuenta_id: &str,
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
        categoria: &str,
        categoria_id: Option<String>,
        seg: i64,
    ) -> EventoLibro {
        crear_evento(
            ev_id,
            "MovimientoRegistrado",
            seg,
            &DatosMovimientoRegistrado {
                movimiento_id: mov_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                tipo,
                monto: monto_usd(monto),
                fecha: fecha.to_string(),
                categoria: categoria.to_string(),
                categoria_id,
                nota: None,
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn evento_correccion_gasto(
        ev_id: &str,
        ajuste_id: &str,
        mov_id: &str,
        cuenta_id: &str,
        monto_anterior: &str,
        monto_correcto: &str,
        fecha_correccion: &str,
        seg: i64,
    ) -> EventoLibro {
        let anterior = monto_anterior.parse::<Decimal>().unwrap();
        let nuevo = monto_correcto.parse::<Decimal>().unwrap();
        crear_evento(
            ev_id,
            "MovimientoCorregido",
            seg,
            &DatosMovimientoCorregido {
                ajuste_id: ajuste_id.to_string(),
                movimiento_original_id: mov_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                monto_correcto: monto_usd(monto_correcto),
                diferencia: anterior - nuevo,
                fecha: fecha_correccion.to_string(),
                nota: "Corrección".to_string(),
            },
        )
    }

    #[test]
    fn extrae_gastos_normales_con_y_sin_categoria_id() {
        let cat_comida = id_categoria_historica("Alimentación", &TipoMovimiento::Gasto);
        let cat_transporte = id_categoria_historica("Transporte", &TipoMovimiento::Gasto);
        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-1",
                "cta-1",
                TipoMovimiento::Gasto,
                "45.50",
                "2026-03-10",
                "Alimentación",
                Some(cat_comida.clone()),
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-2",
                "cta-1",
                TipoMovimiento::Gasto,
                "12.00",
                "2026-03-11",
                "Transporte",
                None,
                3,
            ),
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 2);
        assert_eq!(
            gastos[0],
            GastoVigenteLibro {
                movimiento_id: "mov-1".to_string(),
                fecha: NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
                categoria_id: cat_comida,
                moneda: "USD".to_string(),
                monto_vigente: "45.50".parse().unwrap(),
                es_gasto_de_grupo: false,
            }
        );
        assert_eq!(
            gastos[1],
            GastoVigenteLibro {
                movimiento_id: "mov-2".to_string(),
                fecha: NaiveDate::from_ymd_opt(2026, 3, 11).unwrap(),
                categoria_id: cat_transporte,
                moneda: "USD".to_string(),
                monto_vigente: "12.00".parse().unwrap(),
                es_gasto_de_grupo: false,
            }
        );
    }

    #[test]
    fn aplica_correcciones_subir_bajar_anular_y_conserva_fecha_original() {
        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-sube",
                "cta-1",
                TipoMovimiento::Gasto,
                "50.00",
                "2026-03-05",
                "Salud",
                None,
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-baja",
                "cta-1",
                TipoMovimiento::Gasto,
                "80.00",
                "2026-03-15",
                "Servicios",
                None,
                3,
            ),
            evento_movimiento(
                "ev-4",
                "mov-anula",
                "cta-1",
                TipoMovimiento::Gasto,
                "30.00",
                "2026-03-20",
                "Entretenimiento",
                None,
                4,
            ),
            evento_correccion_gasto(
                "ev-5",
                "aj-1",
                "mov-sube",
                "cta-1",
                "50.00",
                "75.00",
                "2026-03-06",
                5,
            ),
            evento_correccion_gasto(
                "ev-6",
                "aj-2",
                "mov-baja",
                "cta-1",
                "80.00",
                "35.00",
                "2026-04-02",
                6,
            ),
            evento_correccion_gasto(
                "ev-7",
                "aj-3",
                "mov-anula",
                "cta-1",
                "30.00",
                "0.00",
                "2026-04-03",
                7,
            ),
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 3);

        assert_eq!(gastos[0].movimiento_id, "mov-sube");
        assert_eq!(gastos[0].monto_vigente, "75.00".parse::<Decimal>().unwrap());
        assert_eq!(gastos[0].fecha, NaiveDate::from_ymd_opt(2026, 3, 5).unwrap());

        assert_eq!(gastos[1].movimiento_id, "mov-baja");
        assert_eq!(gastos[1].monto_vigente, "35.00".parse::<Decimal>().unwrap());
        assert_eq!(gastos[1].fecha, NaiveDate::from_ymd_opt(2026, 3, 15).unwrap());

        assert_eq!(gastos[2].movimiento_id, "mov-anula");
        assert_eq!(gastos[2].monto_vigente, "0.00".parse::<Decimal>().unwrap());
        assert_eq!(gastos[2].fecha, NaiveDate::from_ymd_opt(2026, 3, 20).unwrap());
    }

    #[test]
    fn extrae_gastos_de_grupo_con_y_sin_categoria_id_y_deserializa_json_legado() {
        let cat_salud = id_categoria_historica("Salud", &TipoMovimiento::Gasto);
        let cat_otros = id_categoria_historica("Otros gastos", &TipoMovimiento::Gasto);

        let json_legado = r#"{
            "movimiento_id": "mov-grp-legado",
            "cuenta_id": "cta-1",
            "evento_servidor_id": "srv-legado",
            "grupo_id": "grp-1",
            "gasto_id": "g-1",
            "concepto": "Viaje · Taxi",
            "fecha": "2026-03-18",
            "monto": { "cantidad": "20.00", "moneda": "USD" },
            "incluye_centimos_redondeo": false
        }"#;

        let ev_grupo_con_cat = crear_evento(
            "ev-2",
            "GastoDeGrupoAplicado",
            2,
            &DatosGastoDeGrupoAplicado {
                movimiento_id: "mov-grp-cat".to_string(),
                cuenta_id: "cta-1".to_string(),
                evento_servidor_id: "srv-cat".to_string(),
                grupo_id: "grp-1".to_string(),
                gasto_id: "g-2".to_string(),
                concepto: "Casa · Farmacia".to_string(),
                fecha: "2026-03-19".to_string(),
                monto: monto_usd("40.00"),
                incluye_centimos_redondeo: false,
                categoria_id: Some(cat_salud.clone()),
            },
        );
        let ev_grupo_sin_cat = EventoLibro {
            id: "ev-3".to_string(),
            tipo: "GastoDeGrupoAplicado".to_string(),
            momento_registro: momento(3),
            dispositivo_origen: "servidor".to_string(),
            datos_json: json_legado.to_string(),
        };

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            ev_grupo_con_cat,
            ev_grupo_sin_cat,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 2);

        assert_eq!(gastos[0].movimiento_id, "mov-grp-cat");
        assert_eq!(gastos[0].categoria_id, cat_salud);
        assert!(gastos[0].es_gasto_de_grupo);

        assert_eq!(gastos[1].movimiento_id, "mov-grp-legado");
        assert_eq!(gastos[1].categoria_id, cat_otros);
        assert!(gastos[1].es_gasto_de_grupo);
    }

    #[test]
    fn deduplica_gastos_de_grupo_por_evento_servidor_id_y_ev_id_repetido() {
        let datos_cta1 = DatosGastoDeGrupoAplicado {
            movimiento_id: "mov-grp-1".to_string(),
            cuenta_id: "cta-1".to_string(),
            evento_servidor_id: "srv-1".to_string(),
            grupo_id: "grp-1".to_string(),
            gasto_id: "g-1".to_string(),
            concepto: "Cena · Pizza".to_string(),
            fecha: "2026-03-21".to_string(),
            monto: monto_usd("25.00"),
            incluye_centimos_redondeo: false,
            categoria_id: None,
        };
        let mut datos_cta2 = datos_cta1.clone();
        datos_cta2.cuenta_id = "cta-2".to_string();

        let ev_primero = crear_evento("ev-grp-a", "GastoDeGrupoAplicado", 3, &datos_cta1);
        let ev_repetido_por_id = ev_primero.clone();
        let ev_repetido_servidor = crear_evento("ev-grp-b", "GastoDeGrupoAplicado", 4, &datos_cta2);

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_cuenta("ev-2", "cta-2", "Banco", 2),
            ev_primero,
            ev_repetido_por_id,
            ev_repetido_servidor,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].movimiento_id, "mov-grp-1");
        assert_eq!(gastos[0].monto_vigente, "25.00".parse::<Decimal>().unwrap());
    }

    #[test]
    fn excluye_ingresos_y_sus_correcciones() {
        let mut ev_corregir_ingreso = crear_evento(
            "ev-4",
            "MovimientoCorregido",
            4,
            &DatosMovimientoCorregido {
                ajuste_id: "aj-ing".to_string(),
                movimiento_original_id: "mov-ing".to_string(),
                cuenta_id: "cta-1".to_string(),
                monto_correcto: monto_usd("600.00"),
                diferencia: "100.00".parse().unwrap(),
                fecha: "2026-03-04".to_string(),
                nota: "Ajuste ingreso".to_string(),
            },
        );
        ev_corregir_ingreso.momento_registro = momento(4);

        let eventos = vec![
            evento_cuenta("ev-1", "cta-1", "Efectivo", 1),
            evento_movimiento(
                "ev-2",
                "mov-ing",
                "cta-1",
                TipoMovimiento::Ingreso,
                "500.00",
                "2026-03-01",
                "Salario",
                None,
                2,
            ),
            evento_movimiento(
                "ev-3",
                "mov-gasto",
                "cta-1",
                TipoMovimiento::Gasto,
                "18.00",
                "2026-03-02",
                "Alimentación",
                None,
                3,
            ),
            ev_corregir_ingreso,
        ];

        let gastos = extraer_gastos_vigentes_del_libro(&eventos).unwrap();
        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].movimiento_id, "mov-gasto");
    }

    fn categoria_prueba(
        id: &str,
        nombre: &str,
        tipo: TipoMovimiento,
        padre_id: Option<&str>,
        archivada: bool,
    ) -> CategoriaJerarquica {
        CategoriaJerarquica {
            id: id.to_string(),
            nombre: nombre.to_string(),
            tipo,
            padre_id: padre_id.map(str::to_string),
            archivada,
            eliminada: false,
            duplicada: false,
        }
    }

    fn gasto_prueba(
        mov_id: &str,
        fecha: (i32, u32, u32),
        categoria_id: &str,
        monto: &str,
    ) -> GastoVigenteLibro {
        GastoVigenteLibro {
            movimiento_id: mov_id.to_string(),
            fecha: NaiveDate::from_ymd_opt(fecha.0, fecha.1, fecha.2).unwrap(),
            categoria_id: categoria_id.to_string(),
            moneda: "USD".to_string(),
            monto_vigente: monto.parse().unwrap(),
            es_gasto_de_grupo: false,
        }
    }

    fn catalogo_categorias_prueba() -> Vec<CategoriaJerarquica> {
        vec![
            categoria_prueba("cat-comida", "Alimentación", TipoMovimiento::Gasto, None, false),
            categoria_prueba(
                "sub-super",
                "Supermercado",
                TipoMovimiento::Gasto,
                Some("cat-comida"),
                false,
            ),
            categoria_prueba(
                "sub-rest",
                "Restaurantes",
                TipoMovimiento::Gasto,
                Some("cat-comida"),
                true,
            ),
            categoria_prueba(
                "cat-transporte",
                "Transporte",
                TipoMovimiento::Gasto,
                None,
                false,
            ),
            categoria_prueba(
                "cat-ing",
                "Salario",
                TipoMovimiento::Ingreso,
                None,
                false,
            ),
            categoria_prueba(
                "sub-ing",
                "Bono",
                TipoMovimiento::Ingreso,
                Some("cat-ing"),
                false,
            ),
        ]
    }

    #[test]
    fn padre_suma_gastos_propios_y_de_subcategorias_incluso_archivadas() {
        let categorias = catalogo_categorias_prueba();
        let (cat, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();
        assert_eq!(cat.id, "cat-comida");
        assert!(ids.contains("cat-comida"));
        assert!(ids.contains("sub-super"));
        assert!(ids.contains("sub-rest"));
        assert!(!ids.contains("cat-transporte"));

        let gastos = vec![
            gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
            gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
            gasto_prueba("m-arch", (2026, 3, 12), "sub-rest", "15.00"),
            gasto_prueba("m-otra", (2026, 3, 14), "cat-transporte", "99.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 3);
        assert_eq!(filtrados[0].movimiento_id, "m-padre");
        assert_eq!(filtrados[1].movimiento_id, "m-sub");
        assert_eq!(filtrados[2].movimiento_id, "m-arch");
    }

    #[test]
    fn subcategoria_suma_unicamente_sus_propios_gastos() {
        let categorias = catalogo_categorias_prueba();
        let (cat, ids) = ids_categoria_con_subcategorias("sub-super", &categorias).unwrap();
        assert_eq!(cat.id, "sub-super");
        assert_eq!(ids.len(), 1);
        assert!(ids.contains("sub-super"));

        let gastos = vec![
            gasto_prueba("m-padre", (2026, 3, 5), "cat-comida", "20.00"),
            gasto_prueba("m-sub", (2026, 3, 10), "sub-super", "35.00"),
            gasto_prueba("m-hermana", (2026, 3, 12), "sub-rest", "15.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 1);
        assert_eq!(filtrados[0].movimiento_id, "m-sub");
    }

    #[test]
    fn filtra_bordes_del_mes_calendario_y_excluye_monto_cero() {
        let categorias = catalogo_categorias_prueba();
        let (_, ids) = ids_categoria_con_subcategorias("cat-comida", &categorias).unwrap();

        let gastos = vec![
            gasto_prueba("m-mes-ant", (2026, 2, 28), "cat-comida", "10.00"),
            gasto_prueba("m-dia-1", (2026, 3, 1), "cat-comida", "25.00"),
            gasto_prueba("m-anulado", (2026, 3, 15), "sub-super", "0.00"),
            gasto_prueba("m-ultimo", (2026, 3, 31), "sub-super", "40.00"),
            gasto_prueba("m-mes-sig", (2026, 4, 1), "cat-comida", "50.00"),
        ];

        let mes = MesPresupuesto::desde_str("2026-03").unwrap();
        let filtrados = filtrar_gastos_de_categoria_en_mes(&gastos, mes, &ids);
        assert_eq!(filtrados.len(), 2);
        assert_eq!(filtrados[0].movimiento_id, "m-dia-1");
        assert_eq!(filtrados[1].movimiento_id, "m-ultimo");
    }

    #[test]
    fn rechaza_categorias_vacias_inexistentes_y_de_ingreso_y_convierte_a_error_dominio() {
        let categorias = catalogo_categorias_prueba();

        assert_eq!(
            ids_categoria_con_subcategorias("   ", &categorias),
            Err(ErrorGastoMensual::CategoriaVacia)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("no-existe", &categorias),
            Err(ErrorGastoMensual::CategoriaInexistente)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("cat-ing", &categorias),
            Err(ErrorGastoMensual::CategoriaDeIngreso)
        );
        assert_eq!(
            ids_categoria_con_subcategorias("sub-ing", &categorias),
            Err(ErrorGastoMensual::CategoriaDeIngreso)
        );

        let err_cat: ErrorDominio = ErrorGastoMensual::CategoriaDeIngreso.into();
        assert_eq!(err_cat.campo, "categoria");

        let err_mes: ErrorDominio = ErrorGastoMensual::MesInvalido.into();
        assert_eq!(err_mes.campo, "mes");

        let err_tasa: ErrorDominio = ErrorGastoMensual::TasaFaltante {
            origen: "EUR".to_string(),
            destino: "USD".to_string(),
            fecha: "2026-03-10".to_string(),
        }
        .into();
        assert_eq!(err_tasa.campo, "tasa");

        let err_monto: ErrorDominio = ErrorGastoMensual::DesbordamientoDecimal.into();
        assert_eq!(err_monto.campo, "monto");
    }
}
