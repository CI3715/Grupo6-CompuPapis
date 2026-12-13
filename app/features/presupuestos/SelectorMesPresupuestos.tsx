"use client";

import { desplazarMes } from "@/lib/presupuestos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import styles from "./Presupuestos.module.css";

interface SelectorMesPresupuestosProps {
  mes: string;
  mesActual: string;
  monedaBase: string;
  cargando: boolean;
  onCambiarMes: (nuevoMes: string) => void;
}

export default function SelectorMesPresupuestos({
  mes,
  mesActual,
  monedaBase,
  cargando,
  onCambiarMes,
}: SelectorMesPresupuestosProps) {
  return (
    <section
      className={`card mb-[18px] flex flex-wrap items-center justify-between gap-3 ${styles.toolbarCard}`}
      aria-label="Selector de mes de consulta"
    >
      <div
        className={`flex flex-wrap items-center gap-2.5 ${styles.monthControls}`}
      >
        <button
          type="button"
          className="btn btn-secondary btn-sm"
          aria-label="Consultar mes anterior"
          onClick={() => onCambiarMes(desplazarMes(mes, -1))}
          disabled={!mes || cargando}
        >
          ← Anterior
        </button>

        <div className={`inline-flex items-center gap-2 ${styles.monthPicker}`}>
          <label
            htmlFor="mes-presupuesto"
            className="text-[13px] font-bold text-[var(--text-secondary)]"
          >
            Mes
          </label>
          <input
            id="mes-presupuesto"
            type="month"
            className={`form-control ${styles.monthInput}`}
            aria-label="Mes del presupuesto"
            value={mes}
            onChange={(e) => {
              if (e.target.value) onCambiarMes(e.target.value);
            }}
          />
        </div>

        <button
          type="button"
          className="btn btn-secondary btn-sm"
          aria-label="Consultar mes siguiente"
          onClick={() => onCambiarMes(desplazarMes(mes, 1))}
          disabled={!mes || cargando}
        >
          Siguiente →
        </button>

        {mesActual && mes !== mesActual && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => onCambiarMes(mesActual)}
          >
            Mes actual
          </button>
        )}
      </div>

      <div className="flex items-center gap-2">
        <span className={obtenerClaseBadgeMoneda(monedaBase)}>
          Moneda base: {monedaBase}
        </span>
      </div>
    </section>
  );
}
