"use client";

import estilos from "@/features/informes/Graficas.module.css";
import { useAppContext } from "@/app/AppProvider";
import InformesView from "@/features/informes/InformesView";
import PanelesAuxiliaresInforme from "@/features/informes/PanelesAuxiliaresInforme";

export default function InformesPage() {
  const { irAPantalla } = useAppContext();
  return (
    <div className={estilos.scope}>
      <InformesView onIrTasas={() => irAPantalla("tasas")} />
      <PanelesAuxiliaresInforme claveRuta="informes" />
    </div>
  );
}
