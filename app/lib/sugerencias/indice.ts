import type {
  Categoria,
  MovimientoHistorialSugerencia,
  SugerenciaCategoria,
} from "../tipos";
import { DICCIONARIO_FABRICA } from "./diccionario.ts";
import {
  esMasReciente,
  etiquetaCategoria,
  extraerPalabrasSignificativas,
  normalizarTextoCompra,
} from "./normalizacion.ts";

export interface IndiceSugerencias {
  categoriasActivasPorClave: Map<
    string,
    { valor: string; etiqueta: string; padre: string | null }
  >;
  exactos: Map<
    string,
    Map<
      string,
      {
        conteo: number;
        ultimaFecha: string;
        ultimoOrden: number;
        ejemploNota: string;
      }
    >
  >;
  porPalabra: Map<
    string,
    Map<
      string,
      {
        conteo: number;
        ultimaFecha: string;
        ultimoOrden: number;
        ejemploNota: string;
      }
    >
  >;
}

/**
 * Construye un índice invertido de categorías activas e historial para que,
 * incluso con 50.000 movimientos, cada consulta de sugerencia tarde < 200 ms.
 */
export function construirIndiceSugerencias(
  historial: MovimientoHistorialSugerencia[],
  categorias: Categoria[],
): IndiceSugerencias {
  const categoriasActivasPorClave = new Map<
    string,
    { valor: string; etiqueta: string; padre: string | null }
  >();

  const padresArchivados = new Set<string>();
  for (const cat of categorias) {
    if (cat.tipo === "gasto" && !cat.nombrePadre && cat.archivada) {
      padresArchivados.add(normalizarTextoCompra(cat.nombre));
    }
  }

  for (const cat of categorias) {
    if (cat.tipo !== "gasto" || cat.archivada) continue;
    if (
      cat.nombrePadre &&
      padresArchivados.has(normalizarTextoCompra(cat.nombrePadre))
    ) {
      continue;
    }
    const etiqueta = etiquetaCategoria(cat);
    const entrada = {
      valor: etiqueta,
      etiqueta,
      padre: cat.nombrePadre ?? null,
    };
    categoriasActivasPorClave.set(normalizarTextoCompra(etiqueta), entrada);
    if (cat.id) {
      categoriasActivasPorClave.set(cat.id, entrada);
    }
  }

  const exactos: IndiceSugerencias["exactos"] = new Map();
  const porPalabra: IndiceSugerencias["porPalabra"] = new Map();

  for (const mov of historial) {
    const claveCat =
      categoriasActivasPorClave.get(mov.categoriaValor) ??
      categoriasActivasPorClave.get(
        normalizarTextoCompra(mov.categoriaEtiqueta),
      );
    if (!claveCat) continue;

    const notaNorm = normalizarTextoCompra(mov.nota);
    if (!notaNorm) continue;

    let mapaExacto = exactos.get(notaNorm);
    if (!mapaExacto) {
      mapaExacto = new Map();
      exactos.set(notaNorm, mapaExacto);
    }
    const actualEx = mapaExacto.get(claveCat.valor);
    if (!actualEx) {
      mapaExacto.set(claveCat.valor, {
        conteo: 1,
        ultimaFecha: mov.fecha,
        ultimoOrden: mov.orden,
        ejemploNota: mov.nota.trim(),
      });
    } else {
      actualEx.conteo += 1;
      if (
        esMasReciente(
          mov.fecha,
          mov.orden,
          actualEx.ultimaFecha,
          actualEx.ultimoOrden,
        )
      ) {
        actualEx.ultimaFecha = mov.fecha;
        actualEx.ultimoOrden = mov.orden;
        actualEx.ejemploNota = mov.nota.trim();
      }
    }

    const palabras = extraerPalabrasSignificativas(notaNorm);
    for (const palabra of palabras) {
      let mapaPalabra = porPalabra.get(palabra);
      if (!mapaPalabra) {
        mapaPalabra = new Map();
        porPalabra.set(palabra, mapaPalabra);
      }
      const actualPal = mapaPalabra.get(claveCat.valor);
      if (!actualPal) {
        mapaPalabra.set(claveCat.valor, {
          conteo: 1,
          ultimaFecha: mov.fecha,
          ultimoOrden: mov.orden,
          ejemploNota: mov.nota.trim(),
        });
      } else {
        actualPal.conteo += 1;
        if (
          esMasReciente(
            mov.fecha,
            mov.orden,
            actualPal.ultimaFecha,
            actualPal.ultimoOrden,
          )
        ) {
          actualPal.ultimaFecha = mov.fecha;
          actualPal.ultimoOrden = mov.orden;
          actualPal.ejemploNota = mov.nota.trim();
        }
      }
    }
  }

  return { categoriasActivasPorClave, exactos, porPalabra };
}

/**
 * Consulta una sugerencia contra un índice ya construido (complejidad O(palabras_texto)).
 */
