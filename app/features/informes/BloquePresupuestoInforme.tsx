"use client";

import { textoAccesibleBarraPresupuesto } from "@/lib/accesibilidad";
import { formatearMontoLocal } from "@/lib/money";
import { describirResultadoAvance } from "@/lib/presupuestos";
import type { PresupuestoEnInforme } from "@/lib/tipos";

import styles from "./Informes.module.css";

interface BloquePresupuestoInformeProps {
  presupuesto: PresupuestoEnInforme;
  etiquetaCategoria: string;
  obtenerSimbolo: (codigo: string) => string;
}

export default function BloquePresupuestoInforme({
  presupuesto,
  etiquetaCategoria,
  obtenerSimbolo,
}: BloquePresupuestoInformeProps) {
  const vista = describirResultadoAvance(presupuesto.resultado);
  const simboloLimite = obtenerSimbolo(presupuesto.limite.moneda);
  const limiteFmt = formatearMontoLocal(
    presupuesto.limite.cantidad,
    simboloLimite,
  );

  if (presupuesto.resultado.tipo === "pendiente_por_tasas_faltantes") {
    return (
      <div className={styles.budgetStrip}>
        <div className="flex flex-wrap items-center justify-between gap-2 text-[13px]">
          <span className="text-[var(--text-muted)]">
            Presupuesto: <strong>{limiteFmt}</strong> (umbral{" "}
            {presupuesto.umbralAviso}%)
          </span>
          <span className={vista.claseBadge}>{vista.etiquetaEstado}</span>
        </div>
        <p className="field-hint">
          Sin porcentaje hasta registrar la tasa faltante.
        </p>
      </div>
    );
  }

  return (
    <div className={styles.budgetStrip}>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[13px]">
        <span className="text-[var(--text-muted)]">
          Presupuesto: <strong>{limiteFmt}</strong> (umbral{" "}
          {presupuesto.umbralAviso}%)
        </span>
        <div className="flex items-center gap-2">
          <strong className="text-[15px] font-extrabold tabular-nums text-[var(--text-main)]">
            {vista.porcentajeTexto}
          </strong>
          <span className={vista.claseBadge}>{vista.etiquetaEstado}</span>
        </div>
      </div>

      <progress
        className={vista.claseBarra ?? "budget-bar-fill"}
        value={vista.anchoBarra ?? 0}
        max={100}
        aria-label={textoAccesibleBarraPresupuesto({
          categoria: etiquetaCategoria,
          gastadoFormateado: formatearMontoLocal(
            presupuesto.resultado.gastadoEnBase.cantidad,
            obtenerSimbolo(presupuesto.resultado.gastadoEnBase.moneda),
          ),
          limiteFormateado: limiteFmt,
          porcentajeMostrado: presupuesto.resultado.porcentajeMostrado,
          estadoEtiqueta: vista.etiquetaEstado,
        })}
      />

      {presupuesto.resultado.estado === "excedido" &&
        presupuesto.resultado.montoExcedido && (
          <p className="m-0 text-[13px] text-[var(--text-danger)]">
            Excedido por{" "}
            <strong>
              {formatearMontoLocal(
                presupuesto.resultado.montoExcedido.cantidad,
                obtenerSimbolo(presupuesto.resultado.montoExcedido.moneda),
              )}
            </strong>
          </p>
        )}
    </div>
  );
}
