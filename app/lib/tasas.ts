import type { DatosFormularioTasa, ErrorDominio, Tasa } from "@/lib/tipos";

export function inicioVigenciaTasa(
  tasa: Pick<Tasa, "fecha" | "vigenteDesde">,
): string {
  return tasa.vigenteDesde || tasa.fecha;
}

export function finVigenciaTasa(
  tasa: Pick<Tasa, "vigenteHasta">,
): string | null {
  return tasa.vigenteHasta && tasa.vigenteHasta.trim() !== ""
    ? tasa.vigenteHasta
    : null;
}

export function tasaVigenteEnFecha(
  tasa: Pick<Tasa, "fecha" | "vigenteDesde" | "vigenteHasta">,
  fechaConsulta: string,
): boolean {
  const desde = inicioVigenciaTasa(tasa);
  const hasta = finVigenciaTasa(tasa);
  if (fechaConsulta < desde) return false;
  if (hasta !== null && fechaConsulta > hasta) return false;
  return true;
}

export function validarFormularioTasa(
  datos: DatosFormularioTasa,
): ErrorDominio | null {
  const origen = (datos.origen ?? "").trim().toUpperCase();
  const destino = (datos.destino ?? "").trim().toUpperCase();
  const valor = Number((datos.valor ?? "").replace(",", "."));
  const desde = (datos.vigenteDesde || datos.fecha || "").trim();
  const hasta = (datos.vigenteHasta ?? "").trim();

  if (!origen) {
    return { campo: "origen", mensaje: "Selecciona la moneda de origen." };
  }
  if (!destino) {
    return { campo: "destino", mensaje: "Selecciona la moneda de destino." };
  }
  if (origen === destino) {
    return {
      campo: "destino",
      mensaje: "La moneda destino debe ser distinta a la de origen.",
    };
  }
  if (!Number.isFinite(valor) || valor <= 0) {
    return { campo: "valor", mensaje: "Indica un valor mayor a cero." };
  }
  if (!desde) {
    return {
      campo: "vigenteDesde",
      mensaje: "Indica la fecha de inicio de vigencia.",
    };
  }
  if (hasta && hasta < desde) {
    return {
      campo: "vigenteHasta",
      mensaje: "El fin de vigencia no puede ser anterior al inicio.",
    };
  }
  if (!(datos.fuente ?? "").trim()) {
    return { campo: "fuente", mensaje: "Indica la fuente de la tasa." };
  }
  return null;
}
