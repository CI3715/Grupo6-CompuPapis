//! Casos de uso locales para sugerencias automáticas y categoría personal de grupos (Entrega 9).
use cuentas_claras_dominio::{
    CategoriaJerarquica, EntradaHistorial, ErrorDominio, IndiceHistorialSugerencias,
    OrigenSugerencia, RepositorioEventos, SugerenciaCategoria, TipoMovimiento,
    normalizar_nombre_categoria, proyectar_categorias, sugerir_categoria,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

/// Categoría aplicada por defecto a las partes de grupo cuando el usuario no eligió ninguna.
pub const CATEGORIA_GRUPO_POR_DEFECTO: &str = "Otros gastos";

/// Puerto de persistencia local para la categoría personal configurada en cada grupo.
pub trait RepositorioCategoriaGrupo {
    fn obtener_categoria_grupo(&self, grupo_id: &str) -> Result<Option<String>, String>;
    fn guardar_categoria_grupo(&self, grupo_id: &str, categoria: &str) -> Result<(), String>;
    fn limpiar_categoria_grupo(&self, grupo_id: &str) -> Result<(), String>;
}

/// Respuesta serializable alineada con el contrato de la interfaz (Entrega 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SugerenciaRespuesta {
    pub categoria_id: String,
    pub categoria_valor: String,
    pub etiqueta: String,
    pub categoria_padre: Option<String>,
    pub motivo: String,
    pub origen: String,
}

impl From<SugerenciaCategoria> for SugerenciaRespuesta {
    fn from(s: SugerenciaCategoria) -> Self {
        let categoria_padre = s.ruta.split_once(" › ").map(|(p, _)| p.to_string());
        let origen = match s.origen {
            OrigenSugerencia::HistorialExacto => "historial_exacto",
            OrigenSugerencia::HistorialPalabras => "historial_palabras",
            OrigenSugerencia::DiccionarioFabrica | OrigenSugerencia::CatalogoUsuario => {
                "diccionario"
            }
        }
        .to_string();
        Self {
            categoria_id: s.categoria_id,
            categoria_valor: s.ruta.clone(),
            etiqueta: s.ruta,
            categoria_padre,
            motivo: s.motivo,
            origen,
        }
    }
}

/// Calcula la sugerencia a partir de un historial y catálogo ya cargados.
pub fn sugerir_categoria_con_catalogo(
    texto: &str,
    historial: &[EntradaHistorial],
    categorias: &[CategoriaJerarquica],
) -> Option<SugerenciaRespuesta> {
    sugerir_categoria(texto, historial, categorias).map(SugerenciaRespuesta::from)
}

/// Proyección local descartable, reconstruible a partir de los eventos del libro.
pub struct DatosSugerencias {
    indice: IndiceHistorialSugerencias,
}

impl DatosSugerencias {
    pub fn desde_eventos(
        eventos: &[cuentas_claras_dominio::EventoLibro],
    ) -> Result<Self, ErrorDominio> {
        let categorias = proyectar_categorias(eventos)?;
        let indice = IndiceHistorialSugerencias::desde_eventos(eventos, categorias);
        Ok(Self { indice })
    }
}

/// Puerto de lectura que entrega un catálogo y un historial de la misma versión del libro.
pub trait RepositorioSugerencias {
    fn datos_sugerencias(&self) -> Result<Arc<DatosSugerencias>, ErrorDominio>;
}

/// Caso de uso: sugiere una categoría de gasto para un registro manual, sin modificar el libro.
pub fn sugerir_categoria_para_gasto(
    repo: &impl RepositorioSugerencias,
    texto: &str,
) -> Result<Option<SugerenciaRespuesta>, ErrorDominio> {
    if texto.trim().is_empty() {
        return Ok(None);
    }
    let datos = repo.datos_sugerencias()?;
    Ok(datos.indice.sugerir(texto).map(SugerenciaRespuesta::from))
}

fn etiqueta_categoria_activa(
    cat: &CategoriaJerarquica,
    padres: &HashMap<&str, &CategoriaJerarquica>,
) -> Option<String> {
    if cat.tipo != TipoMovimiento::Gasto || cat.archivada || cat.eliminada {
        return None;
    }
    match cat.padre_id.as_deref() {
        None => Some(cat.nombre.clone()),
        Some(pid) => padres
            .get(pid)
            .map(|padre| format!("{} › {}", padre.nombre, cat.nombre)),
    }
}

