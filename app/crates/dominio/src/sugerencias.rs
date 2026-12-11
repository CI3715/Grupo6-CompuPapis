//! Contrato del historial y motor local de sugerencias de categoría (Entrega 9).
use crate::{CategoriaJerarquica, EventoLibro, TipoMovimiento, normalizar_nombre_categoria};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Un gasto registrado a mano con su categoría confirmada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaHistorial {
    pub evento_id: String,
    pub movimiento_id: String,
    /// Nota del gasto tal como se guardó (sin normalizar).
    pub texto: String,
    /// Nombre de la categoría con la que se guardó el gasto.
    pub categoria: String,
    /// Identificador estable de la categoría si el movimiento fue registrado con jerarquía.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categoria_id: Option<String>,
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

/// Origen de una sugerencia automática de categoría.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrigenSugerencia {
    HistorialExacto,
    HistorialPalabras,
    DiccionarioFabrica,
    CatalogoUsuario,
}

/// Resultado determinista del motor local de sugerencias.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SugerenciaCategoria {
    pub categoria_id: String,
    pub nombre: String,
    pub ruta: String,
    pub origen: OrigenSugerencia,
    pub motivo: String,
}

const PALABRAS_VACIAS: [&str; 42] = [
    "alli", "aqui", "como", "con", "del", "desde", "entre", "esa", "ese", "eso", "esta", "este",
    "esto", "fue", "hacia", "hasta", "hay", "las", "los", "mas", "muy", "otra", "otras", "otro",
    "otros", "para", "pero", "por", "que", "ser", "sin", "sobre", "son", "sus", "toda", "todas",
    "todo", "todos", "una", "unas", "uno", "unos",
];

/// Diccionario de fábrica: (palabra clave normalizada, categoría padre, subcategoría opcional).
/// Nunca incluye «Otros gastos» (Sección 2.4).
const DICCIONARIO_FABRICA: [(&str, &str, Option<&str>); 58] = [
    // Salud
    ("farmacia", "Salud", None),
    ("medicina", "Salud", None),
    ("medicamento", "Salud", None),
    ("doctor", "Salud", None),
    ("medico", "Salud", None),
    ("clinica", "Salud", None),
    ("hospital", "Salud", None),
    ("consulta", "Salud", None),
    ("laboratorio", "Salud", None),
    ("dentista", "Salud", None),
    ("odontologo", "Salud", None),
    ("receta", "Salud", None),
    ("pastilla", "Salud", None),
    ("salud", "Salud", None),
    // Transporte > Gasolina / Taxi
    ("gasolina", "Transporte", Some("Gasolina")),
    ("combustible", "Transporte", Some("Gasolina")),
    ("estacionamiento", "Transporte", None),
    ("peaje", "Transporte", None),
    ("caucho", "Transporte", None),
    ("mecanico", "Transporte", None),
    ("taxi", "Transporte", Some("Taxi")),
    ("uber", "Transporte", Some("Taxi")),
    ("ridery", "Transporte", Some("Taxi")),
    ("pasaje", "Transporte", None),
    ("metro", "Transporte", None),
    ("autobus", "Transporte", None),
    ("bus", "Transporte", None),
    ("transporte", "Transporte", None),
    // Alimentación > Mercado / Restaurantes / Delivery
    ("mercado", "Alimentación", Some("Mercado")),
    ("supermercado", "Alimentación", Some("Mercado")),
    ("automercado", "Alimentación", Some("Mercado")),
    ("abasto", "Alimentación", Some("Mercado")),
    ("bodega", "Alimentación", Some("Mercado")),
    ("verduras", "Alimentación", Some("Mercado")),
    ("frutas", "Alimentación", Some("Mercado")),
    ("carniceria", "Alimentación", Some("Mercado")),
    ("panaderia", "Alimentación", Some("Mercado")),
    ("restaurante", "Alimentación", Some("Restaurantes")),
    ("pizza", "Alimentación", Some("Restaurantes")),
    ("hamburguesa", "Alimentación", Some("Restaurantes")),
    ("sushi", "Alimentación", Some("Restaurantes")),
    ("arepa", "Alimentación", Some("Restaurantes")),
    ("empanada", "Alimentación", Some("Restaurantes")),
    ("delivery", "Alimentación", Some("Delivery")),
    ("domicilio", "Alimentación", Some("Delivery")),
    // Servicios
    ("luz", "Servicios", None),
    ("electricidad", "Servicios", None),
    ("agua", "Servicios", None),
    ("internet", "Servicios", None),
    ("telefono", "Servicios", None),
    ("condominio", "Servicios", None),
    ("alquiler", "Servicios", None),
    // Educación
    ("universidad", "Educación", None),
    ("colegio", "Educación", None),
    ("matricula", "Educación", None),
    ("libro", "Educación", None),
    // Entretenimiento
    ("cine", "Entretenimiento", None),
    ("netflix", "Entretenimiento", None),
];

