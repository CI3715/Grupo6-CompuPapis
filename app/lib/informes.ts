import { invoke } from "@tauri-apps/api/core";

import type {
  AvisoMesTasas,
  FilaPatrimonio,
  FiltrosInforme,
  InformeEvolucion,
  InformeGastos,
  InformePatrimonio,
  Patrimonio,
  SubtotalPatrimonio,
  TasaFaltante,
} from "@/lib/tipos";

// Argumentos en camelCase, como el resto de comandos de la app.
// `hoy` no se envía: lo decide el backend.
const args = (f: FiltrosInforme) => ({
  desde: f.desde,
  hasta: f.hasta,
  cuentaId: f.cuentaId,
});

export function consultarInformePatrimonio(f: FiltrosInforme) {
  return invoke<InformePatrimonio>("consultar_informe_patrimonio", args(f));
}

export function consultarInformeGastos(f: FiltrosInforme) {
  return invoke<InformeGastos>("consultar_informe_gastos", args(f));
}

export function consultarInformeEvolucion(f: FiltrosInforme) {
  return invoke<InformeEvolucion>("consultar_informe_evolucion", args(f));
}

// Meses con al menos un aviso de tasa faltante. Usa la lista completa
// (`faltantes`) y cae en `tasaFaltante` solo si la lista no llegó, para que
// no se pierda ningún aviso. Un mes con valor 0 y sin avisos no aparece.
export function avisosPorMes(
  items: {
    mes: string;
    tasaFaltante: TasaFaltante | null;
    faltantes?: TasaFaltante[];
  }[],
): AvisoMesTasas[] {
  const resp: AvisoMesTasas[] = [];
  for (const it of items) {
    const lista =
      it.faltantes && it.faltantes.length > 0
        ? it.faltantes
        : it.tasaFaltante
          ? [it.tasaFaltante]
          : [];
    if (lista.length > 0) resp.push({ mes: it.mes, faltantes: lista });
  }
  return resp;
}

// Agrupa una lista plana de tasas faltantes por el mes de su fecha, sin repetir.
export function agruparPorMes(tasas: TasaFaltante[]): AvisoMesTasas[] {
  const porMes = new Map<string, TasaFaltante[]>();
  for (const t of tasas) {
    const mes = t.fecha.slice(0, 7);
    const lista = porMes.get(mes) ?? [];
    if (
      !lista.some(
        (x) =>
          x.origen === t.origen &&
          x.destino === t.destino &&
          x.fecha === t.fecha,
      )
    ) {
      lista.push(t);
    }
    porMes.set(mes, lista);
  }
  return [...porMes.entries()].map(([mes, faltantes]) => ({ mes, faltantes }));
}

export interface VistaPatrimonio {
  filas: FilaPatrimonio[];
  subtotales: SubtotalPatrimonio[];
  faltantes: Patrimonio["faltantes"];
  total: string | null; // en moneda base; null si falta una tasa
  consolidado: boolean;
  filtrada: boolean;
}

// Aplica el filtro de cuenta a toda la pantalla de patrimonio, no solo a la
// gráfica. No suma nada: con una sola cuenta, su «subtotal» y su total son
// sus propios valores, que ya vienen valorados desde Rust.
export function aplicarFiltroCuenta(
  p: Patrimonio | null,
  cuentaId: string | null,
  base: string,
  simbolo: (moneda: string) => string,
): VistaPatrimonio {
  if (!p) {
    return {
      filas: [],
      subtotales: [],
      faltantes: [],
      total: null,
      consolidado: false,
      filtrada: cuentaId !== null,
    };
  }
  if (cuentaId === null) {
    return {
      filas: p.filas,
      subtotales: p.subtotales,
      faltantes: p.faltantes,
      total: p.total,
      consolidado: p.total !== null && p.faltantes.length === 0,
      filtrada: false,
    };
  }
  const filas = p.filas.filter((f) => f.cuentaId === cuentaId);
  const subtotales: SubtotalPatrimonio[] = filas.map((f) => ({
    codigo: f.moneda,
    simbolo: simbolo(f.moneda),
    subtotal: f.saldo,
    tasa: f.tasa,
    inversa: f.inversa,
    enBase: f.enBase,
  }));
  // Solo importan las tasas que faltan para la moneda de la cuenta elegida.
  const faltantes = p.faltantes.filter((f) =>
    filas.some((c) => c.moneda === f.origen),
  );
  const unica = filas.length === 1 ? filas[0] : null;
  const total = unica
    ? unica.moneda === base
      ? unica.saldo
      : unica.enBase
    : null;
  return {
    filas,
    subtotales,
    faltantes,
    total,
    consolidado: total !== null,
    filtrada: true,
  };
}

// Rango por defecto: los últimos 12 meses, contando el actual.
export function rangoPorDefecto(hoy: string): { desde: string; hasta: string } {
  const [anio, mes] = hoy.split("-").map(Number);
  const total = anio * 12 + (mes - 1) - 11;
  const a = Math.floor(total / 12);
  const m = (total % 12) + 1;
  return { desde: `${a}-${String(m).padStart(2, "0")}-01`, hasta: hoy };
}

export function validarRango(desde: string, hasta: string): string | null {
  if (!desde || !hasta) return "Indica la fecha inicial y la final.";
  if (desde > hasta)
    return "La fecha inicial no puede ser posterior a la final.";
  return null;
}
