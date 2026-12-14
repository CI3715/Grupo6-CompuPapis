import type { Categoria } from "../tipos";

export const CATEGORIA_DEFECTO_GRUPO = "Otros gastos";

const PALABRAS_VACIAS = new Set([
  "del",
  "las",
  "los",
  "una",
  "uno",
  "unos",
  "unas",
  "con",
  "por",
  "para",
  "sin",
  "sobre",
  "entre",
  "hasta",
  "desde",
  "que",
  "como",
  "pero",
  "este",
  "esta",
  "estos",
  "estas",
  "ese",
  "esa",
  "esos",
  "esas",
  "sus",
  "mis",
  "tus",
  "muy",
  "mas",
  "the",
  "and",
]);

/** Formatea la etiqueta visible de una categoría o subcategoría ("Padre › Subcategoría"). */
export function etiquetaCategoria(cat: Categoria): string {
  return cat.nombrePadre ? `${cat.nombrePadre} › ${cat.nombre}` : cat.nombre;
}

/**
 * Paso 1 (Sección 2.4): Normaliza texto a minúsculas, sin acentos ni signos, espacios simples.
 * "Mercado del Sábado!" -> "mercado del sabado"
 */
export function normalizarTextoCompra(texto: string): string {
  return texto
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Extrae palabras significativas (>= 3 letras y fuera de palabras vacías).
 */
export function extraerPalabrasSignificativas(
  textoNormalizado: string,
): string[] {
  if (!textoNormalizado) return [];
  const vistas = new Set<string>();
  const resultado: string[] = [];
  for (const palabra of textoNormalizado.split(" ")) {
    if (palabra.length >= 3 && !PALABRAS_VACIAS.has(palabra)) {
      if (!vistas.has(palabra)) {
        vistas.add(palabra);
        resultado.push(palabra);
      }
    }
  }
  return resultado;
}

/**
 * Compara dos momentos de uso para desempatar a favor del más reciente (determinista).
 */
export function esMasReciente(
  fechaA: string,
  ordenA: number,
  fechaB: string,
  ordenB: number,
): boolean {
  if (fechaA !== fechaB) return fechaA > fechaB;
  return ordenA > ordenB;
}
