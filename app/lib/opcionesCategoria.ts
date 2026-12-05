import type { CategoriaNodo, TipoCategoria } from "@/lib/tipos";

export interface OpcionCategoria {
  id: string;
  nombre: string;
}

export interface GrupoOpciones {
  categoria: OpcionCategoria;
  subcategorias: OpcionCategoria[];
}

const activas = (nodos: CategoriaNodo[], tipo: TipoCategoria) =>
  nodos.filter((n) => !n.archivada && n.tipo === tipo);

// Categorías activas del tipo con sus subcategorías activas, en el orden recibido.
export function opcionesActivas(
  nodos: CategoriaNodo[],
  tipo: TipoCategoria,
): GrupoOpciones[] {
  const lista = activas(nodos, tipo);
  return lista
    .filter((n) => n.padreId === null)
    .map((c) => ({
      categoria: { id: c.id, nombre: c.nombre },
      subcategorias: lista
        .filter((h) => h.padreId === c.id)
        .map((h) => ({ id: h.id, nombre: h.nombre })),
    }));
}

// Primera categoría (nivel 1) activa del tipo: la selección por defecto del formulario.
export function primeraCategoriaId(
  nodos: CategoriaNodo[],
  tipo: TipoCategoria,
): string {
  return activas(nodos, tipo).find((n) => n.padreId === null)?.id ?? "";
}

// «Alimentación» o «Alimentación › Mercado». null si no existe, está archivada
// o es una subcategoría cuyo padre está archivado.
export function rutaCategoriaActiva(
  nodos: CategoriaNodo[],
  id: string,
): string | null {
  const n = nodos.find((x) => x.id === id && !x.archivada);
  if (!n) return null;
  if (n.padreId === null) return n.nombre;
  const padre = nodos.find((x) => x.id === n.padreId && !x.archivada);
  return padre ? `${padre.nombre} › ${n.nombre}` : null;
}

// Nombre actual de una categoría o subcategoría activa. null si no está disponible.
export function nombreCategoriaActiva(
  nodos: CategoriaNodo[],
  id: string,
): string | null {
  if (rutaCategoriaActiva(nodos, id) === null) return null;
  return nodos.find((x) => x.id === id)?.nombre ?? null;
}

// Id de la categoría activa (nivel 1) con ese nombre, sin distinguir mayúsculas.
export function buscarCategoriaActiva(
  nodos: CategoriaNodo[],
  tipo: TipoCategoria,
  nombre: string,
): string | null {
  const buscado = nombre.trim().toLowerCase();
  return (
    activas(nodos, tipo).find(
      (n) => n.padreId === null && n.nombre.trim().toLowerCase() === buscado,
    )?.id ?? null
  );
}