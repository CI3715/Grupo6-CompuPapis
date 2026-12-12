"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaInformeGastos from "@/app/informe-gastos";

export default function GastoCategoriaPage() {
  const { irAPantalla } = useAppContext();
  return (
    <PantallaInformeGastos
      onIrPresupuestos={() => irAPantalla("presupuestos")}
      onIrTasas={() => irAPantalla("tasas")}
    />
  );
}
