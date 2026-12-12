"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaRespaldo from "@/app/respaldo";

export default function RespaldoPage() {
  const { limpiarErrorSyncInicio, cargarDatos, informeSyncPersonal } =
    useAppContext();

  return (
    <PantallaRespaldo
      alCambiarLibro={async () => {
        limpiarErrorSyncInicio();
        await cargarDatos();
      }}
      informeInicial={informeSyncPersonal}
    />
  );
}