#[derive(Deserialize)]
struct DatosHistorial<'a> {
    #[serde(borrow)]
    tipo: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    tipo_movimiento: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    nota: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    categoria: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    categoria_id: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    movimiento_id: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    fecha: Option<&'a serde_json::value::RawValue>,
}

fn texto_json(valor: Option<&serde_json::value::RawValue>) -> Option<std::borrow::Cow<'_, str>> {
    let json = valor?.get();
    if !json.contains('\\') {
        return Some(std::borrow::Cow::Borrowed(
            json.strip_prefix('"')?.strip_suffix('"')?,
        ));
    }
    serde_json::from_str::<String>(json)
        .ok()
        .map(std::borrow::Cow::Owned)
}

struct CompraHistorial<'a> {
    texto: std::borrow::Cow<'a, str>,
    categoria: std::borrow::Cow<'a, str>,
    categoria_id: Option<std::borrow::Cow<'a, str>>,
}

impl<'a> DatosHistorial<'a> {
    fn compra(&self) -> Option<CompraHistorial<'a>> {
        let tipo = texto_json(self.tipo.or(self.tipo_movimiento))?;
        if !tipo.trim().eq_ignore_ascii_case("gasto") {
            return None;
        }
        let texto = texto_json(self.nota)?;
        if texto.trim().is_empty() || texto.trim().starts_with("[gasto-grupo]") {
            return None;
        }
        let categoria = texto_json(self.categoria)?;
        if categoria.trim().is_empty() || texto_json(self.movimiento_id).is_none() {
            return None;
        }
        let categoria_id = texto_json(self.categoria_id).filter(|id| !id.trim().is_empty());
        Some(CompraHistorial {
            texto,
            categoria,
            categoria_id,
        })
    }
}

