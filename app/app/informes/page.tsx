"use client";

import { useAppContext } from "@/app/AppProvider";
import PantallaInformes from "@/app/informes";

export default function InformesPage() {
  const { irAPantalla } = useAppContext();
  return <PantallaInformes onIrTasas={() => irAPantalla("tasas")} />;
}
