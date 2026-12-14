"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaTasas from "@/app/tasas";

export default function TasasPage() {
  const { irAPantalla } = useAppContext();
  return (
    <PantallaTasas
      onVolver={() => irAPantalla("cuentas")}
      onIr={() => irAPantalla("patrimonio")}
    />
  );
}
