use crate::consultas_informes::{
    consultar_evolucion_mensual_filtrada, consultar_gastos_por_categoria_filtrados,
    consultar_saldos_mensuales_filtrados,
};
use chrono::NaiveDate;
use cuentas_claras_dominio::{
    CierreSaldosMensual, ErrorDominio, EstadoPresupuesto, Monto, PresupuestoEnInforme,
    RepositorioEventos, ResultadoAvancePresupuesto, SubtotalMoneda, TasaFaltanteGasto,
    TasaFaltanteInforme, TotalesEvolucion,
};

struct Csv {
    texto: String,
    filtros: [String; 4],
}

pub(crate) fn texto_seguro(texto: &str) -> String {
    let inicio = texto.trim_start_matches(|c: char| c.is_whitespace() || c.is_control());

    if matches!(inicio.chars().next(), Some('=' | '+' | '-' | '@'))
        || matches!(texto.chars().next(), Some('\t' | '\r' | '\n'))
    {
        format!("'{texto}")
    } else {
        texto.to_string()
    }
}

pub(crate) fn escribir_fila(csv: &mut String, campos: &[&str]) {
    for (i, campo) in campos.iter().enumerate() {
        if i > 0 {
            csv.push(';');
        }

        csv.push('"');
        csv.push_str(&campo.replace('"', "\"\""));
        csv.push('"');
    }

    csv.push_str("\r\n");
}

impl Csv {
    fn nuevo(
        desde: &str,
        hasta: &str,
        cuenta: Option<&str>,
        base: &str,
        columnas: &[&str],
    ) -> Self {
        // Guardamos las fechas y la cuenta en cada fila del archivo
        let mut texto = String::from("\u{feff}");
        let mut cabecera = vec!["desde", "hasta", "cuenta_filtro", "moneda_base"];

        cabecera.extend_from_slice(columnas);
        escribir_fila(&mut texto, &cabecera);

        Self {
            texto,
            filtros: [
                desde.trim().into(),
                hasta.trim().into(),
                texto_seguro(cuenta.unwrap_or("Todas")),
                base.into(),
            ],
        }
    }

    fn fila(&mut self, campos: &[&str]) {
        let mut fila: Vec<&str> = self.filtros.iter().map(String::as_str).collect();

        fila.extend_from_slice(campos);
        escribir_fila(&mut self.texto, &fila);
    }
}

fn valor(monto: Option<impl ToString>) -> String {
    // Si falta una tasa no ponemos un 0 en su lugar
    monto.map(|m| m.to_string()).unwrap_or_default()
}

fn estado(hay_datos: bool, calculado: bool) -> &'static str {
    if !hay_datos {
        "sin_datos"
    } else if !calculado {
        "tasa_faltante"
    } else {
        "calculado"
    }
}

