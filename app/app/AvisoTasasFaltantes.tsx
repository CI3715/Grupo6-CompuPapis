"use client";

import { useState } from "react";

import FormularioTasa from "@/app/FormularioTasa";
import { useAppContext } from "@/app/AppProvider";
import { etiquetaMes } from "@/lib/graficas";
import type { AvisoMesTasas, TasaFaltante } from "@/lib/tipos";
import { formatearFecha } from "@/lib/utilidades";

// Lista cada tasa que falta, mes por mes, y permite registrarla directamente.
export default function AvisoTasasFaltantes({
  titulo,
  avisos,
  onTasaRegistrada,
}: {
  titulo: string;
  avisos: AvisoMesTasas[];
  onTasaRegistrada?: () => Promise<void> | void;
}) {
  const { monedas, refrescarVista } = useAppContext();
  const [tasaSeleccionada, setTasaSeleccionada] = useState<TasaFaltante | null>(
    null,
  );

  if (avisos.length === 0) return null;

  return (
    <div className="warning-alert" role="status">
      <strong>{titulo}</strong>
      {avisos.flatMap((a) =>
        a.faltantes.map((f) => (
          <div
            key={`${a.mes}-${f.origen}-${f.destino}-${f.fecha}`}
            className="flex flex-wrap items-center justify-between gap-2"
          >
            <p className="m-0!">
              {etiquetaMes(a.mes)}: falta la tasa de {f.origen} a {f.destino} al{" "}
              {formatearFecha(f.fecha)}.
            </p>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() => setTasaSeleccionada(f)}
            >
              Registrar tasa faltante
            </button>
          </div>
        )),
      )}

      {tasaSeleccionada && (
        <FormularioTasa
          monedas={monedas}
          titulo={`Registrar tasa faltante (${tasaSeleccionada.origen} → ${tasaSeleccionada.destino})`}
          valoresIniciales={{
            origen: tasaSeleccionada.origen,
            destino: tasaSeleccionada.destino,
            vigenteDesde: tasaSeleccionada.fecha,
          }}
          onCancelar={() => setTasaSeleccionada(null)}
          onGuardado={async () => {
            setTasaSeleccionada(null);
            if (onTasaRegistrada) {
              await onTasaRegistrada();
            } else {
              await refrescarVista();
            }
          }}
        />
      )}
    </div>
  );
}
