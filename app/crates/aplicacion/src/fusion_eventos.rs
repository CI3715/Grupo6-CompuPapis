//! Preparación de una fusión sin dependencias de SQLite ni de Tauri.
use std::collections::HashMap;

use cuentas_claras_dominio::{
    ErrorDominio, EventoLibro, EventoRechazado, ResultadoFusion, estado_resoluciones_gastos,
    eventos_equivalentes, servidor_id_de_gasto_de_grupo, validar_proyeccion_eventos,
};

pub(crate) const DETALLE_RESOLUCION: &str = " No se pudo aplicar la resolución: ";
pub(crate) const CONFLICTO_NO_RESOLUBLE: &str =
    " Este conflicto no se resuelve solo eligiendo una cuenta.";

// Revisamos que lo unico que cambie sea la cuenta del gasto
pub(crate) fn servidor_del_conflicto(a: &EventoLibro, b: &EventoLibro) -> Option<String> {
    let servidor_id = servidor_id_de_gasto_de_grupo(a)?;

    if servidor_id_de_gasto_de_grupo(b)? != servidor_id {
        return None;
    }

    let mut datos_a: serde_json::Value = serde_json::from_str(&a.datos_json).ok()?;
    let datos_b: serde_json::Value = serde_json::from_str(&b.datos_json).ok()?;

    if datos_a.get("cuenta_id")? == datos_b.get("cuenta_id")? {
        return None;
    }

    datos_a
        .as_object_mut()?
        .insert("cuenta_id".into(), datos_b.get("cuenta_id")?.clone());

    if datos_a == datos_b {
        Some(servidor_id)
    } else {
        None
    }
}

pub(crate) fn actualizar_estado_conflicto(
    rechazo: &mut EventoRechazado,
    estado: Option<&Result<(), String>>,
) {
    rechazo.resuelto = false;

    match estado {
        Some(Ok(())) => rechazo.resuelto = true,
        Some(Err(motivo)) => {
            rechazo.motivo.push_str(DETALLE_RESOLUCION);
            rechazo.motivo.push_str(motivo);
        }
        None => {}
    }
}

/// Prepara los eventos nuevos y el informe; el adaptador debe guardarlos atómicamente.
pub fn preparar_fusion(
    existentes: &[EventoLibro],
    entrantes: &[EventoLibro],
) -> Result<(Vec<EventoLibro>, ResultadoFusion), ErrorDominio> {
    let mut libro = existentes.to_vec();
    libro.extend(cuentas_claras_dominio::fijaciones_faltantes(existentes)?);
    let mut posiciones: HashMap<String, usize> = libro
        .iter()
        .enumerate()
        .map(|(i, evento)| (evento.id.clone(), i))
        .collect();
    let mut resultado = ResultadoFusion::default();
    // (posición en `rechazados`, gasto del servidor) de los conflictos de gastos de grupo.
    let mut conflictos_gasto: Vec<(usize, String)> = Vec::new();
    for evento in entrantes {
        cuentas_claras_dominio::validar_datos_evento_e9(evento)?;
        if let Some(&indice) = posiciones.get(&evento.id) {
            if eventos_equivalentes(&libro[indice], evento) {
                resultado.ya_existian += 1;
            } else {
                let motivo = if evento.tipo == "ValoracionGastoFijada"
                    && libro[indice].tipo == "ValoracionGastoFijada"
                {
                    "El gasto tiene otra valoracion en este dispositivo; se conservo la local."
                } else if evento.tipo == "ValoracionIngresoFijada"
                    && libro[indice].tipo == "ValoracionIngresoFijada"
                {
                    "El ingreso tiene otra valoracion en este dispositivo; se conservo la local."
                } else if evento.tipo == "GastoDeGrupoAplicado"
                    && libro[indice].tipo == "GastoDeGrupoAplicado"
                {
                    "El mismo gasto de grupo tiene datos distintos en ambos dispositivos. Revisa las cuentas elegidas; se conservó el movimiento local."
                } else {
                    "El identificador ya existe en el libro con un contenido distinto."
                };
                resultado.rechazados.push(EventoRechazado {
                    evento_id: evento.id.clone(),
                    motivo: motivo.to_string(),
                    resuelto: false,
                    tipo: evento.tipo.clone(),
                });
                let pos = resultado.rechazados.len() - 1;
                if let Some(servidor_id) = servidor_del_conflicto(&libro[indice], evento) {
                    conflictos_gasto.push((pos, servidor_id));
                } else if evento.tipo == "GastoDeGrupoAplicado" {
                    resultado.rechazados[pos]
                        .motivo
                        .push_str(CONFLICTO_NO_RESOLUBLE);
                }
            }
            continue;
        }
        posiciones.insert(evento.id.clone(), libro.len());
        libro.push(evento.clone());
        resultado.nuevos += 1;
    }
    // Revisamos las resoluciones luego de recibir todos los eventos
    if !conflictos_gasto.is_empty() {
        let estados = estado_resoluciones_gastos(&libro)?;

        for (posicion, servidor_id) in conflictos_gasto {
            actualizar_estado_conflicto(
                &mut resultado.rechazados[posicion],
                estados.get(&servidor_id),
            );
        }
    }
    if libro.len() > existentes.len() {
        validar_proyeccion_eventos(&libro)?;
    }
    let fijaciones = cuentas_claras_dominio::fijaciones_faltantes(&libro)?;
    libro.extend(fijaciones);

    let nuevos = libro.split_off(existentes.len());
    Ok((nuevos, resultado))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evento(tipo: &str, datos: &str) -> EventoLibro {
        EventoLibro {
            id: "id-compartido".into(),
            tipo: tipo.into(),
            momento_registro: chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                .unwrap()
                .to_utc(),
            dispositivo_origen: "servidor".into(),
            datos_json: datos.into(),
        }
    }

    #[test]
    fn duplicado_equivalente_no_genera_eventos_nuevos() {
        let original = evento("GastoDeGrupoAplicado", r#"{"cuenta_id":"a"}"#);
        let (nuevos, informe) = preparar_fusion(
            std::slice::from_ref(&original),
            std::slice::from_ref(&original),
        )
        .unwrap();
        assert!(nuevos.is_empty());
        assert_eq!(informe.ya_existian, 1);
        assert!(informe.rechazados.is_empty());
    }

    #[test]
    fn cuentas_distintas_informan_conflicto_sin_modificar_el_original() {
        let original = evento("GastoDeGrupoAplicado", r#"{"cuenta_id":"a"}"#);
        let entrante = evento("GastoDeGrupoAplicado", r#"{"cuenta_id":"b"}"#);
        let existentes = vec![original.clone()];
        let (nuevos, informe) = preparar_fusion(&existentes, &[entrante]).unwrap();
        assert!(nuevos.is_empty());
        assert_eq!(existentes, vec![original]);
        assert_eq!(informe.rechazados.len(), 1);
        assert!(informe.rechazados[0].motivo.contains("cuentas elegidas"));
    }
}
