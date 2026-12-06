//! Preparación de una fusión sin dependencias de SQLite ni de Tauri.
use std::collections::HashMap;

use cuentas_claras_dominio::{
    ErrorDominio, EventoLibro, EventoRechazado, ResultadoFusion, eventos_equivalentes,
    gasto_de_grupo_tiene_resolucion, servidor_id_de_gasto_de_grupo, validar_proyeccion_eventos,
};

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
                if let Some(servidor_id) = servidor_id_de_gasto_de_grupo(evento) {
                    conflictos_gasto.push((resultado.rechazados.len() - 1, servidor_id));
                }
            }
            continue;
        }
        posiciones.insert(evento.id.clone(), libro.len());
        libro.push(evento.clone());
        resultado.nuevos += 1;
    }
    // La resolución puede venir en el mismo lote que el conflicto: se revisa al final.
    for (posicion, servidor_id) in conflictos_gasto {
        if gasto_de_grupo_tiene_resolucion(&libro, &servidor_id) {
            resultado.rechazados[posicion].resuelto = true;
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
