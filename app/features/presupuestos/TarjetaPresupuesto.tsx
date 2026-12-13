"use client";

import { textoAccesibleBarraPresupuesto } from "@/lib/accesibilidad";
import { formatearMontoLocal } from "@/lib/money";
import {
  describirResultadoAvance,
  nombreCategoriaConPadre,
} from "@/lib/presupuestos";
import type { AvancePresupuestoMensual, CategoriaNodo } from "@/lib/tipos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import styles from "./Presupuestos.module.css";

interface TarjetaPresupuestoProps {
  item: AvancePresupuestoMensual;
  categorias: CategoriaNodo[];
  obtenerSimbolo: (codigo: string) => string;
  guardando: boolean;
  confirmandoQuitar: boolean;
  onCambiar: (item: AvancePresupuestoMensual) => void;
  onToggleConfirmarQuitar: (categoriaId: string) => void;
  onCancelarQuitar: () => void;
  onConfirmarQuitar: (categoriaId: string, categoriaNombre: string) => void;
  onIrTasas: () => void;
}

export default function TarjetaPresupuesto({
  item,
  categorias,
  obtenerSimbolo,
  guardando,
  confirmandoQuitar,
  onCambiar,
  onToggleConfirmarQuitar,
  onCancelarQuitar,
  onConfirmarQuitar,
  onIrTasas,
}: TarjetaPresupuestoProps) {
  const { presupuesto, gasto, resultado } = item;
  const vista = describirResultadoAvance(resultado);
  const nombreVisible = nombreCategoriaConPadre(
    categorias,
    presupuesto.categoriaId,
    presupuesto.categoriaNombre,
  );
  const simboloPres = obtenerSimbolo(presupuesto.monto.moneda);
  const limiteFmt = formatearMontoLocal(
    presupuesto.monto.cantidad,
    simboloPres,
  );

  return (
    <article className="card flex flex-col gap-3.5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-[1_1_240px]">
          <div className="account-name-row">
            <h3 className="account-name">{nombreVisible}</h3>
            <span className={vista.claseBadge}>{vista.etiquetaEstado}</span>
          </div>
          <p className="mt-1 text-[13px] text-[var(--text-muted)]">
            Límite: <strong>{limiteFmt}</strong> · Umbral de aviso:{" "}
            <strong>{presupuesto.umbralAviso}%</strong> · Vigente desde{" "}
            {presupuesto.vigenteDesde} · {gasto.cantidadGastos}{" "}
            {gasto.cantidadGastos === 1 ? "gasto" : "gastos"}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            onClick={() => onCambiar(item)}
            disabled={guardando}
          >
            Cambiar límite
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-xs"
            onClick={() => onToggleConfirmarQuitar(presupuesto.categoriaId)}
            disabled={guardando}
          >
            Quitar
          </button>
        </div>
      </div>

      {resultado.tipo === "calculado" ? (
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-baseline justify-between gap-2 text-sm text-[var(--text-main)]">
            <span>
              Gastado:{" "}
              <strong>
                {formatearMontoLocal(
                  resultado.gastadoEnBase.cantidad,
                  obtenerSimbolo(resultado.gastadoEnBase.moneda),
                )}
              </strong>{" "}
              de {limiteFmt}
            </span>
            <strong className="text-[15px] font-extrabold tabular-nums text-[var(--text-main)]">
              {vista.porcentajeTexto}
            </strong>
          </div>

          <progress
            className={vista.claseBarra ?? "budget-bar-fill"}
            value={vista.anchoBarra ?? 0}
            max={100}
            aria-label={textoAccesibleBarraPresupuesto({
              categoria: nombreVisible,
              gastadoFormateado: formatearMontoLocal(
                resultado.gastadoEnBase.cantidad,
                obtenerSimbolo(resultado.gastadoEnBase.moneda),
              ),
              limiteFormateado: limiteFmt,
              porcentajeMostrado: resultado.porcentajeMostrado,
              estadoEtiqueta: vista.etiquetaEstado,
            })}
          />

          {resultado.estado === "excedido" && resultado.montoExcedido && (
            <p
              className="m-0 text-[13px] text-[var(--text-danger)]"
              role="status"
            >
              Excedido por{" "}
              <strong>
                {formatearMontoLocal(
                  resultado.montoExcedido.cantidad,
                  obtenerSimbolo(resultado.montoExcedido.moneda),
                )}
              </strong>{" "}
              sobre el límite mensual.
            </p>
          )}

          {resultado.estado === "cerca_del_limite" && (
            <p
              className="m-0 text-[13px] text-[var(--warning-text)]"
              role="status"
            >
              Alcanzaste el umbral del {presupuesto.umbralAviso}% de este
              presupuesto.
            </p>
          )}
        </div>
      ) : (
        <div className={styles.missingRateBox} role="status">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <strong>
              No se puede calcular el avance ni el porcentaje por falta de tasa
              de cambio
            </strong>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={onIrTasas}
            >
              Registrar tasa
            </button>
          </div>
          <ul className="m-0 flex list-disc flex-col gap-1 pl-[18px]">
            {resultado.tasasFaltantes.map((tasa) => (
              <li key={`${tasa.origen}-${tasa.destino}-${tasa.fecha}`}>
                {tasa.mensaje}
              </li>
            ))}
          </ul>
          {resultado.subtotalesPorMoneda.length > 0 && (
            <div className="flex flex-wrap items-center gap-2">
              <span className="field-hint">Gastado sin convertir:</span>
              {resultado.subtotalesPorMoneda.map((sub) => (
                <span
                  key={sub.codigo}
                  className={obtenerClaseBadgeMoneda(sub.codigo)}
                >
                  {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                </span>
              ))}
            </div>
          )}
        </div>
      )}

      {confirmandoQuitar && (
        <div className={styles.confirmRemove} role="alert">
          <span>
            ¿Quitar el presupuesto de <strong>{nombreVisible}</strong> a partir
            del mes en curso? Los meses anteriores conservarán su historial.
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={onCancelarQuitar}
              disabled={guardando}
            >
              Cancelar
            </button>
            <button
              type="button"
              className="btn btn-danger btn-xs"
              onClick={() =>
                onConfirmarQuitar(presupuesto.categoriaId, nombreVisible)
              }
              disabled={guardando}
            >
              Sí, quitar presupuesto
            </button>
          </div>
        </div>
      )}
    </article>
  );
}
