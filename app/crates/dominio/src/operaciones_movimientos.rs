use super::*;

pub struct RegistrarMovimiento<'a> {
    pub cuenta_id: &'a str,
    pub tipo_str: &'a str,
    pub monto_str: &'a str,
    pub fecha_str: &'a str,
    pub categoria_str: &'a str,
    pub nota_opt: Option<String>,
    pub dispositivo_id: &'a str,
}

pub fn ejecutar_registrar_movimiento_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    entrada: RegistrarMovimiento<'_>,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<DetalleCuenta, ErrorDominio> {
    let RegistrarMovimiento {
        cuenta_id,
        tipo_str,
        monto_str,
        fecha_str,
        categoria_str,
        nota_opt,
        dispositivo_id,
    } = entrada;
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let proyeccion = proyectar_libro(&eventos)?;

    let cta = proyeccion
        .cuentas
        .get(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta seleccionada no existe."))?;

    // Valida el tipo
    let tipo = TipoMovimiento::desde_str(tipo_str)?;

    // Valida los decimales de la moneda de la cuenta
    let moneda = buscar_moneda_en(&cta.moneda, &proyeccion.monedas)?;
    let monto = Monto::desde_str_con_moneda(monto_str, &moneda, "monto", false)?;

    // Valida la fecha (formato YYYY-MM-DD y no futura)
    let fecha_limpia =
        validar_fecha_movimiento(fecha_str, reloj.ahora().with_timezone(&Local).date_naive())?
            .to_string();

    // Valida la categoría (no vacía, existente y del mismo tipo)
    let cat_limpia = categoria_str.trim();
    if cat_limpia.is_empty() {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "La categoría es obligatoria.",
        ));
    }
    // Ya tenemos las categorias del libro
    let arbol = &proyeccion.arbol_categorias;
    let seleccion = arbol
        .iter()
        .find(|c| !c.archivada && !c.eliminada && c.tipo == tipo && c.id == cat_limpia)
        .or_else(|| {
            arbol.iter().find(|c| {
                !c.archivada
                    && !c.eliminada
                    && c.tipo == tipo
                    && c.padre_id.is_none()
                    && c.nombre.to_lowercase() == cat_limpia.to_lowercase()
            })
        });

    let cat_nombre_oficial = match seleccion {
        Some(c) => c.nombre.clone(),
        None => {
            if proyeccion
                .categorias
                .iter()
                .any(|c| c.nombre.to_lowercase() == cat_limpia.to_lowercase())
            {
                return Err(ErrorDominio::nuevo(
                    "categoria",
                    "La categoría seleccionada no es valida para este tipo de movimiento.",
                ));
            }

            return Err(ErrorDominio::nuevo(
                "categoria",
                "La categoría seleccionada no existe.",
            ));
        }
    };
    let efecto = match tipo {
        TipoMovimiento::Ingreso => monto.cantidad(),
        TipoMovimiento::Gasto => -monto.cantidad(),
    };
    sumar_exacto(cta.saldo_actual()?, efecto)?;
    validar_efecto_subtotal(&proyeccion, &cta.moneda, efecto)?;
    match tipo {
        TipoMovimiento::Ingreso => sumar_exacto(cta.ingresos, monto.cantidad())?,
        TipoMovimiento::Gasto => sumar_exacto(cta.gastos, monto.cantidad())?,
    };
    let nota_limpia = nota_opt
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let datos = DatosMovimientoRegistrado {
        movimiento_id: ids.nuevo_id(),
        cuenta_id: cuenta_id.to_string(),
        tipo,
        monto,
        fecha: fecha_limpia,
        categoria: cat_nombre_oficial,
        categoria_id: seleccion.map(|c| c.id.clone()),
        nota: nota_limpia,
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "MovimientoRegistrado".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo guardar el movimiento."))?;

    ejecutar_obtener_detalle_cuenta(repo, cuenta_id)
}