fn resolver_categoria_gasto_activa(
    categorias: &[CategoriaJerarquica],
    seleccion: &str,
) -> Option<String> {
    let limpia = seleccion.trim();
    if limpia.is_empty() {
        return None;
    }
    let padres: HashMap<&str, &CategoriaJerarquica> = categorias
        .iter()
        .filter(|c| {
            c.tipo == TipoMovimiento::Gasto && c.padre_id.is_none() && !c.archivada && !c.eliminada
        })
        .map(|c| (c.id.as_str(), c))
        .collect();

    // 1. Coincidencia por identificador estable
    if let Some(cat) = categorias.iter().find(|c| c.id == limpia) {
        return etiqueta_categoria_activa(cat, &padres);
    }

    let buscada_norm = normalizar_nombre_categoria(limpia);

    // 2. Coincidencia por ruta "Padre › Subcategoría"
    if let Some((padre_txt, sub_txt)) = limpia.split_once('›') {
        let p_norm = normalizar_nombre_categoria(padre_txt);
        let s_norm = normalizar_nombre_categoria(sub_txt);
        for cat in categorias {
            if let Some(pid) = cat.padre_id.as_deref()
                && let Some(padre) = padres.get(pid)
                && !cat.archivada
                && !cat.eliminada
                && cat.tipo == TipoMovimiento::Gasto
                && normalizar_nombre_categoria(&padre.nombre) == p_norm
                && normalizar_nombre_categoria(&cat.nombre) == s_norm
            {
                return Some(format!("{} › {}", padre.nombre, cat.nombre));
            }
        }
    }

    // 3. Coincidencia por nombre en categoría de primer nivel
    if let Some(cat) = categorias.iter().find(|c| {
        c.tipo == TipoMovimiento::Gasto
            && c.padre_id.is_none()
            && !c.archivada
            && !c.eliminada
            && normalizar_nombre_categoria(&c.nombre) == buscada_norm
    }) {
        return Some(cat.nombre.clone());
    }

    // 4. Coincidencia por nombre en subcategoría activa
    for cat in categorias {
        if let Some(etiqueta) = etiqueta_categoria_activa(cat, &padres)
            && normalizar_nombre_categoria(&cat.nombre) == buscada_norm
        {
            return Some(etiqueta);
        }
    }

    None
}

/// Caso de uso: obtiene la categoría elegida para un grupo (`None` si usa «Otros gastos»).
pub fn obtener_categoria_grupo<R>(repo: &R, grupo_id: &str) -> Result<Option<String>, ErrorDominio>
where
    R: RepositorioEventos + RepositorioCategoriaGrupo,
{
    let grupo = grupo_id.trim();
    if grupo.is_empty() {
        return Err(ErrorDominio::nuevo(
            "grupo",
            "Los datos del grupo son inválidos.",
        ));
    }
    let Some(elegida) = repo.obtener_categoria_grupo(grupo).map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudo leer la categoría del grupo.")
    })?
    else {
        return Ok(None);
    };
    if normalizar_nombre_categoria(&elegida)
        == normalizar_nombre_categoria(CATEGORIA_GRUPO_POR_DEFECTO)
    {
        return Ok(None);
    }
    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron cargar las categorías.")
    })?;
    let categorias = proyectar_categorias(&eventos)?;
    Ok(resolver_categoria_gasto_activa(&categorias, &elegida))
}

/// Caso de uso: devuelve la categoría efectiva para las partes futuras de un grupo.
pub fn categoria_efectiva_grupo<R>(repo: &R, grupo_id: &str) -> Result<String, ErrorDominio>
where
    R: RepositorioEventos + RepositorioCategoriaGrupo,
{
    Ok(obtener_categoria_grupo(repo, grupo_id)?
        .unwrap_or_else(|| CATEGORIA_GRUPO_POR_DEFECTO.to_string()))
}

/// Identificador estable de la categoría elegida; None conserva el formato previo por defecto.
pub fn id_categoria_efectiva_grupo<R>(
    repo: &R,
    grupo_id: &str,
) -> Result<Option<String>, ErrorDominio>
where
    R: RepositorioEventos + RepositorioCategoriaGrupo,
{
    let Some(elegida) = obtener_categoria_grupo(repo, grupo_id)? else {
        return Ok(None);
    };
    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron cargar las categorías.")
    })?;
    let categorias = proyectar_categorias(&eventos)?;
    let guardada = repo.obtener_categoria_grupo(grupo_id).map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudo leer la categoría del grupo.")
    })?;
    Ok(id_categoria_con_etiqueta(
        &categorias,
        guardada.as_deref(),
        &elegida,
    ))
}

