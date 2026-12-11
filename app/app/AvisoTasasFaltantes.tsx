"use client";

import { etiquetaMes } from "@/lib/graficas";
import type { AvisoMesTasas } from "@/lib/tipos";
import { formatearFecha } from "@/lib/utilidades";

// Lista cada tasa que falta, mes por mes. No calcula nada: solo informa.
export default function AvisoTasasFaltantes({
  titulo,
  avisos,
}: {
  titulo: string;
  avisos: AvisoMesTasas[];
}) {
  if (avisos.length === 0) return null;
  return (
    <div className="warning-alert" role="status">
      <strong>{titulo}</strong>
      {avisos.flatMap((a) =>
        a.faltantes.map((f) => (
          <p key={`${a.mes}-${f.origen}-${f.destino}-${f.fecha}`}>
            {etiquetaMes(a.mes)}: falta la tasa de {f.origen} a {f.destino} al{" "}
            {formatearFecha(f.fecha)}.
          </p>
        )),
      )}
    </div>
  );
}
