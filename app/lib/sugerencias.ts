/**
 * Motor local y determinista de sugerencias de categoría (RF-INF-06, Sección 2.4)
 * y resolución de categoría por defecto en grupos (Sección 2.1).
 *
 * Todo se ejecuta 100% en el dispositivo: ninguna palabra de compra sale hacia
 * el servidor ni a servicios externos (RNF-02, RNF-03, INV-16).
 */

import type {
  Categoria,
  ConfigCategoriaGrupo,
  MovimientoHistorialSugerencia,
  SugerenciaCategoria,
} from "./tipos";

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

/**
 * Diccionario de fábrica por categoría/subcategoría (Sección 2.4 paso 4).
 * Cada entrada puede apuntar a una subcategoría (ej. "Transporte › Gasolina")
 * con respaldo en su categoría padre ("Transporte") si aún no existen subcategorías.
 */
interface ReglaDiccionario {
  palabras: string[];
  etiquetaPreferida: string;
  categoriaPadre: string;
}

export const DICCIONARIO_FABRICA: ReglaDiccionario[] = [
  {
    palabras: [
      "farmacia",
      "farmatodo",
      "locatel",
      "medicina",
      "medicamento",
      "medico",
      "doctor",
      "clinica",
      "hospital",
      "laboratorio",
      "consulta",
      "odontologo",
    ],
    etiquetaPreferida: "Salud",
    categoriaPadre: "Salud",
  },
  {
    palabras: ["gasolina", "combustible", "estacion", "bomba", "diesel"],
    etiquetaPreferida: "Transporte › Gasolina",
    categoriaPadre: "Transporte",
  },
  {
    palabras: [
      "taxi",
      "uber",
      "ridery",
      "yummy",
      "pasaje",
      "metro",
      "autobus",
      "transporte",
      "peaje",
    ],
    etiquetaPreferida: "Transporte › Taxi",
    categoriaPadre: "Transporte",
  },
  {
    palabras: [
      "mercado",
      "supermercado",
      "automercado",
      "bodegon",
      "abasto",
      "verduras",
      "frutas",
      "carniceria",
      "panaderia",
    ],
    etiquetaPreferida: "Alimentación › Mercado",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: [
      "restaurante",
      "restaurant",
      "pizza",
      "hamburguesa",
      "almuerzo",
      "cena",
      "desayuno",
      "cafe",
      "cafeteria",
      "sushi",
      "arepa",
    ],
    etiquetaPreferida: "Alimentación › Restaurantes",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: ["delivery", "pedidosya", "domicilio", "envio"],
    etiquetaPreferida: "Alimentación › Delivery",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: [
      "internet",
      "electricidad",
      "luz",
      "agua",
      "telefono",
      "saldo",
      "cantv",
      "movistar",
      "digitel",
      "condominio",
      "alquiler",
      "gas",
    ],
    etiquetaPreferida: "Servicios",
    categoriaPadre: "Servicios",
  },
  {
    palabras: [
      "universidad",
      "colegio",
      "matricula",
      "curso",
      "libro",
      "libros",
      "cuaderno",
      "papeleria",
      "clases",
    ],
    etiquetaPreferida: "Educación",
    categoriaPadre: "Educación",
  },
  {
    palabras: [
      "cine",
      "netflix",
      "spotify",
      "concierto",
      "teatro",
      "juego",
      "videojuego",
      "steam",
      "disney",
      "entrada",
    ],
    etiquetaPreferida: "Entretenimiento",
    categoriaPadre: "Entretenimiento",
  },
];

/**
 * Datos de prueba basados en los ejemplos de la Entrega 9 (página 4 del PDF)
 * para trabajar y testear el frontend antes de integrar el backend final.
 */
export const DATOS_PRUEBA_SUBCATEGORIAS: Categoria[] = [
  {
    id: "cat-alim-mercado",
    nombre: "Mercado",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-alim-restaurantes",
    nombre: "Restaurantes",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-alim-delivery",
    nombre: "Delivery",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-trans-gasolina",
    nombre: "Gasolina",
    tipo: "gasto",
    padreId: "cat-trans",
    nombrePadre: "Transporte",
    archivada: false,
  },
  {
    id: "cat-trans-taxi",
    nombre: "Taxi",
    tipo: "gasto",
    padreId: "cat-trans",
    nombrePadre: "Transporte",
    archivada: false,
  },
];

export const DATOS_PRUEBA_HISTORIAL: MovimientoHistorialSugerencia[] = [
  {
    nota: "Mercado del sábado",
    categoriaValor: "Alimentación › Mercado",
    categoriaEtiqueta: "Alimentación › Mercado",
    fecha: "2026-11-03",
    orden: 1,
  },
  {
    nota: "Gasolina bomba Las Mercedes",
    categoriaValor: "Transporte › Gasolina",
    categoriaEtiqueta: "Transporte › Gasolina",
    fecha: "2026-11-08",
    orden: 2,
  },
  {
    nota: "Pizza con amigos",
    categoriaValor: "Alimentación › Restaurantes",
    categoriaEtiqueta: "Alimentación › Restaurantes",
    fecha: "2026-11-10",
    orden: 3,
  },
];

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
function esMasReciente(
  fechaA: string,
  ordenA: number,
  fechaB: string,
  ordenB: number,
): boolean {
  if (fechaA !== fechaB) return fechaA > fechaB;
  return ordenA > ordenB;
}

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

  // Identificar padres archivados para que sus subcategorías tampoco se sugieran (Sección 2.1.2)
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
    // Nunca se sugieren categorías archivadas ni inexistentes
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

  // Paso 4: Diccionario de fábrica
  const palabrasSet = new Set(palabras);
  for (const regla of DICCIONARIO_FABRICA) {
    const coincidencia = regla.palabras.find((p) => palabrasSet.has(p));
    if (!coincidencia) continue;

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
        motivo: `diccionario de fábrica («${coincidencia}»)`,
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
  // Si no nos pasan una fecha usamos la del dispositivo
  const hoy = new Date();
  const dia = String(hoy.getDate()).padStart(2, "0");
  const mes = String(hoy.getMonth() + 1).padStart(2, "0");
  const fechaLocal = `${hoy.getFullYear()}-${mes}-${dia}`;
  propios.push({
    nota: notaLimpia,
    categoriaValor: catLimpia,
    categoriaEtiqueta: catLimpia,
    fecha: fecha || fechaLocal,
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
