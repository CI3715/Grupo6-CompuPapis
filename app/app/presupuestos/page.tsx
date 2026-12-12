"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaPresupuestos from "@/app/presupuestos";

export default function PresupuestosPage() {
  const { irAPantalla } = useAppContext();
  return (
    <PantallaPresupuestos
      onIrTasas={() => irAPantalla("tasas")}
      onIrInforme={() => irAPantalla("informe")}
      onIrCategorias={() => irAPantalla("categorias")}
    />
  );
}