export function sugerirDesdeIndice(
  texto: string,
  indice: IndiceSugerencias,
): SugerenciaCategoria | null {
  const textoNorm = normalizarTextoCompra(texto);
  if (!textoNorm) return null;

  // Paso 2: Historial, coincidencia exacta
  const candidatosExactos = indice.exactos.get(textoNorm);
  if (candidatosExactos && candidatosExactos.size > 0) {
    let mejorCat = "";
    let mejorConteo = -1;
    let mejorFecha = "";
    let mejorOrden = -1;
    let mejorNota = "";

    for (const [catValor, info] of candidatosExactos) {
      const gana =
        info.conteo > mejorConteo ||
        (info.conteo === mejorConteo &&
          esMasReciente(
            info.ultimaFecha,
            info.ultimoOrden,
            mejorFecha,
            mejorOrden,
          ));
      if (gana) {
        mejorCat = catValor;
        mejorConteo = info.conteo;
        mejorFecha = info.ultimaFecha;
        mejorOrden = info.ultimoOrden;
        mejorNota = info.ejemploNota;
      }
    }

    const meta = indice.categoriasActivasPorClave.get(
      normalizarTextoCompra(mejorCat),
    );
    if (meta) {
      return {
        categoriaValor: meta.valor,
        etiqueta: meta.etiqueta,
        categoriaPadre: meta.padre,
        motivo: `la usaste en «${mejorNota}»`,
        origen: "historial_exacto",
      };
    }
  }

  // Paso 3: Historial, palabras significativas en común
  const palabras = extraerPalabrasSignificativas(textoNorm);
  if (palabras.length > 0) {
    const acumulador = new Map<
      string,
      {
        puntaje: number;
        ultimaFecha: string;
        ultimoOrden: number;
        ejemploNota: string;
      }
    >();

    for (const palabra of palabras) {
      const entradas = indice.porPalabra.get(palabra);
      if (!entradas) continue;
      for (const [catValor, info] of entradas) {
        const prev = acumulador.get(catValor);
        if (!prev) {
          acumulador.set(catValor, {
            puntaje: info.conteo,
            ultimaFecha: info.ultimaFecha,
            ultimoOrden: info.ultimoOrden,
            ejemploNota: info.ejemploNota,
          });
        } else {
          prev.puntaje += info.conteo;
          if (
            esMasReciente(
              info.ultimaFecha,
              info.ultimoOrden,
              prev.ultimaFecha,
              prev.ultimoOrden,
            )
          ) {
            prev.ultimaFecha = info.ultimaFecha;
            prev.ultimoOrden = info.ultimoOrden;
            prev.ejemploNota = info.ejemploNota;
          }
        }
      }
    }

    if (acumulador.size > 0) {
      let mejorCat = "";
      let mejorPuntaje = -1;
      let mejorFecha = "";
      let mejorOrden = -1;
      let mejorNota = "";

      for (const [catValor, info] of acumulador) {
        const gana =
          info.puntaje > mejorPuntaje ||
          (info.puntaje === mejorPuntaje &&
            esMasReciente(
              info.ultimaFecha,
              info.ultimoOrden,
              mejorFecha,
              mejorOrden,
            ));
        if (gana) {
          mejorCat = catValor;
          mejorPuntaje = info.puntaje;
          mejorFecha = info.ultimaFecha;
          mejorOrden = info.ultimoOrden;
          mejorNota = info.ejemploNota;
        }
      }

      const meta = indice.categoriasActivasPorClave.get(
        normalizarTextoCompra(mejorCat),
      );
      if (meta) {
        return {
          categoriaValor: meta.valor,
          etiqueta: meta.etiqueta,
          categoriaPadre: meta.padre,
          motivo: `palabra en común con «${mejorNota}»`,
          origen: "historial_palabras",
        };
      }
    }
  }

  // Paso 4: Palabras clave habituales (con soporte de singular/plural)
  const palabrasExpandidas = new Map<string, string>();
  for (const w of palabras) {
    palabrasExpandidas.set(w, w);
    if (w.length > 4 && w.endsWith("es")) {
      const raizEs = w.slice(0, -2);
      if (!palabrasExpandidas.has(raizEs)) palabrasExpandidas.set(raizEs, w);
    }
    if (w.length > 3 && w.endsWith("s")) {
      const raizS = w.slice(0, -1);
      if (!palabrasExpandidas.has(raizS)) palabrasExpandidas.set(raizS, w);
    }
  }
  for (const regla of DICCIONARIO_FABRICA) {
    const claveCoincidencia = regla.palabras.find((p) =>
      palabrasExpandidas.has(p),
    );
    if (!claveCoincidencia) continue;
    const palabraMostrada =
      palabrasExpandidas.get(claveCoincidencia) ?? claveCoincidencia;

    const meta =
      indice.categoriasActivasPorClave.get(
        normalizarTextoCompra(regla.etiquetaPreferida),
      ) ??
      indice.categoriasActivasPorClave.get(
        normalizarTextoCompra(regla.categoriaPadre),
      );
    if (meta) {
      return {
        categoriaValor: meta.valor,
        etiqueta: meta.etiqueta,
        categoriaPadre: meta.padre,
        motivo: `relacionada con «${palabraMostrada}»`,
        origen: "diccionario",
      };
    }
  }

  // Paso 5: Sin sugerencia (nunca adivina "Otros gastos")
  return null;
}

/**
 * Función directa para sugerir una categoría a partir del texto de compra.
 */
export function sugerirCategoriaLocal(
  texto: string,
  historial: MovimientoHistorialSugerencia[],
  categorias: Categoria[],
): SugerenciaCategoria | null {
  const indice = construirIndiceSugerencias(historial, categorias);
  return sugerirDesdeIndice(texto, indice);
}
