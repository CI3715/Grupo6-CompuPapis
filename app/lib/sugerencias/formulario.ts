import type {
  Categoria,
  ConfigCategoriaGrupo,
  SugerenciaCategoria,
} from "../tipos";
import { DATOS_PRUEBA_SUBCATEGORIAS } from "./diccionario.ts";
import {
  CATEGORIA_DEFECTO_GRUPO,
  etiquetaCategoria,
  normalizarTextoCompra,
} from "./normalizacion.ts";

/**
 * Combina las categorías provenientes del backend con las subcategorías de prueba
 * (solo si el backend todavía devuelve categorías planas sin subcategorías).
 */
export function combinarCategoriasConPrueba(
  categoriasBackend: Categoria[],
): Categoria[] {
  const yaTieneSubcategorias = categoriasBackend.some((c) =>
    Boolean(c.nombrePadre),
  );
  if (yaTieneSubcategorias) {
    return categoriasBackend;
  }
  const baseGastos: Categoria[] =
    categoriasBackend.length > 0
      ? categoriasBackend
      : [
          { nombre: "Alimentación", tipo: "gasto" },
          { nombre: "Transporte", tipo: "gasto" },
          { nombre: "Servicios", tipo: "gasto" },
          { nombre: "Salud", tipo: "gasto" },
          { nombre: "Educación", tipo: "gasto" },
          { nombre: "Entretenimiento", tipo: "gasto" },
          { nombre: "Otros gastos", tipo: "gasto" },
        ];

  const existentes = new Set(
    baseGastos.map((c) => normalizarTextoCompra(etiquetaCategoria(c))),
  );
  const combinadas = [...baseGastos];
  for (const sub of DATOS_PRUEBA_SUBCATEGORIAS) {
    const clave = normalizarTextoCompra(etiquetaCategoria(sub));
    if (!existentes.has(clave)) {
      combinadas.push(sub);
    }
  }
  return combinadas;
}

/**
 * Devuelve solo las categorías y subcategorías activas de gasto (excluyendo archivadas).
 */
export function listarCategoriasGastoActivas(
  categorias: Categoria[],
): { valor: string; etiqueta: string; padre: string | null }[] {
  const padresArchivados = new Set(
    categorias
      .filter((c) => c.tipo === "gasto" && !c.nombrePadre && c.archivada)
      .map((c) => normalizarTextoCompra(c.nombre)),
  );

  return categorias
    .filter((c) => {
      if (c.tipo !== "gasto" || c.archivada) return false;
      if (
        c.nombrePadre &&
        padresArchivados.has(normalizarTextoCompra(c.nombrePadre))
      ) {
        return false;
      }
      return true;
    })
    .map((c) => {
      const etiqueta = etiquetaCategoria(c);
      return {
        valor: etiqueta,
        etiqueta,
        padre: c.nombrePadre ?? null,
      };
    });
}

/**
 * Resuelve la categoría efectiva que se muestra para un grupo:
 * si el grupo no tiene categoría elegida (o la elegida fue archivada), muestra "Otros gastos".
 */
export function resolverCategoriaGrupo(
  grupoId: string,
  categoriaElegida: string | null | undefined,
  categorias: Categoria[],
): ConfigCategoriaGrupo {
  const limpia = categoriaElegida?.trim() ?? "";
  if (
    !limpia ||
    normalizarTextoCompra(limpia) ===
      normalizarTextoCompra(CATEGORIA_DEFECTO_GRUPO)
  ) {
    return {
      grupoId,
      categoriaMostrada: CATEGORIA_DEFECTO_GRUPO,
      categoriaElegida: null,
      esPorDefecto: true,
    };
  }

  const activas = listarCategoriasGastoActivas(categorias);
  const encontrada = activas.find(
    (c) => normalizarTextoCompra(c.valor) === normalizarTextoCompra(limpia),
  );
  if (!encontrada) {
    return {
      grupoId,
      categoriaMostrada: CATEGORIA_DEFECTO_GRUPO,
      categoriaElegida: null,
      esPorDefecto: true,
    };
  }

  return {
    grupoId,
    categoriaMostrada: encontrada.etiqueta,
    categoriaElegida: encontrada.valor,
    esPorDefecto: false,
  };
}

/**
 * Estado del campo de categoría en el formulario de gastos manuales:
 * controla si el valor actual vino de una sugerencia o de una selección manual del usuario.
 */
export interface EstadoSeleccionCategoria {
  categoriaSeleccionada: string;
  seleccionManual: boolean;
  sugerencia: SugerenciaCategoria | null;
  mostrandoComoSugerida: boolean;
}

export function aplicarSugerenciaEnFormulario(
  actual: EstadoSeleccionCategoria,
  nuevaSugerencia: SugerenciaCategoria | null,
): EstadoSeleccionCategoria {
  if (!nuevaSugerencia) {
    return {
      categoriaSeleccionada: actual.seleccionManual
        ? actual.categoriaSeleccionada
        : "",
      seleccionManual: actual.seleccionManual,
      sugerencia: null,
      mostrandoComoSugerida: false,
    };
  }

  if (actual.seleccionManual) {
    const coincideConManual =
      normalizarTextoCompra(actual.categoriaSeleccionada) ===
      normalizarTextoCompra(nuevaSugerencia.categoriaValor);
    return {
      categoriaSeleccionada: actual.categoriaSeleccionada,
      seleccionManual: true,
      sugerencia: nuevaSugerencia,
      mostrandoComoSugerida: coincideConManual,
    };
  }

  return {
    categoriaSeleccionada: nuevaSugerencia.categoriaValor,
    seleccionManual: false,
    sugerencia: nuevaSugerencia,
    mostrandoComoSugerida: true,
  };
}

export function seleccionarCategoriaManual(
  actual: EstadoSeleccionCategoria,
  categoriaValor: string,
): EstadoSeleccionCategoria {
  return {
    categoriaSeleccionada: categoriaValor,
    seleccionManual: true,
    sugerencia: actual.sugerencia,
    mostrandoComoSugerida: false,
  };
}

export function aceptarSugerenciaActual(
  actual: EstadoSeleccionCategoria,
): EstadoSeleccionCategoria {
  if (!actual.sugerencia) return actual;
  return {
    categoriaSeleccionada: actual.sugerencia.categoriaValor,
    seleccionManual: false,
    sugerencia: actual.sugerencia,
    mostrandoComoSugerida: true,
  };
}

/**
 * Cuando el usuario confirma un gasto con una subcategoría de prueba (ej. "Alimentación › Mercado")
 * mientras el backend todavía espera categorías planas de la Entrega 3, esta función resuelve
 * el nombre compatible con el backend actual sin perder el aprendizaje local de la subcategoría.
 */
export function categoriaCompatibleConBackend(
  categoriaSeleccionada: string,
  categoriasBackend: Categoria[],
): string {
  const exacta = categoriasBackend.find(
    (c) =>
      c.tipo === "gasto" &&
      normalizarTextoCompra(c.nombre) ===
        normalizarTextoCompra(categoriaSeleccionada),
  );
  if (exacta) return exacta.nombre;

  if (categoriaSeleccionada.includes("›")) {
    const padre = categoriaSeleccionada.split("›")[0]?.trim() ?? "";
    const padreBackend = categoriasBackend.find(
      (c) =>
        c.tipo === "gasto" &&
        normalizarTextoCompra(c.nombre) === normalizarTextoCompra(padre),
    );
    if (padreBackend) return padreBackend.nombre;
  }

  return categoriaSeleccionada;
}