pub fn categoria_grupo_con_catalogo(
    categorias: &[CategoriaJerarquica],
    guardada: Option<&str>,
) -> (String, Option<String>) {
    let defecto = CATEGORIA_GRUPO_POR_DEFECTO.to_string();

    // Si no eligio una categoria dejamos Otros gastos
    let guardada = match guardada {
        Some(c) => c,
        None => return (defecto, None),
    };

    if normalizar_nombre_categoria(guardada) == normalizar_nombre_categoria(&defecto) {
        return (defecto, None);
    }

    // Buscamos la categoria entre las que ya cargamos
    let elegida = match resolver_categoria_gasto_activa(categorias, guardada) {
        Some(c) => c,
        None => return (defecto, None),
    };

    let id = id_categoria_con_etiqueta(categorias, Some(guardada), &elegida);
    (elegida, id)
}

fn id_categoria_con_etiqueta(
    categorias: &[CategoriaJerarquica],
    guardada: Option<&str>,
    elegida: &str,
) -> Option<String> {
    let padres: HashMap<&str, &CategoriaJerarquica> = categorias
        .iter()
        .filter(|c| {
            c.tipo == TipoMovimiento::Gasto && c.padre_id.is_none() && !c.archivada && !c.eliminada
        })
        .map(|c| (c.id.as_str(), c))
        .collect();

    // Primero buscamos el id y si no lo tenemos usamos la etiqueta
    categorias
        .iter()
        .find(|c| {
            guardada == Some(c.id.as_str()) && etiqueta_categoria_activa(c, &padres).is_some()
        })
        .or_else(|| {
            categorias
                .iter()
                .find(|c| etiqueta_categoria_activa(c, &padres).as_deref() == Some(elegida))
        })
        .map(|c| c.id.clone())
}

