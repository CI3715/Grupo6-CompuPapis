/**
 * Adaptador de integración para la parte de Elías (Entrega 9):
 * - Intenta invocar los comandos Tauri del backend cuando estén disponibles.
 * - Mientras el equipo integra el backend de la Entrega 9, funciona con datos de prueba
 *   y almacenamiento local en el dispositivo (nunca envía textos de compras al servidor).
 */

import { invoke } from "@tauri-apps/api/core";
import type {
  Categoria,
  MovimientoHistorialSugerencia,
  SugerenciaCategoria,
} from "./tipos";
import {
  categoriaCompatibleConBackend,
  claveCategoriaGrupo,
  guardarCategoriaGrupoLocal,
  leerCategoriaGrupoLocal,
  leerHistorialAprendidoLocal,
  normalizarCategoriaGrupo,
  normalizarTextoCompra,
  registrarAprendizajeLocal,
  sugerirCategoriaLocal,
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
 * y, si el comando aún no está integrado, calcula la sugerencia localmente con datos de prueba.
 */
export async function consultarSugerenciaCategoria(
  texto: string,
  historialLocal: MovimientoHistorialSugerencia[],
  categorias: Categoria[],
): Promise<SugerenciaCategoria | null> {
  if (!normalizarTextoCompra(texto)) return null;
  try {
    return await invoke<SugerenciaCategoria | null>("sugerir_categoria", {
      texto,
    });
  } catch {
    return sugerirCategoriaLocal(texto, historialLocal, categorias);
  }
}

/**
 * Obtiene la categoría configurada para un grupo (null si usa "Otros gastos" por defecto).
 * Intenta primero el comando Tauri `obtener_categoria_grupo` y cae a almacenamiento local.
 */
export async function obtenerCategoriaGrupo(
  usuarioId: string,
  grupoId: string,
  getStorage?: () => StorageLike,
): Promise<string | null> {
  try {
    const desdeBackend = await invoke<string | null>(
      "obtener_categoria_grupo",
      {
        grupoId,
      },
    );
    return desdeBackend && desdeBackend.trim() ? desdeBackend.trim() : null;
  } catch {
    return leerCategoriaGrupoLocal(usuarioId, grupoId, getStorage);
  }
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
  const valorFinal = normalizarCategoriaGrupo(categoria);

  try {
    await invoke("elegir_categoria_grupo", {
      grupoId,
      categoria: valorFinal,
    });
  } catch {
    // Fallback local mientras el equipo integra el comando en Rust
  }

  return guardarCategoriaGrupoLocal(usuarioId, grupoId, valorFinal, getStorage);
}
