/**
 * Funciones puras de presentación, fechas y validaciones previas para
 * Presupuestos Mensuales (RF-PRE-01..03), Informe de Gastos por Categoría (RF-INF-02)
 * y Avisos de presupuesto.
 *
 * Los cálculos exactos en moneda base, cruces de umbral y tasas históricas
 * viven en el núcleo Rust; este módulo solo ayuda a formatear y validar la UI.
 */

import type {
  AvancePresupuestoMensual,
  AvisoPresupuesto,
  CategoriaNodo,
  ErrorDominio,
  EstadoPresupuesto,
  ResultadoAvancePresupuesto,
} from "./tipos";

const MESES_ES = [
  "enero",
  "febrero",
  "marzo",
  "abril",
  "mayo",
  "junio",
  "julio",
  "agosto",
  "septiembre",
  "octubre",
  "noviembre",
  "diciembre",
];

/** Extrae el mes calendario YYYY-MM a partir de una fecha ISO YYYY-MM-DD. */
export function mesDesdeFechaIso(fechaIso: string): string {
  const limpia = fechaIso.trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(limpia)) {
    return limpia.slice(0, 7);
  }
  if (/^\d{4}-\d{2}$/.test(limpia)) {
    return limpia;
  }
  const hoy = new Date();
  return `${hoy.getUTCFullYear()}-${String(hoy.getUTCMonth() + 1).padStart(2, "0")}`;
}

/** Calcula el último día calendario de un año y mes (1..12). */
export function ultimoDiaDelMes(anio: number, mes: number): number {
  return new Date(Date.UTC(anio, mes, 0)).getUTCDate();
}

/** Devuelve el rango cerrado [desde, hasta] del mes calendario de la fecha indicada. */
export function rangoMesEnCurso(fechaIso: string): {
  desde: string;
  hasta: string;
} {
  const mesStr = mesDesdeFechaIso(fechaIso);
  const [anioStr, mStr] = mesStr.split("-");
  const anio = Number(anioStr);
  const mes = Number(mStr);
  const ultimo = ultimoDiaDelMes(anio, mes);
  return {
    desde: `${anioStr}-${mStr}-01`,
    hasta: `${anioStr}-${mStr}-${String(ultimo).padStart(2, "0")}`,
  };
}

/** Desplaza un mes YYYY-MM en `delta` meses (positivo o negativo). */
export function desplazarMes(mesIso: string, delta: number): string {
  const match = /^(\d{4})-(\d{2})$/.exec(mesIso.trim());
  if (!match) return mesIso;
  const anioBase = Number(match[1]);
  const mesBase = Number(match[2]) - 1;
  const totalMeses = anioBase * 12 + mesBase + delta;
  const nuevoAnio = Math.floor(totalMeses / 12);
  const nuevoMes = ((totalMeses % 12) + 12) % 12;
  return `${String(nuevoAnio).padStart(4, "0")}-${String(nuevoMes + 1).padStart(2, "0")}`;
}

/** Convierte "2026-11" en "noviembre de 2026". */
export function formatearMesLegible(mesIso: string): string {
  const match = /^(\d{4})-(\d{2})$/.exec(mesIso.trim());
  if (!match) return mesIso;
  const anio = match[1];
  const indice = Number(match[2]) - 1;
  const nombre = MESES_ES[indice];
  if (!nombre) return mesIso;
  return `${nombre} de ${anio}`;
}

/** Etiqueta visible en español para cada estado del presupuesto. */
export function etiquetaEstadoPresupuesto(estado: EstadoPresupuesto): string {
  switch (estado) {
    case "en_orden":
      return "En orden";
    case "cerca_del_limite":
      return "Cerca del límite";
    case "excedido":
      return "Excedido";
  }
}

/** Clase CSS de insignia según el estado del presupuesto. */
export function claseBadgeEstadoPresupuesto(estado: EstadoPresupuesto): string {
  switch (estado) {
    case "en_orden":
      return "badge badge-en-orden";
    case "cerca_del_limite":
      return "badge badge-cerca";
    case "excedido":
      return "badge badge-excedido";
  }
}

/** Clase CSS del relleno de la barra de avance según el estado. */
export function claseBarraEstadoPresupuesto(estado: EstadoPresupuesto): string {
  switch (estado) {
    case "en_orden":
      return "budget-bar-fill is-en-orden";
    case "cerca_del_limite":
      return "budget-bar-fill is-cerca";
    case "excedido":
      return "budget-bar-fill is-excedido";
  }
}

/** Limita el ancho visual de la barra entre 0 y 100 sin alterar el porcentaje mostrado. */
export function anchoBarraPorcentaje(porcentaje: number): number {
  if (!Number.isFinite(porcentaje) || porcentaje <= 0) return 0;
  return Math.min(100, Math.round(porcentaje));
}

/**
 * Validación de apoyo en el formulario de presupuestos (RNF-18).
 * El núcleo Rust aplica las validaciones definitivas al guardar.
 */
