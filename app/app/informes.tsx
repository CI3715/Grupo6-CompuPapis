"use client";

import { useState } from "react";

import PantallaPatrimonio from "@/app/patrimonio";
import type { TipoInforme } from "@/lib/tipos";

const INFORMES: { id: TipoInforme; etiqueta: string; descripcion: string }[] = [
  {
    id: "patrimonio",
    etiqueta: "Patrimonio",
    descripcion: "Composición por cuenta y evolución al cierre de cada mes.",
  },
  {
    id: "gastos",
    etiqueta: "Gasto por categoría",
    descripcion: "Gastos por categoría y subcategoría, con su presupuesto.",
  },
  {
    id: "evolucion",
    etiqueta: "Evolución mensual",
    descripcion: "Ingresos, gastos y resultado neto de cada mes.",
  },
];

interface PropsInformes {
  onIrTasas: () => void;
}

export default function PantallaInformes({ onIrTasas }: PropsInformes) {
  const [informe, setInforme] = useState<TipoInforme>("patrimonio");
  const actual = INFORMES.find((i) => i.id === informe) ?? INFORMES[0];

  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Informes">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">Informes</h1>
            <p className="hero-subtitle">{actual.descripcion}</p>
          </div>
        </div>
      </section>

      <div className="social-tabs" role="tablist" aria-label="Tipo de informe">
        {INFORMES.map((i) => (
          <button
            key={i.id}
            type="button"
            role="tab"
            aria-selected={informe === i.id}
            className={`btn btn-sm ${informe === i.id ? "btn-primary" : "btn-ghost"}`}
            onClick={() => setInforme(i.id)}
          >
            {i.etiqueta}
          </button>
        ))}
      </div>

      <div role="tabpanel" aria-label={actual.etiqueta}>
        {informe === "patrimonio" && (
          <PantallaPatrimonio onVolver={() => undefined} onIr={onIrTasas} />
        )}
        {informe !== "patrimonio" && (
          <div className="empty-state">
            <p className="empty-title">{actual.etiqueta}</p>
            <p className="empty-description">Este informe se agrega en los próximos pasos.</p>
          </div>
        )}
      </div>
    </main>
  );
}