/// Convierte un evento del libro en una entrada del historial, si corresponde.
pub fn entrada_historial_desde_evento(ev: &EventoLibro) -> Option<EntradaHistorial> {
    if ev.tipo != "MovimientoRegistrado" {
        return None;
    }
    let datos: DatosHistorial<'_> = serde_json::from_str(&ev.datos_json).ok()?;
    let compra = datos.compra()?;
    Some(EntradaHistorial {
        evento_id: ev.id.clone(),
        movimiento_id: texto_json(datos.movimiento_id)?.into_owned(),
        texto: compra.texto.trim().to_owned(),
        categoria: compra.categoria.trim().to_owned(),
        categoria_id: compra.categoria_id.map(|id| id.trim().to_owned()),
        fecha: texto_json(datos.fecha).map(std::borrow::Cow::into_owned),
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

/// Normaliza un texto de compra: minúsculas, sin acentos ni signos, espacios simples.
pub fn normalizar_texto_compra(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    normalizar_en_buffer(texto, &mut salida);
    salida
}

fn simplificar_latin1(c: char) -> Option<char> {
    if c.is_ascii_alphanumeric() {
        return Some(c.to_ascii_lowercase());
    }
    match c {
        'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => Some('a'),
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => Some('e'),
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => Some('i'),
        'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => Some('o'),
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => Some('u'),
        'ñ' | 'Ñ' => Some('n'),
        'ç' | 'Ç' => Some('c'),
        _ => None,
    }
}

fn normalizar_en_buffer(texto: &str, salida: &mut String) {
    salida.clear();
    let mut espacio_pendiente = false;
    if texto.is_ascii() {
        for b in texto.bytes() {
            if b.is_ascii_alphanumeric() {
                if espacio_pendiente && !salida.is_empty() {
                    salida.push(' ');
                }
                salida.push(b.to_ascii_lowercase() as char);
                espacio_pendiente = false;
            } else {
                espacio_pendiente = true;
            }
        }
        return;
    }
    if texto.chars().all(|c| (c as u32) <= 0xFF) {
        for c in texto.chars() {
            if let Some(base) = simplificar_latin1(c) {
                if espacio_pendiente && !salida.is_empty() {
                    salida.push(' ');
                }
                salida.push(base);
                espacio_pendiente = false;
            } else {
                espacio_pendiente = true;
            }
        }
        return;
    }
    for c in texto.nfd() {
        if is_combining_mark(c) {
            continue;
        }
        if c.is_alphanumeric() {
            if espacio_pendiente && !salida.is_empty() {
                salida.push(' ');
            }
            for min in c.to_lowercase() {
                salida.push(min);
            }
            espacio_pendiente = false;
        } else {
            espacio_pendiente = true;
        }
    }
}

fn es_palabra_vacia(palabra: &str) -> bool {
    PALABRAS_VACIAS.binary_search(&palabra).is_ok()
}

/// Extrae palabras significativas únicas (3 o más letras, excluyendo palabras vacías).
pub fn palabras_significativas(texto_normalizado: &str) -> Vec<&str> {
    let mut palabras = Vec::new();
    for palabra in texto_normalizado.split(' ') {
        if palabra.chars().count() >= 3
            && !es_palabra_vacia(palabra)
            && !palabras.contains(&palabra)
        {
            palabras.push(palabra);
        }
    }
    palabras
}

struct CategoriaActivaInfo<'a> {
    id: &'a str,
    nombre: &'a str,
    ruta: String,
}

struct CatalogoActivo<'a> {
    por_id: HashMap<&'a str, CategoriaActivaInfo<'a>>,
    por_nombre_raw: HashMap<&'a str, &'a str>,
    por_nombre_raiz: HashMap<String, &'a str>,
    por_nombre_sub: HashMap<String, Vec<&'a str>>,
    sub_por_padre_y_nombre: HashMap<(&'a str, String), &'a str>,
}

impl<'a> CatalogoActivo<'a> {
    fn desde_categorias(categorias: &'a [CategoriaJerarquica]) -> Self {
        let padres_activos: HashMap<&str, &CategoriaJerarquica> = categorias
            .iter()
            .filter(|c| {
                c.tipo == TipoMovimiento::Gasto
                    && c.padre_id.is_none()
                    && !c.archivada
                    && !c.eliminada
            })
            .map(|c| (c.id.as_str(), c))
            .collect();

        let mut por_id = HashMap::new();
        let mut por_nombre_raw = HashMap::new();
        let mut por_nombre_raiz = HashMap::new();
        let mut por_nombre_sub: HashMap<String, Vec<&str>> = HashMap::new();
        let mut sub_por_padre_y_nombre = HashMap::new();

        for cat in categorias {
            if cat.tipo != TipoMovimiento::Gasto || cat.archivada || cat.eliminada {
                continue;
            }
            let ruta = match cat.padre_id.as_deref() {
                None => {
                    por_nombre_raw
                        .entry(cat.nombre.as_str())
                        .or_insert(cat.id.as_str());
                    por_nombre_raiz
                        .entry(normalizar_nombre_categoria(&cat.nombre))
                        .or_insert(cat.id.as_str());
                    cat.nombre.clone()
                }
                Some(pid) => {
                    let Some(padre) = padres_activos.get(pid) else {
                        continue;
                    };
                    let norm = normalizar_nombre_categoria(&cat.nombre);
                    por_nombre_sub
                        .entry(norm.clone())
                        .or_default()
                        .push(cat.id.as_str());
                    sub_por_padre_y_nombre
                        .entry((pid, norm))
                        .or_insert(cat.id.as_str());
                    format!("{} › {}", padre.nombre, cat.nombre)
                }
            };
            por_id.insert(
                cat.id.as_str(),
                CategoriaActivaInfo {
                    id: cat.id.as_str(),
                    nombre: cat.nombre.as_str(),
                    ruta,
                },
            );
        }

        Self {
            por_id,
            por_nombre_raw,
            por_nombre_raiz,
            por_nombre_sub,
            sub_por_padre_y_nombre,
        }
    }

    fn resolver_entrada(&self, nombre: &str, categoria_id: Option<&str>) -> Option<&'a str> {
        if let Some(cid) = categoria_id {
            return self.por_id.get(cid).map(|info| info.id);
        }
        if let Some(&id) = self.por_nombre_raw.get(nombre) {
            return Some(id);
        }
        let norm = normalizar_nombre_categoria(nombre);
        if let Some(&id) = self.por_nombre_raiz.get(&norm) {
            return Some(id);
        }
        self.por_nombre_sub
            .get(&norm)
            .and_then(|lista| lista.first().copied())
    }

    fn resolver_diccionario(
        &self,
        nombre_padre: &str,
        nombre_sub: Option<&str>,
    ) -> Option<&'a str> {
        let padre_norm = normalizar_nombre_categoria(nombre_padre);
        let padre_id = self.por_nombre_raiz.get(&padre_norm).copied()?;
        if let Some(sub) = nombre_sub {
            let sub_norm = normalizar_nombre_categoria(sub);
            if let Some(&sub_id) = self.sub_por_padre_y_nombre.get(&(padre_id, sub_norm)) {
                return Some(sub_id);
            }
        }
        Some(padre_id)
    }

    fn resolver_por_nombre_categoria(&self, consulta: &str, palabras: &[&str]) -> Option<&'a str> {
        use std::cmp::Reverse;
        let mut mejor = None;
        for info in self.por_id.values() {
            let nombre_norm = normalizar_texto_compra(info.nombre);
            if nombre_norm.is_empty() || nombre_norm == "otros gastos" {
                continue;
            }
            let es_sub = u8::from(info.ruta.contains(" › "));
            let puntaje = if consulta == nombre_norm {
                usize::MAX
            } else {
                let palabras_cat = palabras_significativas(&nombre_norm);
                palabras
                    .iter()
                    .filter(|&&p| {
                        palabras_cat.iter().any(|&c| {
                            p == c
                                || p.strip_suffix('s') == Some(c)
                                || c.strip_suffix('s') == Some(p)
                        })
                    })
                    .count()
            };
            if puntaje > 0 {
                let clave = (
                    puntaje,
                    es_sub,
                    Reverse(nombre_norm.len()),
                    Reverse(info.id),
                );
                if mejor.is_none_or(|(mejor_clave, _)| clave > mejor_clave) {
                    mejor = Some((clave, info.id));
                }
            }
        }
        mejor.map(|(_, id)| id)
    }

    fn construir_sugerencia(
        &self,
        id: &str,
        origen: OrigenSugerencia,
        motivo: String,
    ) -> Option<SugerenciaCategoria> {
        let info = self.por_id.get(id)?;
        Some(SugerenciaCategoria {
            categoria_id: info.id.to_string(),
            nombre: info.nombre.to_string(),
            ruta: info.ruta.clone(),
            origen,
            motivo,
        })
    }
}

