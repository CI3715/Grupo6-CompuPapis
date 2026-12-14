"use client";

import estilos from "@/features/informes/Graficas.module.css";
import { useAppContext } from "@/app/AppProvider";
import PanelesAuxiliaresInforme from "@/features/informes/PanelesAuxiliaresInforme";
import PatrimonioView from "@/features/informes/PatrimonioView";

export default function PatrimonioPage() {
  const { irAPantalla } = useAppContext();
  return (
    <div className={estilos.scope}>
      <PatrimonioView
        onVolver={() => irAPantalla("cuentas")}
        onIr={() => irAPantalla("tasas")}
      />
      <PanelesAuxiliaresInforme claveRuta="patrimonio" />
    </div>
  );
}
