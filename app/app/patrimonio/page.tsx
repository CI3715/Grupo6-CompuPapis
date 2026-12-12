"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaPatrimonio from "@/app/patrimonio";

export default function PatrimonioPage() {
  const { irAPantalla } = useAppContext();
  return (
    <PantallaPatrimonio
      onVolver={() => irAPantalla("cuentas")}
      onIr={() => irAPantalla("tasas")}
    />
  );
}
