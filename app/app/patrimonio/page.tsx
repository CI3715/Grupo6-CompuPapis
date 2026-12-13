"use client";

import { useAppContext } from "@/app/AppProvider";
import PanelesAuxiliaresInforme from "@/features/informes/PanelesAuxiliaresInforme";
import PatrimonioView from "@/features/informes/PatrimonioView";

export default function PatrimonioPage() {
  const { irAPantalla } = useAppContext();
  return (
    <>
      <PatrimonioView
        onVolver={() => irAPantalla("cuentas")}
        onIr={() => irAPantalla("tasas")}
      />
      <PanelesAuxiliaresInforme claveRuta="patrimonio" />
    </>
  );
}
