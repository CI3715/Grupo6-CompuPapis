"use client";

import { useAppContext } from "@/app/AppProvider";
import PresupuestosView from "@/features/presupuestos/PresupuestosView";

export default function PresupuestosPage() {
  const { irAPantalla } = useAppContext();
  return (
    <PresupuestosView
      onIrTasas={() => irAPantalla("tasas")}
      onIrInforme={() => irAPantalla("informe")}
      onIrCategorias={() => irAPantalla("categorias")}
    />
  );
}
