import type { ErrorDominio } from "@/lib/tipos";

export function normalizarError(error: unknown): ErrorDominio {
  if (
    typeof error === "object" &&
    error !== null &&
    "campo" in error &&
    "mensaje" in error &&
    typeof error.campo === "string" &&
    typeof error.mensaje === "string"
  ) {
    return { campo: error.campo, mensaje: error.mensaje };
  }
  return {
    campo: "general",
    mensaje:
      "No se pudo completar la operación. Abre la aplicación con Tauri e inténtalo de nuevo.",
  };
}

export function obtenerClaseBadgeMoneda(codigo: string): string {
  switch (codigo.toUpperCase()) {
    case "USD":
      return "badge badge-usd";
    case "VES":
      return "badge badge-ves";
    case "EUR":
      return "badge badge-eur";
    case "USDT":
      return "badge badge-usdt";
    default:
      return "badge";
  }
}

export function formatearFecha(iso: string): string {
  const [anio, mes, dia] = iso.split("-");
  return anio && mes && dia ? `${dia}/${mes}/${anio}` : iso;
}

export function formatearFechaHora(iso: string): string {
  const fecha = new Date(iso);
  if (Number.isNaN(fecha.getTime())) return iso;
  return fecha.toLocaleString("es-VE", {
    dateStyle: "short",
    timeStyle: "short",
  });
}

let fechaLocalCache: string | null = null;

export function obtenerFechaLocalNavegador(): string {
  const ahora = new Date();
  const anio = String(ahora.getUTCFullYear());
  const mes = String(ahora.getUTCMonth() + 1).padStart(2, "0");
  const dia = String(ahora.getUTCDate()).padStart(2, "0");
  return `${anio}-${mes}-${dia}`;
}

export function obtenerFechaLocalInicial(): string {
  return fechaLocalCache ?? obtenerFechaLocalNavegador();
}

export function actualizarFechaLocalCache(fecha: string): void {
  if (fecha) {
    fechaLocalCache = fecha;
  }
}
