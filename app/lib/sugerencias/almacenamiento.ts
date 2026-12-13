import type { MovimientoHistorialSugerencia } from "../tipos";
import { DATOS_PRUEBA_HISTORIAL } from "./diccionario.ts";
import {
  CATEGORIA_DEFECTO_GRUPO,
  normalizarTextoCompra,
} from "./normalizacion.ts";

const CLAVE_HISTORIAL_PRUEBA = "cuentas_claras:e9:historial_sugerencias";
const PREFIJO_CATEGORIA_GRUPO = "cuentas_claras:e9:categoria_grupo";

export type StorageLike = Pick<Storage, "getItem" | "setItem" | "removeItem">;

function obtenerStorageSeguro(
  getStorage?: () => StorageLike,
): StorageLike | null {
  try {
    if (getStorage) return getStorage();
    if (typeof window !== "undefined" && window.localStorage) {
      return window.localStorage;
    }
    return null;
  } catch {
    return null;
  }
}

export function claveCategoriaGrupo(
  usuarioId: string,
  grupoId: string,
): string {
  const usuario = usuarioId.trim() || "local";
  return `${PREFIJO_CATEGORIA_GRUPO}:${usuario}:${grupoId}`;
}

export function leerHistorialAprendidoLocal(
  getStorage?: () => StorageLike,
): MovimientoHistorialSugerencia[] {
  const storage = obtenerStorageSeguro(getStorage);
  if (!storage) return [...DATOS_PRUEBA_HISTORIAL];
  try {
    const raw = storage.getItem(CLAVE_HISTORIAL_PRUEBA);
    if (!raw) return [...DATOS_PRUEBA_HISTORIAL];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [...DATOS_PRUEBA_HISTORIAL];
    return [
      ...DATOS_PRUEBA_HISTORIAL,
      ...(parsed as MovimientoHistorialSugerencia[]),
    ];
  } catch {
    return [...DATOS_PRUEBA_HISTORIAL];
  }
}

export function registrarAprendizajeLocal(
  nota: string,
  categoriaValor: string,
  fecha: string,
  getStorage?: () => StorageLike,
): MovimientoHistorialSugerencia[] {
  const notaLimpia = nota.trim();
  const catLimpia = categoriaValor.trim();
  if (!notaLimpia || !catLimpia) {
    return leerHistorialAprendidoLocal(getStorage);
  }
  const storage = obtenerStorageSeguro(getStorage);
  let propios: MovimientoHistorialSugerencia[] = [];
  if (storage) {
    try {
      const raw = storage.getItem(CLAVE_HISTORIAL_PRUEBA);
      if (raw) {
        const parsed: unknown = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          propios = parsed as MovimientoHistorialSugerencia[];
        }
      }
    } catch {
      propios = [];
    }
  }
  const siguienteOrden = DATOS_PRUEBA_HISTORIAL.length + propios.length + 1;
  // Si no nos pasan una fecha usamos la fecha actual en UTC (YYYY-MM-DD)
  const hoy = new Date();
  const dia = String(hoy.getUTCDate()).padStart(2, "0");
  const mes = String(hoy.getUTCMonth() + 1).padStart(2, "0");
  const fechaUtc = `${hoy.getUTCFullYear()}-${mes}-${dia}`;
  propios.push({
    nota: notaLimpia,
    categoriaValor: catLimpia,
    categoriaEtiqueta: catLimpia,
    fecha: fecha || fechaUtc,
    orden: siguienteOrden,
  });
  if (storage) {
    try {
      storage.setItem(CLAVE_HISTORIAL_PRUEBA, JSON.stringify(propios));
    } catch {
      // Ignora cuotas llenas o modo privado
    }
  }
  return [...DATOS_PRUEBA_HISTORIAL, ...propios];
}

export function leerCategoriaGrupoLocal(
  usuarioId: string,
  grupoId: string,
  getStorage?: () => StorageLike,
): string | null {
  const storage = obtenerStorageSeguro(getStorage);
  if (!storage) return null;
  try {
    const guardada = storage.getItem(claveCategoriaGrupo(usuarioId, grupoId));
    return guardada && guardada.trim() ? guardada.trim() : null;
  } catch {
    return null;
  }
}

export function normalizarCategoriaGrupo(
  categoria: string | null,
): string | null {
  const limpia = categoria?.trim() ?? "";
  if (
    !limpia ||
    normalizarTextoCompra(limpia) ===
      normalizarTextoCompra(CATEGORIA_DEFECTO_GRUPO)
  ) {
    return null;
  }
  return limpia;
}

export function guardarCategoriaGrupoLocal(
  usuarioId: string,
  grupoId: string,
  categoria: string | null,
  getStorage?: () => StorageLike,
): string | null {
  const valorFinal = normalizarCategoriaGrupo(categoria);
  const storage = obtenerStorageSeguro(getStorage);
  if (storage) {
    try {
      const clave = claveCategoriaGrupo(usuarioId, grupoId);
      if (valorFinal) {
        storage.setItem(clave, valorFinal);
      } else {
        storage.removeItem(clave);
      }
    } catch {
      // Ignora errores de almacenamiento del navegador
    }
  }
  return valorFinal;
}