#[derive(Default)]
struct RegistroCoincidencia {
    puntos: usize,
    ultima_pos: usize,
    nota_indice: usize,
}

impl RegistroCoincidencia {
    fn actualizar_ejemplo(&mut self, otro: &Self) {
        if otro.ultima_pos >= self.ultima_pos {
            self.ultima_pos = otro.ultima_pos;
            self.nota_indice = otro.nota_indice;
        }
    }
}

type Coincidencias = HashMap<String, RegistroCoincidencia>;
type IndiceTerminos = HashMap<String, Coincidencias>;

/// Índice reconstruible de coincidencias del historial para un catálogo concreto.
pub struct IndiceHistorialSugerencias {
    exactas: IndiceTerminos,
    por_palabras: IndiceTerminos,
    notas: Vec<String>,
    categorias: Vec<CategoriaJerarquica>,
}

impl IndiceHistorialSugerencias {
    pub fn nuevo(historial: &[EntradaHistorial], categorias: Vec<CategoriaJerarquica>) -> Self {
        Self::desde_compras(
            historial.iter().map(|entrada| CompraHistorial {
                texto: std::borrow::Cow::Borrowed(&entrada.texto),
                categoria: std::borrow::Cow::Borrowed(&entrada.categoria),
                categoria_id: entrada
                    .categoria_id
                    .as_deref()
                    .map(std::borrow::Cow::Borrowed),
            }),
            categorias,
        )
    }

