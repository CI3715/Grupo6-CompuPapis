"use client";

import { useSearchParams } from "next/navigation";
import { Suspense } from "react";

import DetalleCuentaVista from "@/features/cuentas/DetalleCuentaVista";
import ListaCuentas from "@/features/cuentas/ListaCuentas";

function ContenidoCuentas() {
  const searchParams = useSearchParams();
  const cuentaId = searchParams.get("cuenta")?.trim() ?? "";

  if (cuentaId) {
    return <DetalleCuentaVista key={cuentaId} cuentaId={cuentaId} />;
  }
  return <ListaCuentas />;
}

export default function VistaCuentas() {
  return (
    <Suspense
      fallback={
        <main className="page-view">
          <div className="status-loading-card" role="status" aria-live="polite">
            <span className="status-loading-dot" aria-hidden="true" />
            <span>Cargando cuentas…</span>
          </div>
        </main>
      }
    >
      <ContenidoCuentas />
    </Suspense>
  );
}
