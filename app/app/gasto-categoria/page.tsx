"use client";

import estilos from "@/features/informes/Graficas.module.css";
import { useAppContext } from "@/app/AppProvider";
import InformeGastosView from "@/features/informes/InformeGastosView";
import PanelesAuxiliaresInforme from "@/features/informes/PanelesAuxiliaresInforme";

export default function GastoCategoriaPage() {
  const { irAPantalla } = useAppContext();
  return (
    <div className={estilos.scope}>
      <InformeGastosView
        onIrPresupuestos={() => irAPantalla("presupuestos")}
        onIrTasas={() => irAPantalla("tasas")}
      />
      <PanelesAuxiliaresInforme claveRuta="informe" />
    </div>
  );
}