pub fn ejecutar_registrar_movimiento<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    entrada: RegistrarMovimiento<'_>,
) -> Result<DetalleCuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_registrar_movimiento_con_puertos(repo, entrada, &reloj, &ids)
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar_corregir_movimiento_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    cuenta_id: &str,
    movimiento_id: &str,
    monto_correcto_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<DetalleCuenta, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el libro local."))?;
    let proyeccion = proyectar_libro(&eventos)?;

    let cta = proyeccion
        .cuentas
        .get(cuenta_id)
        .ok_or_else(|| ErrorDominio::nuevo("cuenta", "La cuenta indicada no existe."))?;

    // Verificar que sea un movimiento original y no un ajuste
    let (tipo_orig, monto_vigente, _cat_orig, _fecha_orig) =
        cta.originales.get(movimiento_id).ok_or_else(|| {
            ErrorDominio::nuevo(
                "movimiento",
                "Solo se pueden corregir movimientos originales, no ajustes.",
            )
        })?;

    let es_gasto_grupo = cta.gastos_de_grupo.contains(movimiento_id)
        || cta
            .movimientos
            .iter()
            .find(|m| m.id == movimiento_id)
            .and_then(|m| m.nota.as_deref())
            .unwrap_or("")
            .starts_with("[gasto-grupo]");

    if es_gasto_grupo {
        return Err(ErrorDominio::nuevo(
            "movimiento",
            "Los gastos de grupo no se pueden editar ni corregir desde el libro.",
        ));
    }

    // El monto correcto puede ser 0 (para anular un movimiento que no debió existir) o positivo
    let moneda = buscar_moneda_en(&cta.moneda, &proyeccion.monedas)?;
    let monto_correcto = Monto::desde_str_con_moneda(monto_correcto_str, &moneda, "monto", true)?;

    let nuevo_valor = monto_correcto.cantidad();

    if nuevo_valor == *monto_vigente {
        return Err(ErrorDominio::nuevo(
            "monto",
            "El monto correcto indicado es igual al monto vigente actual.",
        ));
    }

    // Calcular efecto sobre el saldo según el tipo original:
    // - Si era Ingreso: efecto anterior = +monto_vigente, nuevo = +nuevo_valor => diferencia = nuevo_valor - monto_vigente
    // - Si era Gasto:   efecto anterior = -monto_vigente, nuevo = -nuevo_valor => diferencia = monto_vigente - nuevo_valor
    let diferencia = match tipo_orig {
        TipoMovimiento::Ingreso => sumar_exacto(nuevo_valor, -*monto_vigente)?,
        TipoMovimiento::Gasto => sumar_exacto(*monto_vigente, -nuevo_valor)?,
    };

    sumar_exacto(cta.ajustes, diferencia)?;
    sumar_exacto(cta.saldo_actual()?, diferencia)?;
    validar_efecto_subtotal(&proyeccion, &cta.moneda, diferencia)?;
    let hoy_str = reloj
        .ahora()
        .with_timezone(&Local)
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();

    let dec = moneda.decimales as usize;

    let nota = format!(
        "Ajuste de corrección (monto anterior: {:.*}, monto correcto: {:.*})",
        dec, monto_vigente, dec, nuevo_valor
    );

    let datos = DatosMovimientoCorregido {
        ajuste_id: ids.nuevo_id(),
        movimiento_original_id: movimiento_id.to_string(),
        cuenta_id: cuenta_id.to_string(),
        monto_correcto,
        diferencia,
        fecha: hoy_str,
        nota,
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "MovimientoCorregido".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo registrar la corrección."))?;

    ejecutar_obtener_detalle_cuenta(repo, cuenta_id)
}

pub fn ejecutar_corregir_movimiento<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    cuenta_id: &str,
    movimiento_id: &str,
    monto_correcto_str: &str,
    dispositivo_id: &str,
) -> Result<DetalleCuenta, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id(), repo.nuevo_id()]);
    ejecutar_corregir_movimiento_con_puertos(
        repo,
        cuenta_id,
        movimiento_id,
        monto_correcto_str,
        dispositivo_id,
        &reloj,
        &ids,
    )
}