export function validarFormularioPresupuesto(entrada: {
  categoriaId: string;
  monto: string;
  umbral: string;
}): ErrorDominio | null {
  if (!entrada.categoriaId.trim()) {
    return {
      campo: "categoria",
      mensaje: "Selecciona una categoría o subcategoría de gasto.",
    };
  }

  const montoLimpio = entrada.monto.trim().replace(",", ".");
  if (!montoLimpio) {
    return {
      campo: "monto",
      mensaje: "Falta poner el monto del presupuesto.",
    };
  }
  if (!/^-?\d+(\.\d+)?$/.test(montoLimpio)) {
    return {
      campo: "monto",
      mensaje: "El monto del presupuesto debe ser un número válido.",
    };
  }
  if (Number(montoLimpio) <= 0) {
    return {
      campo: "monto",
      mensaje: "El monto del presupuesto debe ser mayor que cero.",
    };
  }

  const umbralLimpio = entrada.umbral.trim();
  if (umbralLimpio !== "") {
    if (!/^\d+$/.test(umbralLimpio)) {
      return {
        campo: "umbral",
        mensaje: "El umbral de aviso debe ser un número entero entre 1 y 99.",
      };
    }
    const valorUmbral = Number(umbralLimpio);
    if (valorUmbral < 1 || valorUmbral > 99) {
      return {
        campo: "umbral",
        mensaje: "El umbral de aviso debe estar entre 1 y 99.",
      };
    }
  }

  return null;
}

/** Valida que el rango de fechas del informe esté completo y en orden. */
export function validarRangoInforme(
  desde: string,
  hasta: string,
): ErrorDominio | null {
  const d = desde.trim();
  const h = hasta.trim();
  if (!d || !h) {
    return {
      campo: "desde",
      mensaje: "Debes indicar tanto la fecha inicial como la fecha final.",
    };
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(d)) {
    return {
      campo: "desde",
      mensaje: "La fecha inicial debe tener el formato YYYY-MM-DD.",
    };
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(h)) {
    return {
      campo: "hasta",
      mensaje: "La fecha final debe tener el formato YYYY-MM-DD.",
    };
  }
  if (d > h) {
    return {
      campo: "desde",
      mensaje: "La fecha inicial no puede ser posterior a la fecha final.",
    };
  }
  return null;
}

export interface ResumenEstadosPresupuestos {
  total: number;
  enOrden: number;
  cercaDelLimite: number;
  excedidos: number;
  pendientesTasa: number;
}

/** Cuenta presupuestos por estado para las tarjetas resumen del encabezado. */
export function resumirEstadosPresupuestos(
  avances: AvancePresupuestoMensual[],
): ResumenEstadosPresupuestos {
  const resumen: ResumenEstadosPresupuestos = {
    total: avances.length,
    enOrden: 0,
    cercaDelLimite: 0,
    excedidos: 0,
    pendientesTasa: 0,
  };
  for (const item of avances) {
    if (item.resultado.tipo === "pendiente_por_tasas_faltantes") {
      resumen.pendientesTasa += 1;
      continue;
    }
    if (item.resultado.estado === "en_orden") resumen.enOrden += 1;
    else if (item.resultado.estado === "cerca_del_limite")
      resumen.cercaDelLimite += 1;
    else if (item.resultado.estado === "excedido") resumen.excedidos += 1;
  }
  return resumen;
}

export interface VistaAvancePresupuesto {
  calculado: boolean;
  etiquetaEstado: string;
  claseBadge: string;
  porcentajeTexto: string | null;
  anchoBarra: number | null;
  claseBarra: string | null;
  tasasFaltantes: string[];
}

/**
 * Resume un ResultadoAvancePresupuesto para pintarlo en la UI sin mostrar nunca
 * un porcentaje ni una barra cuando falta una tasa de cambio (INV-02).
 */
export function describirResultadoAvance(
  resultado: ResultadoAvancePresupuesto,
): VistaAvancePresupuesto {
  if (resultado.tipo === "pendiente_por_tasas_faltantes") {
    return {
      calculado: false,
      etiquetaEstado: "Tasa faltante",
      claseBadge: "badge badge-tasa-faltante",
      porcentajeTexto: null,
      anchoBarra: null,
      claseBarra: null,
      tasasFaltantes: resultado.tasasFaltantes.map((t) => t.mensaje),
    };
  }
  return {
    calculado: true,
    etiquetaEstado: etiquetaEstadoPresupuesto(resultado.estado),
    claseBadge: claseBadgeEstadoPresupuesto(resultado.estado),
    porcentajeTexto: `${resultado.porcentajeMostrado}%`,
    anchoBarra: anchoBarraPorcentaje(resultado.porcentajeMostrado),
    claseBarra: claseBarraEstadoPresupuesto(resultado.estado),
    tasasFaltantes: [],
  };
}

/** Devuelve "Padre › Subcategoría" si la categoría tiene padre, o su nombre directo. */
export function nombreCategoriaConPadre(
  nodos: CategoriaNodo[],
  categoriaId: string,
  nombreFallback: string,
): string {
  const nodo = nodos.find((n) => n.id === categoriaId);
  if (!nodo) return nombreFallback;
  if (!nodo.padreId) return nodo.nombre;
  const padre = nodos.find((p) => p.id === nodo.padreId);
  return padre ? `${padre.nombre} › ${nodo.nombre}` : nodo.nombre;
}

/** Título corto de un aviso emitido al registrar un gasto. */
export function tituloAvisoPresupuesto(aviso: AvisoPresupuesto): string {
  return aviso.tipo === "excedido"
    ? `Presupuesto excedido: ${aviso.categoriaNombre}`
    : `Cerca del límite: ${aviso.categoriaNombre}`;
}