    pub fn desde_eventos(eventos: &[EventoLibro], categorias: Vec<CategoriaJerarquica>) -> Self {
        let ordenados = crate::ordenar_eventos_determinista(eventos);
        Self::desde_compras(
            ordenados.into_iter().filter_map(|ev| {
                if ev.tipo != "MovimientoRegistrado" {
                    return None;
                }
                let datos: DatosHistorial<'_> = serde_json::from_str(&ev.datos_json).ok()?;
                datos.compra()
            }),
            categorias,
        )
    }

    fn desde_compras<'a>(
        compras: impl Iterator<Item = CompraHistorial<'a>>,
        categorias: Vec<CategoriaJerarquica>,
    ) -> Self {
        let mut indice = Self {
            exactas: HashMap::new(),
            por_palabras: HashMap::new(),
            notas: Vec::new(),
            categorias,
        };
        let catalogo = CatalogoActivo::desde_categorias(&indice.categorias);
        let mut por_nota = HashMap::<_, RegistroCoincidencia>::new();
        for (pos, compra) in compras.enumerate() {
            let categoria_id = compra.categoria_id.as_deref().map(str::trim);
            if let Some(categoria) =
                catalogo.resolver_entrada(compra.categoria.trim(), categoria_id)
            {
                let registro = por_nota.entry((compra.texto, categoria)).or_default();
                registro.puntos += 1;
                registro.ultima_pos = pos;
            }
        }

        let mut normalizado = String::new();
        for ((nota, categoria), mut coincidencias) in por_nota {
            normalizar_en_buffer(&nota, &mut normalizado);
            if normalizado.is_empty() {
                continue;
            }
            coincidencias.nota_indice = indice.notas.len();
            indice.notas.push(nota.trim().to_owned());
            Self::registrar(&mut indice.exactas, &normalizado, categoria, &coincidencias);
            for palabra in palabras_significativas(&normalizado) {
                Self::registrar(&mut indice.por_palabras, palabra, categoria, &coincidencias);
            }
        }
        indice
    }

    fn registrar(
        indice: &mut IndiceTerminos,
        termino: &str,
        categoria: &str,
        coincidencias: &RegistroCoincidencia,
    ) {
        let categorias = indice.entry(termino.to_owned()).or_default();
        let registro = categorias.entry(categoria.to_owned()).or_default();
        registro.puntos += coincidencias.puntos;
        registro.actualizar_ejemplo(coincidencias);
    }

    pub fn sugerir(&self, texto: &str) -> Option<SugerenciaCategoria> {
        let consulta = normalizar_texto_compra(texto);
        if consulta.is_empty() {
            return None;
        }
        let catalogo = CatalogoActivo::desde_categorias(&self.categorias);
        if let Some((cat_id, registro)) = self.exactas.get(&consulta).and_then(|coincidencias| {
            coincidencias
                .iter()
                .max_by_key(|(_, r)| (r.puntos, r.ultima_pos))
        }) {
            let ejemplo = &self.notas[registro.nota_indice];
            return catalogo.construir_sugerencia(
                cat_id,
                OrigenSugerencia::HistorialExacto,
                format!("La usaste en '{ejemplo}'"),
            );
        }

        let palabras = palabras_significativas(&consulta);
        let mut acumulados = HashMap::<&str, RegistroCoincidencia>::new();
        for palabra in &palabras {
            if let Some(coincidencias) = self.por_palabras.get(*palabra) {
                for (cat_id, registro) in coincidencias {
                    let total = acumulados.entry(cat_id).or_default();
                    total.puntos += registro.puntos;
                    total.actualizar_ejemplo(registro);
                }
            }
        }
        if let Some((cat_id, registro)) = acumulados
            .into_iter()
            .max_by_key(|(_, r)| (r.puntos, r.ultima_pos))
        {
            let ejemplo = &self.notas[registro.nota_indice];
            return catalogo.construir_sugerencia(
                cat_id,
                OrigenSugerencia::HistorialPalabras,
                format!("Palabra en común con '{ejemplo}'"),
            );
        }

        for palabra in &palabras {
            if let Some(&(_, padre, sub)) =
                DICCIONARIO_FABRICA.iter().find(|&&(k, _, _)| k == *palabra)
                && let Some(cat_id) = catalogo.resolver_diccionario(padre, sub)
            {
                return catalogo.construir_sugerencia(
                    cat_id,
                    OrigenSugerencia::DiccionarioFabrica,
                    "Diccionario de fábrica".to_string(),
                );
            }
        }

        if let Some(cat_id) = catalogo.resolver_por_nombre_categoria(&consulta, &palabras)
            && let Some(info) = catalogo.por_id.get(cat_id)
        {
            return catalogo.construir_sugerencia(
                cat_id,
                OrigenSugerencia::CatalogoUsuario,
                format!("Coincide con la categoría '{}'", info.nombre),
            );
        }

        None
    }
}

