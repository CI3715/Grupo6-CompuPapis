import type {
  CategoriaConHijas,
  CategoriaNodo,
  TipoCategoria,
} from "@/lib/tipos";

const comparar = (a: CategoriaNodo, b: CategoriaNodo) =>
  a.nombre.localeCompare(b.nombre, "es", { sensitivity: "base" });

// Agrupa las categorías ACTIVAS de un tipo en dos niveles:
// categoría (padreId = null) y sus subcategorías activas.
export function agruparActivas(
  nodos: CategoriaNodo[],
  tipo: TipoCategoria,
): CategoriaConHijas[] {
  const activas = nodos.filter((n) => n.tipo === tipo && !n.archivada);
  return activas
    .filter((n) => n.padreId === null)
    .sort(comparar)
    .map((categoria) => ({
      categoria,
      subcategorias: activas
        .filter((h) => h.padreId === categoria.id)
        .sort(comparar),
    }));
}

export function contarSubcategorias(grupos: CategoriaConHijas[]): number {
  return grupos.reduce((total, g) => total + g.subcategorias.length, 0);
}

export interface CategoriaArchivada {
  nodo: CategoriaNodo;
  padreNombre: string | null; // null = es una categoría de primer nivel
}

// Archivadas de un tipo, con el nombre de su categoría padre si es subcategoría.
export function listarArchivadas(
  nodos: CategoriaNodo[],
  tipo: TipoCategoria,
): CategoriaArchivada[] {
  return nodos
    .filter((n) => n.tipo === tipo && n.archivada)
    .sort(comparar)
    .map((nodo) => ({
      nodo,
      padreNombre:
        nodo.padreId === null
          ? null
          : (nodos.find((p) => p.id === nodo.padreId)?.nombre ?? "otra categoría"),
    }));
}

// Cuántas categorías activas están señaladas como hermanas con nombre duplicado.
export function contarDuplicadas(nodos: CategoriaNodo[]): number {
  return nodos.filter((n) => !n.archivada && n.hermanaDuplicada).length;
}