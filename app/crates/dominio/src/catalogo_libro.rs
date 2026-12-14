use super::*;

pub fn ejecutar_listar_monedas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<Moneda>, ErrorDominio> {
    // Convierte fallos de lectura del repositorio en un error de dominio
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las monedas.",
            ));
        }
    };

    // Reconstruye el estado del libro aplicando la secuencia histórica de eventos
    let libro = proyectar_libro(&eventos)?;

    Ok(libro.monedas)
}

// Devuelve el código de la moneda base activa del libro
pub fn ejecutar_obtener_moneda_base<R: RepositorioEventos>(
    repo: &R,
) -> Result<String, ErrorDominio> {
    let lista = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar los datos."))?;

    // Obtiene la moneda base tras aplicar los eventos registrados
    let resp = proyectar_libro(&lista)?;

    Ok(resp.moneda_base)
}

pub fn ejecutar_listar_tasas<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<TasaCambio>, ErrorDominio> {
    let eventos = match repo.obtener_eventos() {
        Ok(e) => e,
        Err(_) => {
            return Err(ErrorDominio::nuevo(
                "general",
                "No se pudieron cargar las tasas.",
            ));
        }
    };

    let libro = proyectar_libro(&eventos)?;

    let mut tasas = libro.tasas;
    tasas.reverse();
    tasas.sort_by(|a, b| b.fecha.cmp(&a.fecha));
    Ok(tasas)
}

pub fn ejecutar_listar_categorias<R: RepositorioEventos>(
    repo: &R,
) -> Result<Vec<Categoria>, ErrorDominio> {
    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudieron cargar las categorías."))?;
    Ok(proyectar_libro(&eventos)?.categorias)
}

pub fn ejecutar_crear_categoria_con_puertos<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    dispositivo_id: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<Categoria, ErrorDominio> {
    let nombre_limpio = nombre.trim();
    if nombre_limpio.is_empty() {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "El nombre de la categoría no puede estar vacío.",
        ));
    }
    let tipo = TipoMovimiento::desde_str(tipo_str)?;

    let eventos = repo
        .obtener_eventos()
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo leer el almacenamiento local."))?;
    proyectar_libro(&eventos)?;

    if proyectar_categorias(&eventos)?.iter().any(|c| {
        !c.eliminada
            && c.padre_id.is_none()
            && c.tipo == tipo
            && normalizar_nombre_categoria(&c.nombre) == normalizar_nombre_categoria(nombre_limpio)
    }) {
        return Err(ErrorDominio::nuevo(
            "categoria",
            "Ya existe una categoría con ese nombre para este tipo de movimiento.",
        ));
    }

    let datos = DatosCategoriaCreada {
        nombre: nombre_limpio.to_string(),
        tipo: tipo.clone(),
    };

    let evento = EventoLibro {
        id: ids.nuevo_id(),
        tipo: "CategoriaCreada".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: dispositivo_id.to_string(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    };

    repo.guardar_evento_local(&evento)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo guardar la categoría."))?;

    Ok(Categoria {
        nombre: nombre_limpio.to_string(),
        tipo,
    })
}

pub fn ejecutar_crear_categoria<R: RepositorioEventos + Reloj + GeneradorId>(
    repo: &mut R,
    nombre: &str,
    tipo_str: &str,
    dispositivo_id: &str,
) -> Result<Categoria, ErrorDominio> {
    let reloj = RelojFijo(repo.ahora());
    let ids = IdsFijos::desde_iter([repo.nuevo_id()]);
    ejecutar_crear_categoria_con_puertos(repo, nombre, tipo_str, dispositivo_id, &reloj, &ids)
}