/// Sugiere una categoría de gasto siguiendo la Sección 2.4.
pub fn sugerir_categoria(
    texto: &str,
    historial: &[EntradaHistorial],
    categorias: &[CategoriaJerarquica],
) -> Option<SugerenciaCategoria> {
    IndiceHistorialSugerencias::nuevo(historial, categorias.to_vec()).sugerir(texto)
}

#[cfg(test)]
mod pruebas_sugerencias {
    use super::*;

    fn momento(texto: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(texto)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn ev(id: &str, fecha_reg: &str, dispositivo: &str, datos: serde_json::Value) -> EventoLibro {
        EventoLibro {
            id: id.into(),
            tipo: "MovimientoRegistrado".into(),
            momento_registro: momento(fecha_reg),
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

    fn cat(id: &str, nombre: &str, padre_id: Option<&str>, archivada: bool) -> CategoriaJerarquica {
        CategoriaJerarquica {
            id: id.into(),
            nombre: nombre.into(),
            tipo: TipoMovimiento::Gasto,
            padre_id: padre_id.map(str::to_string),
            archivada,
            eliminada: false,
            duplicada: false,
        }
    }

    fn catalogo_ejemplo() -> Vec<CategoriaJerarquica> {
        vec![
            cat("c-alim", "Alimentación", None, false),
            cat("c-merc", "Mercado", Some("c-alim"), false),
            cat("c-rest", "Restaurantes", Some("c-alim"), false),
            cat("c-deliv", "Delivery", Some("c-alim"), false),
            cat("c-trans", "Transporte", None, false),
            cat("c-gas", "Gasolina", Some("c-trans"), false),
            cat("c-salud", "Salud", None, false),
            cat("c-otros", "Otros gastos", None, false),
        ]
    }

    fn entrada(
        id: &str,
        fecha_reg: &str,
        texto: &str,
        categoria: &str,
        categoria_id: Option<&str>,
    ) -> EntradaHistorial {
        EntradaHistorial {
            evento_id: id.into(),
            movimiento_id: format!("mov-{id}"),
            texto: texto.into(),
            categoria: categoria.into(),
            categoria_id: categoria_id.map(str::to_string),
            fecha: Some("2026-11-10".into()),
            momento_registro: momento(fecha_reg),
            dispositivo_origen: "pc".into(),
        }
    }

    #[test]
    fn normaliza_minusculas_acentos_signos_y_espacios() {
        assert_eq!(
            normalizar_texto_compra("  Mercado del Sábado! "),
            "mercado del sabado"
        );
        assert_eq!(
            normalizar_texto_compra("¿Café---con   leche?"),
            "cafe con leche"
        );
        assert_eq!(normalizar_texto_compra("   !!!  "), "");
    }

    #[test]
    fn tabla_completa_de_ejemplos_de_la_especificacion() {
        let catalogo = catalogo_ejemplo();
        let historial = vec![
            entrada(
                "e1",
                "2026-11-01T10:00:00Z",
                "Mercado del sábado",
                "Mercado",
                Some("c-merc"),
            ),
            entrada(
                "e2",
                "2026-11-02T10:00:00Z",
                "Gasolina bomba Las Mercedes",
                "Gasolina",
                Some("c-gas"),
            ),
            entrada(
                "e3",
                "2026-11-03T10:00:00Z",
                "Pizza con amigos",
                "Restaurantes",
                Some("c-rest"),
            ),
        ];

        let s1 = sugerir_categoria("MERCADO DEL SÁBADO", &historial, &catalogo).unwrap();
        assert_eq!(s1.ruta, "Alimentación › Mercado");
        assert_eq!(s1.origen, OrigenSugerencia::HistorialExacto);

        let s2 = sugerir_categoria("mercado", &historial, &catalogo).unwrap();
        assert_eq!(s2.ruta, "Alimentación › Mercado");
        assert_eq!(s2.origen, OrigenSugerencia::HistorialPalabras);

        let s3 = sugerir_categoria("gasolina", &historial, &catalogo).unwrap();
        assert_eq!(s3.ruta, "Transporte › Gasolina");
        assert_eq!(s3.origen, OrigenSugerencia::HistorialPalabras);

        let s4 = sugerir_categoria("farmacia", &historial, &catalogo).unwrap();
        assert_eq!(s4.ruta, "Salud");
        assert_eq!(s4.origen, OrigenSugerencia::DiccionarioFabrica);

        assert!(sugerir_categoria("regalo para ana", &historial, &catalogo).is_none());
    }

    #[test]
    fn correccion_del_usuario_gana_sobre_diccionario_y_empate_favorece_reciente() {
        let catalogo = catalogo_ejemplo();
        let inicial = sugerir_categoria("farmacia", &[], &catalogo).unwrap();
        assert_eq!(inicial.ruta, "Salud");

        let historial = vec![entrada(
            "e1",
            "2026-11-01T10:00:00Z",
            "Farmacia del barrio",
            "Mercado",
            Some("c-merc"),
        )];
        let corregida = sugerir_categoria("farmacia", &historial, &catalogo).unwrap();
        assert_eq!(corregida.ruta, "Alimentación › Mercado");
        assert_eq!(corregida.origen, OrigenSugerencia::HistorialPalabras);

        let empate = vec![
            entrada(
                "e1",
                "2026-11-01T10:00:00Z",
                "Café",
                "Restaurantes",
                Some("c-rest"),
            ),
            entrada(
                "e2",
                "2026-11-02T10:00:00Z",
                "Café",
                "Mercado",
                Some("c-merc"),
            ),
        ];
        let ganadora = sugerir_categoria("cafe", &empate, &catalogo).unwrap();
        assert_eq!(ganadora.categoria_id, "c-merc");
    }

    #[test]
    fn nunca_sugiere_categorias_archivadas_ni_subcategorias_de_padre_archivado() {
        let mut catalogo = catalogo_ejemplo();
        catalogo[3].archivada = true;
        let historial = vec![entrada(
            "e1",
            "2026-11-01T10:00:00Z",
            "Sushi express",
            "Delivery",
            Some("c-deliv"),
        )];
        let sug = sugerir_categoria("Sushi express", &historial, &catalogo).unwrap();
        assert_eq!(sug.categoria_id, "c-rest");

        catalogo[6].archivada = true;
        assert!(sugerir_categoria("farmacia", &[], &catalogo).is_none());
    }

    #[test]
    fn solo_entran_gastos_manuales_con_nota_y_categoria_al_historial() {
        let t = "2026-01-01T00:00:00Z";
        let mut otro_tipo = ev("e7", t, "pc", gasto(Some("Pan"), "Alimentación"));
        otro_tipo.tipo = "CuentaCreada".into();
        let eventos = vec![
            ev("e1", t, "pc", gasto(Some("Pan"), "Alimentación")),
            ev(
                "e2",
                t,
                "pc",
                serde_json::json!({
                    "movimiento_id": "m", "tipo": "ingreso", "fecha": "2026-01-01",
                    "categoria": "Salario", "nota": "Quincena"
                }),
            ),
            ev("e3", t, "pc", gasto(None, "Alimentación")),
            ev("e4", t, "pc", gasto(Some("   "), "Alimentación")),
            ev(
                "e5",
                t,
                "pc",
                gasto(Some("[gasto-grupo] Viaje Hotel"), "Otros gastos"),
            ),
            ev("e6", t, "pc", gasto(Some("Pan"), "")),
            otro_tipo,
        ];
        let h = historial_desde_eventos(&eventos);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].evento_id, "e1");
        assert_eq!(h[0].texto, "Pan");
    }

    #[test]
    fn sugiere_categorias_y_subcategorias_personalizadas_por_nombre() {
        let mut catalogo = catalogo_ejemplo();
        catalogo.push(cat("c-masc", "Mascotas", None, false));
        catalogo.push(cat("c-cafe", "Café", Some("c-alim"), false));

        let s1 = sugerir_categoria("Mascotas", &[], &catalogo).unwrap();
        assert_eq!(s1.categoria_id, "c-masc");
        assert_eq!(s1.origen, OrigenSugerencia::CatalogoUsuario);

        let s2 = sugerir_categoria("Comida para mascotas", &[], &catalogo).unwrap();
        assert_eq!(s2.categoria_id, "c-masc");
        assert_eq!(s2.origen, OrigenSugerencia::CatalogoUsuario);

        let s3 = sugerir_categoria("Alimento de mascota", &[], &catalogo).unwrap();
        assert_eq!(s3.categoria_id, "c-masc");
        assert_eq!(s3.origen, OrigenSugerencia::CatalogoUsuario);

        let s4 = sugerir_categoria("Café con leche", &[], &catalogo).unwrap();
        assert_eq!(s4.categoria_id, "c-cafe");
        assert_eq!(s4.ruta, "Alimentación › Café");
        assert_eq!(s4.origen, OrigenSugerencia::CatalogoUsuario);

        let historial = vec![entrada(
            "e1",
            "2026-11-10T10:00:00Z",
            "Comida para mascotas",
            "Mercado",
            Some("c-merc"),
        )];
        let s5 = sugerir_categoria("Comida para mascotas", &historial, &catalogo).unwrap();
        assert_eq!(s5.categoria_id, "c-merc");
        assert_eq!(s5.origen, OrigenSugerencia::HistorialExacto);
    }

    #[test]
    fn nunca_sugiere_otros_gastos_ni_categorias_personalizadas_archivadas_o_de_ingreso() {
        let mut catalogo = catalogo_ejemplo();
        catalogo.push(cat("c-gym", "Gimnasio", None, true));
        catalogo.push(CategoriaJerarquica {
            id: "c-bono".into(),
            nombre: "Bono".into(),
            tipo: TipoMovimiento::Ingreso,
            padre_id: None,
            archivada: false,
            eliminada: false,
            duplicada: false,
        });

        assert!(sugerir_categoria("otros gastos", &[], &catalogo).is_none());
        assert!(sugerir_categoria("mensualidad gimnasio", &[], &catalogo).is_none());
        assert!(sugerir_categoria("bono mensual", &[], &catalogo).is_none());
    }
}
