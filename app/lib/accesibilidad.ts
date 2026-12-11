/**
 * Utilidades puras de accesibilidad (WCAG AA) y navegación por teclado
 * para pestañas, gráficas e informes de Cuentas Claras.
 */

export type PestanaAuth = "login" | "registro";

/**
 * Resuelve la siguiente pestaña al navegar con teclado dentro de un tablist ARIA
 * (ArrowRight, ArrowLeft, Home, End). Devuelve null si la tecla no cambia de pestaña.
 */
export function siguientePestanaPorTeclado<T extends string>(
  actual: T,
  tecla: string,
  orden: readonly T[],
): T | null {
  if (orden.length === 0) return null;
  const indice = orden.indexOf(actual);
  if (indice === -1) return null;

  switch (tecla) {
    case "ArrowRight":
    case "ArrowDown":
      return orden[(indice + 1) % orden.length] ?? null;
    case "ArrowLeft":
    case "ArrowUp":
      return orden[(indice - 1 + orden.length) % orden.length] ?? null;
    case "Home":
      return orden[0] ?? null;
    case "End":
      return orden[orden.length - 1] ?? null;
    default:
      return null;
  }
}

/**
 * Calcula un ancho relativo seguro (0..100) para dibujar barras de comparación
 * en informes sin alterar ni recalcular los montos exactos devueltos por Rust.
 */
export function calcularAnchoRelativoBarra(
  valor: number | null,
  maximo: number,
): number {
  if (valor === null || !Number.isFinite(valor) || valor <= 0) return 0;
  if (!Number.isFinite(maximo) || maximo <= 0) return 0;
  return Math.max(4, Math.min(100, Math.round((valor / maximo) * 100)));
}

/**
 * Genera una descripción accesible con el valor exacto para cualquier punto o
 * barra de gráfica, respetando el formato local y los casos de tasa faltante.
 */
export function textoAccesiblePuntoGrafica(entrada: {
  etiqueta: string;
  valorFormateado: string | null;
  limiteFormateado?: string | null;
  estadoPresupuesto?: string | null;
  tasaFaltante?: string | null;
}): string {
  const {
    etiqueta,
    valorFormateado,
    limiteFormateado,
    estadoPresupuesto,
    tasaFaltante,
  } = entrada;

  if (valorFormateado === null) {
    return tasaFaltante
      ? `${etiqueta}: valor pendiente por tasa faltante (${tasaFaltante}).`
      : `${etiqueta}: valor pendiente por tasa faltante.`;
  }

  const partes = [`${etiqueta}: ${valorFormateado}`];
  if (limiteFormateado) {
    partes.push(`límite de presupuesto ${limiteFormateado}`);
  }
  if (estadoPresupuesto) {
    partes.push(`estado ${estadoPresupuesto}`);
  }
  return `${partes.join(", ")}.`;
}

/**
 * Genera un texto accesible completo para una barra de presupuesto mensual.
 * Si falta una tasa, nunca incluye un porcentaje inventado.
 */
export function textoAccesibleBarraPresupuesto(entrada: {
  categoria: string;
  gastadoFormateado: string | null;
  limiteFormateado: string;
  porcentajeMostrado: number | null;
  estadoEtiqueta: string;
  tasaFaltante?: string | null;
}): string {
  const {
    categoria,
    gastadoFormateado,
    limiteFormateado,
    porcentajeMostrado,
    estadoEtiqueta,
    tasaFaltante,
  } = entrada;

  if (gastadoFormateado === null || porcentajeMostrado === null) {
    const detalle = tasaFaltante ? ` ${tasaFaltante}` : "";
    return `${categoria}: límite ${limiteFormateado}, estado ${estadoEtiqueta}, avance no calculado por tasa faltante.${detalle}`;
  }

  return `${categoria}: gastado ${gastadoFormateado} de ${limiteFormateado} (${porcentajeMostrado}%), estado ${estadoEtiqueta}.`;
}

function canalLineal(canal255: number): number {
  const s = canal255 / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

function parsearHex(hex: string): [number, number, number] {
  const limpio = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(limpio)) {
    throw new Error(`Color hexadecimal inválido: ${hex}`);
  }
  return [
    parseInt(limpio.slice(0, 2), 16),
    parseInt(limpio.slice(2, 4), 16),
    parseInt(limpio.slice(4, 6), 16),
  ];
}

/** Calcula el ratio de contraste WCAG 2.1 (1..21) entre dos colores #RRGGBB. */
export function ratioContrasteHex(hexA: string, hexB: string): number {
  const [r1, g1, b1] = parsearHex(hexA);
  const [r2, g2, b2] = parsearHex(hexB);
  const l1 =
    0.2126 * canalLineal(r1) +
    0.7152 * canalLineal(g1) +
    0.0722 * canalLineal(b1);
  const l2 =
    0.2126 * canalLineal(r2) +
    0.7152 * canalLineal(g2) +
    0.0722 * canalLineal(b2);
  const clara = Math.max(l1, l2);
  const oscura = Math.min(l1, l2);
  return Number(((clara + 0.05) / (oscura + 0.05)).toFixed(2));
}