fn avisos(tasas: &[TasaFaltanteInforme]) -> String {
    tasas
        .iter()
        .map(|t| format!("{} -> {} ({})", t.origen, t.destino, t.fecha))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn avisos_gastos(tasas: &[TasaFaltanteGasto]) -> String {
    tasas
        .iter()
        .map(|t| format!("{} -> {} ({})", t.origen, t.destino, t.fecha))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn agregar_cierre(csv: &mut Csv, cierre: &CierreSaldosMensual) {
    let fecha = cierre.fecha.to_string();
    let v = &cierre.valoracion;

    csv.fila(&[
        "total",
        &fecha,
        "",
        "",
        "",
        "",
        &valor(v.total_en_base),
        "",
        "",
        "",
        estado(!cierre.cuentas.is_empty(), v.total_en_base.is_some()),
        &avisos(&v.tasas_faltantes),
    ]);

    // Dejamos el saldo original de cada cuenta y su valor en la base
    for cta in &cierre.cuentas {
        let convertido = v.por_cuenta.get(&cta.cuenta_id).copied().flatten();

        csv.fila(&[
            "cuenta",
            &fecha,
            &texto_seguro(&cta.cuenta_id),
            &texto_seguro(&cta.nombre),
            &cta.moneda,
            &cta.saldo.to_string(),
            &valor(convertido),
            "",
            "",
            "",
            estado(true, convertido.is_some()),
            "",
        ]);
    }

    // Dejamos tambien el subtotal y la tasa que se uso por moneda
    for (moneda, dato) in &v.por_moneda {
        let tasa = dato.tasa.as_ref();

        let sentido = if tasa.is_none() {
            ""
        } else if dato.inversa {
            "inversa"
        } else {
            "directa"
        };

        csv.fila(&[
            "moneda",
            &fecha,
            "",
            "",
            moneda,
            &dato.saldo.to_string(),
            &valor(dato.en_base),
            &valor(tasa.map(|t| t.valor)),
            tasa.map(|t| t.fecha.as_str()).unwrap_or(""),
            sentido,
            estado(true, dato.en_base.is_some()),
            "",
        ]);
    }
}

fn montos(t: Option<&TotalesEvolucion>) -> [String; 3] {
    match t {
        Some(t) => [
            t.ingresos.to_string(),
            t.gastos.to_string(),
            t.neto.to_string(),
        ],
        None => Default::default(),
    }
}

fn agregar_gasto(
    csv: &mut Csv,
    etiqueta: [&str; 4],
    total: Option<&Monto>,
    cantidad: usize,
    subtotales: &[SubtotalMoneda],
    faltantes: &[TasaFaltanteGasto],
) {
    let [tipo, id, categoria, subcategoria] = etiqueta;

    let id = texto_seguro(id);
    let categoria = texto_seguro(categoria);
    let subcategoria = texto_seguro(subcategoria);

    csv.fila(&[
        tipo,
        "",
        &id,
        &categoria,
        &subcategoria,
        "",
        "",
        &valor(total.map(|m| m.cantidad())),
        &cantidad.to_string(),
        "",
        "",
        "",
        estado(cantidad > 0, total.is_some()),
        &avisos_gastos(faltantes),
    ]);

    // Aunque falte una tasa podemos guardar los gastos en su moneda original
    for dato in subtotales {
        csv.fila(&[
            "subtotal_moneda",
            "",
            &id,
            &categoria,
            &subcategoria,
            &dato.codigo,
            &dato.subtotal,
            "",
            "",
            "",
            "",
            "",
            "original",
            "",
        ]);
    }
}

fn agregar_avance(csv: &mut Csv, etiqueta: [&str; 3], presupuesto: Option<&PresupuestoEnInforme>) {
    let Some(p) = presupuesto else {
        return;
    };

    let [id, categoria, subcategoria] = etiqueta;

    let (estado, gastado, moneda, faltantes) = match &p.resultado {
        ResultadoAvancePresupuesto::Calculado {
            estado,
            gastado_en_base,
            ..
        } => {
            let estado = match estado {
                EstadoPresupuesto::EnOrden => "normal",
                EstadoPresupuesto::CercaDelLimite => "riesgo",
                EstadoPresupuesto::Excedido => "excedido",
            };

            (
                estado,
                gastado_en_base.cantidad().to_string(),
                gastado_en_base.moneda(),
                String::new(),
            )
        }

        ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes, ..
        } => (
            "tasa_faltante",
            String::new(),
            "",
            avisos_gastos(tasas_faltantes),
        ),
    };

    csv.fila(&[
        "avance_presupuesto",
        "",
        &texto_seguro(id),
        &texto_seguro(categoria),
        &texto_seguro(subcategoria),
        moneda,
        &gastado,
        "",
        "",
        &p.limite.cantidad().to_string(),
        p.limite.moneda(),
        &p.umbral_aviso.to_string(),
        estado,
        &faltantes,
    ]);
}

pub fn generar_csv<R: RepositorioEventos>(
    repo: &R,
    tipo: &str,
    desde: &str,
    hasta: &str,
    cuenta: Option<&str>,
    hoy: NaiveDate,
) -> Result<String, ErrorDominio> {
    let cuenta = cuenta.map(str::trim).filter(|id| !id.is_empty());

    // Usamos las consultas de los informes sin volver a calcular los montos
    let csv = match tipo {
        "patrimonio" => {
            let datos =
                consultar_saldos_mensuales_filtrados(repo, Some(desde), Some(hasta), cuenta, hoy)?;

            let mut csv = Csv::nuevo(
                desde,
                hasta,
                cuenta,
                &datos.moneda_base,
                &[
                    "tipo",
                    "fecha",
                    "cuenta_id",
                    "cuenta",
                    "moneda",
                    "saldo",
                    "valor_en_base",
                    "tasa",
                    "fecha_tasa",
                    "sentido_tasa",
                    "estado",
                    "avisos",
                ],
            );

            for cierre in &datos.cierres {
                agregar_cierre(&mut csv, cierre);
            }

            // Si el mes no ha terminado guardamos tambien el saldo del ultimo dia consultado
            if datos.cierres.last().map(|m| m.fecha) != Some(datos.saldo_al_final.fecha) {
                agregar_cierre(&mut csv, &datos.saldo_al_final);
            }

            csv
        }

        "evolucion" => {
            let datos =
                consultar_evolucion_mensual_filtrada(repo, Some(desde), Some(hasta), cuenta, hoy)?;

            let mut csv = Csv::nuevo(
                desde,
                hasta,
                cuenta,
                &datos.moneda_base,
                &[
                    "tipo",
                    "mes",
                    "desde_mes",
                    "hasta_mes",
                    "moneda",
                    "ingresos",
                    "gastos",
                    "neto",
                    "movimientos",
                    "estado",
                    "avisos",
                ],
            );

            let [ing, gas, neto] = montos(datos.totales_en_base.as_ref());

            let cantidad: usize = datos.meses.iter().map(|m| m.cantidad_movimientos).sum();

            let faltantes = datos
                .meses
                .iter()
                .map(|m| avisos(&m.tasas_faltantes))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" | ");

            csv.fila(&[
                "total",
                "",
                "",
                "",
                &datos.moneda_base,
                &ing,
                &gas,
                &neto,
                &cantidad.to_string(),
                estado(cantidad > 0, datos.totales_en_base.is_some()),
                &faltantes,
            ]);

            for mes in &datos.meses {
                let [ing, gas, neto] = montos(mes.totales_en_base.as_ref());
                let d = mes.desde.to_string();
                let h = mes.hasta.to_string();

                csv.fila(&[
                    "mes",
                    &mes.mes,
                    &d,
                    &h,
                    &datos.moneda_base,
                    &ing,
                    &gas,
                    &neto,
                    &mes.cantidad_movimientos.to_string(),
                    estado(mes.cantidad_movimientos > 0, mes.totales_en_base.is_some()),
                    &avisos(&mes.tasas_faltantes),
                ]);

                // Mostramos por separado los montos que aun estan en su moneda original
                for (moneda, t) in &mes.por_moneda {
                    csv.fila(&[
                        "moneda",
                        &mes.mes,
                        &d,
                        &h,
                        moneda,
                        &t.ingresos.to_string(),
                        &t.gastos.to_string(),
                        &t.neto.to_string(),
                        "",
                        "original",
                        "",
                    ]);
                }
            }

            csv
        }

        "gastos" => {
            let datos = consultar_gastos_por_categoria_filtrados(
                repo,
                Some(desde),
                Some(hasta),
                cuenta,
                hoy,
            )?;

            let informe = &datos.informe;

            let mut csv = Csv::nuevo(
                desde,
                hasta,
                cuenta,
                &informe.moneda_base,
                &[
                    "tipo",
                    "mes",
                    "categoria_id",
                    "categoria",
                    "subcategoria",
                    "moneda",
                    "gasto_original",
                    "gasto_en_base",
                    "cantidad_gastos",
                    "limite",
                    "moneda_limite",
                    "umbral_aviso",
                    "estado",
                    "avisos",
                ],
            );

            agregar_gasto(
                &mut csv,
                ["total", "", "", ""],
                informe.total_general_en_base.as_ref(),
                informe.cantidad_gastos,
                &informe.subtotales_generales_por_moneda,
                &informe.tasas_faltantes,
            );

            for cat in &informe.categorias {
                agregar_gasto(
                    &mut csv,
                    ["categoria", &cat.categoria_id, &cat.categoria_nombre, ""],
                    cat.total_en_base.as_ref(),
                    cat.cantidad_gastos,
                    &cat.subtotales_por_moneda,
                    &cat.tasas_faltantes,
                );

                agregar_avance(
                    &mut csv,
                    [&cat.categoria_id, &cat.categoria_nombre, ""],
                    cat.presupuesto.as_ref(),
                );

                // Cada subcategoria queda con el nombre de la categoria a la que pertenece
                for sub in &cat.subcategorias {
                    agregar_gasto(
                        &mut csv,
                        [
                            "subcategoria",
                            &sub.categoria_id,
                            &cat.categoria_nombre,
                            &sub.categoria_nombre,
                        ],
                        sub.total_en_base.as_ref(),
                        sub.cantidad_gastos,
                        &sub.subtotales_por_moneda,
                        &sub.tasas_faltantes,
                    );

                    agregar_avance(
                        &mut csv,
                        [
                            &sub.categoria_id,
                            &cat.categoria_nombre,
                            &sub.categoria_nombre,
                        ],
                        sub.presupuesto.as_ref(),
                    );
                }
            }

            // Los limites mensuales son del presupuesto completo, no de una sola cuenta
            for mes in &datos.limites_por_mes {
                for p in &mes.presupuestos {
                    csv.fila(&[
                        "limite_mensual",
                        &mes.mes,
                        &texto_seguro(&p.categoria_id),
                        &texto_seguro(&p.categoria_nombre),
                        "",
                        "",
                        "",
                        "",
                        "",
                        &p.monto.cantidad().to_string(),
                        p.monto.moneda(),
                        &p.umbral_aviso.to_string(),
                        "limite_global",
                        "",
                    ]);
                }
            }

            csv
        }

        _ => {
            return Err(ErrorDominio::nuevo(
                "informe",
                "Selecciona un informe valido.",
            ));
        }
    };

    Ok(csv.texto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_respeta_comillas_y_montos() {
        let mut csv = String::new();

        escribir_fila(
            &mut csv,
            &[
                "Alimentación; casa",
                "Dijo \"hola\"",
                "-15.50",
                "",
                &texto_seguro("=1+1"),
            ],
        );

        assert_eq!(
            csv,
            "\"Alimentación; casa\";\"Dijo \"\"hola\"\"\";\"-15.50\";\"\";\"'=1+1\"\r\n"
        );
    }
}
