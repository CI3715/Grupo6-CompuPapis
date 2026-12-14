"use client";

import { useAppContext } from "@/app/AppProvider";
import RespaldoView from "@/features/respaldo/RespaldoView";

export default function RespaldoPage() {
  const { limpiarErrorSyncInicio, cargarDatos, informeSyncPersonal } =
    useAppContext();

  return (
    <RespaldoView
      alCambiarLibro={async () => {
        limpiarErrorSyncInicio();
        await cargarDatos();
      }}
      informeInicial={informeSyncPersonal}
    />
  );
}
