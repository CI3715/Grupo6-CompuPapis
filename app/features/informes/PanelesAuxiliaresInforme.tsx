"use client";

import { useAppContext } from "@/app/AppProvider";
import CompararPeriodos from "@/app/CompararPeriodos";
import ExportarInformesCsv from "@/app/ExportarInformesCsv";

interface PanelesAuxiliaresInformeProps {
  claveRuta: string;
}

export default function PanelesAuxiliaresInforme({
  claveRuta,
}: PanelesAuxiliaresInformeProps) {
  const { resumen } = useAppContext();

  return (
    <>
      <ExportarInformesCsv key={claveRuta} cuentas={resumen.cuentas} />
      <CompararPeriodos
        key={`comparacion-${claveRuta}`}
        cuentas={resumen.cuentas}
      />
    </>
  );
}