/// Caso de uso: configura o restablece la categoría personal de un grupo para partes futuras.
/// Pasar `None` o «Otros gastos» restablece el valor por defecto sin alterar partes ya aplicadas.
pub fn elegir_categoria_grupo<R>(
    repo: &R,
    grupo_id: &str,
    categoria: Option<&str>,
) -> Result<Option<String>, ErrorDominio>
where
    R: RepositorioEventos + RepositorioCategoriaGrupo,
{
    let grupo = grupo_id.trim();
    if grupo.is_empty() {
        return Err(ErrorDominio::nuevo(
            "grupo",
            "Los datos del grupo son inválidos.",
        ));
    }
    let limpia = categoria.map(str::trim).unwrap_or("");
    if limpia.is_empty()
        || normalizar_nombre_categoria(limpia)
            == normalizar_nombre_categoria(CATEGORIA_GRUPO_POR_DEFECTO)
    {
        repo.limpiar_categoria_grupo(grupo).map_err(|_| {
            ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudo actualizar la categoría del grupo.",
            )
        })?;
        return Ok(None);
    }

    let eventos = repo.obtener_eventos().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron cargar las categorías.")
    })?;
    let categorias = proyectar_categorias(&eventos)?;
    let oficial = resolver_categoria_gasto_activa(&categorias, limpia).ok_or_else(|| {
        ErrorDominio::nuevo(
            "categoria",
            "La categoría elegida no existe, está archivada o no es de gastos.",
        )
    })?;

    let padres: HashMap<&str, &CategoriaJerarquica> = categorias
        .iter()
        .filter(|c| {
            c.tipo == TipoMovimiento::Gasto && c.padre_id.is_none() && !c.archivada && !c.eliminada
        })
        .map(|c| (c.id.as_str(), c))
        .collect();
    let categoria_id = categorias
        .iter()
        .find(|c| c.id == limpia && etiqueta_categoria_activa(c, &padres).is_some())
        .or_else(|| {
            categorias.iter().find(|c| {
                etiqueta_categoria_activa(c, &padres).as_deref() == Some(oficial.as_str())
            })
        })
        .map(|c| c.id.as_str())
        .ok_or_else(|| {
            ErrorDominio::nuevo("categoria", "La categoría elegida no está disponible.")
        })?;
    repo.guardar_categoria_grupo(grupo, categoria_id)
        .map_err(|_| {
            ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudo guardar la categoría del grupo.",
            )
        })?;
    Ok(Some(oficial))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias::{archivar_categoria_jerarquica, crear_categoria_jerarquica};
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{EventoLibro, GeneradorId, Reloj};
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct RepoMemoria {
        eventos: Vec<EventoLibro>,
        categorias_grupo: RefCell<HashMap<String, String>>,
        secuencia: Cell<usize>,
    }

    impl Reloj for RepoMemoria {
        fn ahora(&self) -> DateTime<Utc> {
            let s = self.secuencia.get() as i64;
            DateTime::parse_from_rfc3339("2026-11-01T10:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
                + chrono::Duration::seconds(s)
        }
    }

    impl GeneradorId for RepoMemoria {
        fn nuevo_id(&self) -> String {
            let n = self.secuencia.get();
            self.secuencia.set(n + 1);
            format!("id-{n}")
        }
    }

    impl RepositorioEventos for RepoMemoria {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }

        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.eventos.clone())
        }
    }

    impl RepositorioSugerencias for RepoMemoria {
        fn datos_sugerencias(&self) -> Result<Arc<DatosSugerencias>, ErrorDominio> {
            DatosSugerencias::desde_eventos(&self.eventos).map(Arc::new)
        }
    }

    impl RepositorioCategoriaGrupo for RepoMemoria {
        fn obtener_categoria_grupo(&self, grupo_id: &str) -> Result<Option<String>, String> {
            Ok(self.categorias_grupo.borrow().get(grupo_id).cloned())
        }

        fn guardar_categoria_grupo(&self, grupo_id: &str, categoria: &str) -> Result<(), String> {
            self.categorias_grupo
                .borrow_mut()
                .insert(grupo_id.to_string(), categoria.to_string());
            Ok(())
        }

        fn limpiar_categoria_grupo(&self, grupo_id: &str) -> Result<(), String> {
            self.categorias_grupo.borrow_mut().remove(grupo_id);
            Ok(())
        }
    }

    fn agregar_gasto_manual(
        repo: &mut RepoMemoria,
        nota: &str,
        categoria: &str,
        categoria_id: Option<&str>,
    ) {
        let id = repo.nuevo_id();
        let momento = repo.ahora();
        let datos = serde_json::json!({
            "movimiento_id": format!("mov-{id}"),
            "cuenta_id": "cta-1",
            "tipo": "gasto",
            "monto": {"cantidad": "1.00", "moneda": "USD"},
            "fecha": "2026-11-10",
            "categoria": categoria,
            "categoria_id": categoria_id,
            "nota": nota
        });
        repo.eventos.push(EventoLibro {
            id: format!("historial-{id}"),
            tipo: "MovimientoRegistrado".into(),
            momento_registro: momento,
            dispositivo_origen: "pc".into(),
            datos_json: datos.to_string(),
        });
    }

    #[test]
    fn sugiere_segun_ejemplos_sin_modificar_libro() {
        let mut repo = RepoMemoria::default();
        let reloj = RepoMemoria::default();
        let ids = RepoMemoria::default();

        let cats = crate::categorias::listar_categorias_jerarquicas(&repo).unwrap();
        let alim_id = cats
            .iter()
            .find(|c| c.nombre == "Alimentación")
            .unwrap()
            .id
            .clone();
        let trans_id = cats
            .iter()
            .find(|c| c.nombre == "Transporte")
            .unwrap()
            .id
            .clone();

        let mercado = crear_categoria_jerarquica(
            &mut repo,
            "Mercado",
            "gasto",
            Some(&alim_id),
            "pc",
            &reloj,
            &ids,
        )
        .unwrap();
        let gas = crear_categoria_jerarquica(
            &mut repo,
            "Gasolina",
            "gasto",
            Some(&trans_id),
            "pc",
            &reloj,
            &ids,
        )
        .unwrap();

        agregar_gasto_manual(
            &mut repo,
            "Mercado del sábado",
            "Mercado",
            Some(&mercado.id),
        );
        agregar_gasto_manual(
            &mut repo,
            "Gasolina bomba Las Mercedes",
            "Gasolina",
            Some(&gas.id),
        );
        let eventos_antes = repo.eventos.len();

        let s1 = sugerir_categoria_para_gasto(&repo, "MERCADO DEL SÁBADO")
            .unwrap()
            .unwrap();
        assert_eq!(s1.etiqueta, "Alimentación › Mercado");
        assert_eq!(s1.categoria_padre.as_deref(), Some("Alimentación"));
        assert_eq!(s1.origen, "historial_exacto");

        let s2 = sugerir_categoria_para_gasto(&repo, "gasolina")
            .unwrap()
            .unwrap();
        assert_eq!(s2.etiqueta, "Transporte › Gasolina");
        assert_eq!(s2.origen, "historial_palabras");

        let s3 = sugerir_categoria_para_gasto(&repo, "farmacia")
            .unwrap()
            .unwrap();
        assert_eq!(s3.etiqueta, "Salud");
        assert_eq!(s3.origen, "diccionario");

        assert!(
            sugerir_categoria_para_gasto(&repo, "regalo para ana")
                .unwrap()
                .is_none()
        );
        // Sugerir nunca registra eventos en el libro
        assert_eq!(repo.eventos.len(), eventos_antes);
    }

    #[test]
    fn partes_de_grupo_no_contaminan_las_sugerencias() {
        let mut repo = RepoMemoria::default();
        repo.eventos.push(EventoLibro {
            id: "ev-g1".into(),
            tipo: "GastoDeGrupoAplicado".into(),
            momento_registro: repo.ahora(),
            dispositivo_origen: "servidor".into(),
            datos_json: serde_json::json!({
                "movimiento_id": "m1",
                "cuenta_id": "cta-1",
                "evento_servidor_id": "srv-1",
                "grupo_id": "g1",
                "gasto_id": "gg1",
                "concepto": "Regalo para Ana",
                "fecha": "2026-11-10",
                "monto": {"cantidad": "10.00", "moneda": "USD"},
                "incluye_centimos_redondeo": false,
                "categoria": "Entretenimiento"
            })
            .to_string(),
        });
        assert!(
            sugerir_categoria_para_gasto(&repo, "regalo para ana")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn categoria_de_grupo_usa_otros_gastos_por_defecto_y_respeta_archivado() {
        let mut repo = RepoMemoria::default();
        let reloj = RepoMemoria::default();
        let ids = RepoMemoria::default();

        assert_eq!(obtener_categoria_grupo(&repo, "g1").unwrap(), None);
        assert_eq!(
            categoria_efectiva_grupo(&repo, "g1").unwrap(),
            "Otros gastos"
        );

        let cats = crate::categorias::listar_categorias_jerarquicas(&repo).unwrap();
        let alim_id = cats
            .iter()
            .find(|c| c.nombre == "Alimentación")
            .unwrap()
            .id
            .clone();
        let delivery = crear_categoria_jerarquica(
            &mut repo,
            "Delivery",
            "gasto",
            Some(&alim_id),
            "pc",
            &reloj,
            &ids,
        )
        .unwrap();

        let elegida = elegir_categoria_grupo(&repo, "g1", Some("Alimentación › Delivery")).unwrap();
        assert_eq!(elegida.as_deref(), Some("Alimentación › Delivery"));
        assert_eq!(
            categoria_efectiva_grupo(&repo, "g1").unwrap(),
            "Alimentación › Delivery"
        );

        // La selección se conserva por identificador al renombrar.
        crate::categorias::renombrar_categoria_jerarquica(
            &mut repo,
            &delivery.id,
            "Comida a domicilio",
            "pc",
            &reloj,
            &ids,
        )
        .unwrap();
        assert_eq!(
            obtener_categoria_grupo(&repo, "g1").unwrap().as_deref(),
            Some("Alimentación › Comida a domicilio")
        );
        assert_eq!(
            id_categoria_efectiva_grupo(&repo, "g1").unwrap().as_deref(),
            Some(delivery.id.as_str())
        );

        // Rechaza categoría de ingreso o inexistente
        assert!(elegir_categoria_grupo(&repo, "g1", Some("Salario")).is_err());
        assert!(elegir_categoria_grupo(&repo, "g1", Some("NoExiste")).is_err());

        // Si se archiva la subcategoría, vuelve a «Otros gastos»
        archivar_categoria_jerarquica(&mut repo, &delivery.id, "pc", &reloj, &ids).unwrap();
        assert_eq!(obtener_categoria_grupo(&repo, "g1").unwrap(), None);
        assert_eq!(
            categoria_efectiva_grupo(&repo, "g1").unwrap(),
            "Otros gastos"
        );
        assert!(elegir_categoria_grupo(&repo, "g1", Some(&delivery.id)).is_err());

        // Restablecer explícitamente a None o «Otros gastos» limpia la preferencia
        elegir_categoria_grupo(&repo, "g1", Some("Transporte")).unwrap();
        assert_eq!(elegir_categoria_grupo(&repo, "g1", None).unwrap(), None);
        assert_eq!(
            categoria_efectiva_grupo(&repo, "g1").unwrap(),
            "Otros gastos"
        );
    }
}
