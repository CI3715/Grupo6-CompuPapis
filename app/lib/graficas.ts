// Geometría de las gráficas SVG. Los montos llegan como texto exacto desde Rust;
// aquí solo se convierten a número para calcular posiciones, nunca para mostrarlos.

export interface SegmentoBarra {
  inicio: number; // fracción 0..1 del ancho
  ancho: number; // fracción 0..1 del ancho
}

export interface Punto {
  x: number;
  y: number;
}

const MESES = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

function aNumero(valor: string | null): number | null {
  if (valor === null) return null;
  const n = Number(valor);
  return Number.isFinite(n) ? n : null;
}

// Barras horizontales; admite negativos (el cero queda donde corresponda).
export function segmentosBarras(valores: (string | null)[]): (SegmentoBarra | null)[] {
  const nums = valores.map(aNumero);
  const validos = nums.filter((n): n is number => n !== null);
  const min = Math.min(0, ...validos);
  const max = Math.max(0, ...validos);
  const rango = max - min || 1;
  const cero = -min / rango;
  return nums.map((n) => {
    if (n === null) return null;
    const p = (n - min) / rango;
    return { inicio: Math.min(cero, p), ancho: Math.abs(p - cero) };
  });
}

// Posición horizontal del índice i de n, dentro de un área con margen.
export function posicionX(i: number, n: number, ancho: number, margen: number): number {
  if (n <= 1) return ancho / 2;
  return margen + (i * (ancho - 2 * margen)) / (n - 1);
}

// Puntos de una línea; los valores nulos (tasa faltante) no se dibujan.
export function puntosLinea(
  valores: (string | null)[],
  ancho: number,
  alto: number,
  margen: number,
): (Punto | null)[] {
  const nums = valores.map(aNumero);
  const validos = nums.filter((n): n is number => n !== null);
  if (validos.length === 0) return nums.map(() => null);
  let min = Math.min(...validos);
  let max = Math.max(...validos);
  if (min === max) {
    min -= 1;
    max += 1;
  }
  return nums.map((v, i) =>
    v === null
      ? null
      : {
          x: posicionX(i, nums.length, ancho, margen),
          y: margen + (1 - (v - min) / (max - min)) * (alto - 2 * margen),
        },
  );
}

// Trazo SVG; un punto nulo corta la línea en vez de unir sus vecinos.
export function trazoLinea(puntos: (Punto | null)[]): string {
  const partes: string[] = [];
  let abierto = false;
  for (const p of puntos) {
    if (!p) {
      abierto = false;
      continue;
    }
    partes.push(`${abierto ? "L" : "M"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`);
    abierto = true;
  }
  return partes.join(" ");
}

// "2026-01" -> "ene 26"
export function etiquetaMes(mes: string): string {
  const [anio, m] = mes.split("-");
  const nombre = MESES[Number(m) - 1];
  return nombre && anio ? `${nombre} ${anio.slice(2)}` : mes;
}

// Índices de los meses con etiqueta visible (como máximo `maximo`).
export function indicesEtiquetas(n: number, maximo = 6): number[] {
  if (n <= 0) return [];
  const paso = Math.ceil(n / maximo);
  const indices: number[] = [];
  for (let i = 0; i < n; i += paso) indices.push(i);
  return indices;
}

export interface Columna {
  y: number;
  alto: number;
}

export interface MesAgrupado {
  centro: number;
  ingresos: Columna | null;
  gastos: Columna | null;
  neto: Punto | null;
}

// Centro de la banda i de n (barras), en unidades del SVG.
export function centroBanda(i: number, n: number, ancho: number, margen: number): number {
  return margen + ((i + 0.5) * (ancho - 2 * margen)) / Math.max(n, 1);
}

// Columnas de ingresos y gastos desde el cero, y punto del neto; todo en una escala común.
export function geometriaAgrupada(
  meses: { ingresos: string | null; gastos: string | null; neto: string | null }[],
  ancho: number,
  alto: number,
  margen: number,
): { cero: number; meses: MesAgrupado[] } {
  const nums = meses.map((m) => ({
    i: aNumero(m.ingresos),
    g: aNumero(m.gastos),
    n: aNumero(m.neto),
  }));
  const todos = nums
    .flatMap((m) => [m.i, m.g, m.n])
    .filter((v): v is number => v !== null);
  const min = Math.min(0, ...todos);
  const max = Math.max(0, ...todos);
  const rango = max - min || 1;
  const y = (v: number) => margen + (1 - (v - min) / rango) * (alto - 2 * margen);
  const cero = y(0);
  const col = (v: number | null): Columna | null =>
    v === null ? null : { y: Math.min(y(v), cero), alto: Math.abs(y(v) - cero) };
  return {
    cero,
    meses: nums.map((m, i) => {
      const centro = centroBanda(i, nums.length, ancho, margen);
      return {
        centro,
        ingresos: col(m.i),
        gastos: col(m.g),
        neto: m.n === null ? null : { x: centro, y: y(m.n) },
      };
    }),
  };
}