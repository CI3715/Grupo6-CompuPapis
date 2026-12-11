use super::*;

pub use crate::consultas_gastos::GastoVigenteLibro;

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
pub fn extraer_gastos_vigentes_desde_eventos(
    eventos: &[EventoLibro],
) -> Result<Vec<GastoVigenteLibro>, ErrorDominio> {
    // Valida la consistencia completa del libro antes de extraer gastos.
    let libro = proyectar_libro(eventos)?;

    let mut eventos_vistos: HashSet<String> = HashSet::new();
    let mut eventos_servidor_vistos: HashSet<String> = HashSet::new();
    let mut gastos: Vec<GastoVigenteLibro> = Vec::new();
    let mut indices_grupo_por_servidor: HashMap<String, usize> = HashMap::new();
    let mut resoluciones: HashMap<String, String> = HashMap::new();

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
                        cuenta_id: d.cuenta_id,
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
                        cuenta_id: h.cuenta_id,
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
                            gasto.monto_vigente =
                                sumar_exacto(gasto.monto_vigente, -h.monto_ajuste)?;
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
                indices_grupo_por_servidor.insert(d.evento_servidor_id, gastos.len());
                gastos.push(GastoVigenteLibro {
                    movimiento_id: d.movimiento_id,
                    cuenta_id: d.cuenta_id,
                    fecha,
                    categoria_id,
                    moneda: d.monto.moneda().to_string(),
                    monto_vigente: d.monto.cantidad(),
                    es_gasto_de_grupo: true,
                });
            }
            "GastoDeGrupoCuentaResuelta" => {
                let r: DatosGastoDeGrupoCuentaResuelta =
                    serde_json::from_str(&ev.datos_json).map_err(|_| error_libro())?;
                // Los eventos vienen en orden determinista: la última resolución prevalece.
                resoluciones.insert(r.evento_servidor_id, r.cuenta_id);
            }
            _ => {}
        }
    }

    // Aplica cada resolución solo si la cuenta destino existe y comparte moneda.
    for (servidor_id, destino_id) in resoluciones {
        let idx = match indices_grupo_por_servidor.get(&servidor_id) {
            Some(i) => *i,
            None => continue,
        };
        let gasto = &mut gastos[idx];
        if gasto.cuenta_id == destino_id {
            continue;
        }
        let destino_valido = match libro.cuentas.get(&destino_id) {
            Some(cuenta) => gasto.moneda == cuenta.moneda,
            None => false,
        };
        if destino_valido {
            gasto.cuenta_id = destino_id;
        }
    }

    Ok(gastos)
}
