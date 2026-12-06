import { invoke } from "@tauri-apps/api/core";

import type {
  FiltrosInforme,
  InformeEvolucion,
  InformeGastos,
  InformePatrimonio,
} from "@/lib/tipos";

// Argumentos en camelCase, como el resto de comandos de la app.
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

// Un informe sin datos en el rango: la pantalla lo dice en vez de dibujar vacío.
export function sinDatos(valores: (string | null)[]): boolean {
  return valores.length === 0 || valores.every((v) => v === null || Number(v) === 0);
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
  if (desde > hasta) return "La fecha inicial no puede ser posterior a la final.";
  return null;
}