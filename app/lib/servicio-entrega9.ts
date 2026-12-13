/** Adaptador Tauri para las sugerencias y categorías de grupo locales. */

import { invoke } from "@tauri-apps/api/core";
import type {
  Categoria,
  MovimientoHistorialSugerencia,
  SugerenciaCategoria,
} from "./tipos";
import {
  categoriaCompatibleConBackend,
  claveCategoriaGrupo,
  leerHistorialAprendidoLocal,
  normalizarCategoriaGrupo,
  normalizarTextoCompra,
  registrarAprendizajeLocal,
  type StorageLike,
} from "./sugerencias";

export {
  categoriaCompatibleConBackend,
  claveCategoriaGrupo,
  leerHistorialAprendidoLocal,
  registrarAprendizajeLocal,
};

/**
 * Consulta la sugerencia de categoría al backend Tauri (`sugerir_categoria`)
 * usando el catálogo y el historial reales del libro local.
 */
export async function consultarSugerenciaCategoria(
  texto: string,
  historialLocal: MovimientoHistorialSugerencia[],
  categorias: Categoria[],
): Promise<SugerenciaCategoria | null> {
  if (!normalizarTextoCompra(texto)) return null;
  void historialLocal;
  void categorias;
  const respuesta = await invoke<
    (SugerenciaCategoria & { categoriaId: string }) | null
  >("sugerir_categoria", { texto });
  return respuesta
    ? { ...respuesta, categoriaValor: respuesta.categoriaId }
    : null;
}

/**
 * Obtiene la categoría configurada para un grupo (null si usa "Otros gastos" por defecto).
 * Consulta el comando Tauri `obtener_categoria_grupo`.
 */
export async function obtenerCategoriaGrupo(
  usuarioId: string,
  grupoId: string,
  getStorage?: () => StorageLike,
): Promise<string | null> {
  void usuarioId;
  void getStorage;
  return invoke<string | null>("obtener_categoria_grupo", { grupoId });
}

/**
 * Guarda la categoría para las partes futuras de un grupo.
 * Pasar null o "Otros gastos" vuelve al comportamiento por defecto ("Otros gastos").
 */
export async function guardarCategoriaGrupo(
  usuarioId: string,
  grupoId: string,
  categoria: string | null,
  getStorage?: () => StorageLike,
): Promise<string | null> {
  void usuarioId;
  void getStorage;
  return invoke<string | null>("elegir_categoria_grupo", {
    grupoId,
    categoria: normalizarCategoriaGrupo(categoria),
  });
}
