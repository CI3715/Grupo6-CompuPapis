"use client";

import {
  calcularAnchoRelativoBarra,
  textoAccesiblePuntoGrafica,
} from "@/lib/accesibilidad";
import { formatearMontoLocal } from "@/lib/money";
import { describirResultadoAvance } from "@/lib/presupuestos";
import type { InformeGastosPorCategoria } from "@/lib/tipos";
import { formatearFecha, obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import styles from "./Informes.module.css";

interface GraficaDistribucionGastosProps {
  informe: InformeGastosPorCategoria;
  maximoCategoriaBase: number;
  obtenerSimbolo: (codigo: string) => string;
}

export default function GraficaDistribucionGastos({
  informe,
  maximoCategoriaBase,
  obtenerSimbolo,
}: GraficaDistribucionGastosProps) {
  return (
    <section
      className="card mb-5 flex flex-col gap-3.5"
      aria-label="Gráfica comparativa de gasto por categoría"
    >
      <div className="section-header-inline">
        <h2 className="section-title">Distribución por categoría</h2>
        <span className={obtenerClaseBadgeMoneda(informe.monedaBase)}>
          Valores en {informe.monedaBase}
        </span>
      </div>

      <ul className="m-0 flex list-none flex-col gap-3 p-0">
        {informe.categorias.map((cat) => {
          const valorNumerico = cat.totalEnBase
            ? Number(cat.totalEnBase.cantidad)
            : null;
          const valorFmt = cat.totalEnBase
            ? formatearMontoLocal(
                cat.totalEnBase.cantidad,
                obtenerSimbolo(cat.totalEnBase.moneda),
              )
            : null;
          const limiteFmt = cat.presupuesto
            ? formatearMontoLocal(
                cat.presupuesto.limite.cantidad,
                obtenerSimbolo(cat.presupuesto.limite.moneda),
              )
            : null;
          const estadoTexto = cat.presupuesto
            ? describirResultadoAvance(cat.presupuesto.resultado).etiquetaEstado
            : null;
          const tasaFaltanteTexto =
            cat.tasasFaltantes.length > 0
              ? cat.tasasFaltantes.map((t) => t.mensaje).join(" · ")
              : null;
          const ancho = calcularAnchoRelativoBarra(
            valorNumerico,
            maximoCategoriaBase,
          );
          const descripcionAccesible = textoAccesiblePuntoGrafica({
            etiqueta: cat.categoriaNombre,
            valorFormateado: valorFmt,
            limiteFormateado: limiteFmt,
            estadoPresupuesto: estadoTexto,
            tasaFaltante: tasaFaltanteTexto,
          });

          return (
            <li key={cat.categoriaId} className="flex flex-col gap-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
                <span className="inline-flex flex-wrap items-center gap-1.5 font-bold text-[var(--text-main)]">
                  {cat.categoriaNombre}
                  {cat.archivada && (
                    <span className="badge badge-archivada">Archivada</span>
                  )}
                </span>
                <span className="font-bold tabular-nums text-[var(--text-main)]">
                  {valorFmt ?? (
                    <span className="badge badge-tasa-faltante">
                      Tasa faltante
                    </span>
                  )}
                </span>
              </div>

              {valorFmt !== null ? (
                <progress
                  className={styles.chartBarProgress}
                  value={ancho}
                  max={100}
                  aria-label={descripcionAccesible}
                />
              ) : (
                <p
                  className="m-0 text-[12.5px] text-[var(--warning-text)]"
                  aria-label={descripcionAccesible}
                >
                  Sin barra por tasa faltante ({tasaFaltanteTexto}).
                </p>
              )}
            </li>
          );
        })}
      </ul>

      <details className="border-t border-[var(--border-subtle)] pt-3">
        <summary className="cursor-pointer select-none text-[13.5px] font-bold text-[var(--brand-primary)]">
          Ver tabla de valores exactos ({informe.categorias.length})
        </summary>
        <div className="mt-3 overflow-x-auto rounded-[var(--radius-sm)] border border-[var(--border-subtle)]">
          <table className={styles.exactValuesTable}>
            <caption className="sr-only">
              Valores exactos de gasto por categoría del{" "}
              {formatearFecha(informe.desde)} al {formatearFecha(informe.hasta)}{" "}
              en {informe.monedaBase}
            </caption>
            <thead>
              <tr>
                <th scope="col">Categoría</th>
                <th scope="col">Gastos</th>
                <th scope="col">Total ({informe.monedaBase})</th>
                <th scope="col">Presupuesto</th>
              </tr>
            </thead>
            <tbody>
              {informe.categorias.map((cat) => (
                <tr key={cat.categoriaId}>
                  <td>
                    {cat.categoriaNombre}
                    {cat.archivada ? " (Archivada)" : ""}
                  </td>
                  <td>{cat.cantidadGastos}</td>
                  <td>
                    {cat.totalEnBase
                      ? formatearMontoLocal(
                          cat.totalEnBase.cantidad,
                          obtenerSimbolo(cat.totalEnBase.moneda),
                        )
                      : "Pendiente (falta tasa)"}
                  </td>
                  <td>
                    {cat.presupuesto
                      ? `${formatearMontoLocal(
                          cat.presupuesto.limite.cantidad,
                          obtenerSimbolo(cat.presupuesto.limite.moneda),
                        )} · ${describirResultadoAvance(cat.presupuesto.resultado).etiquetaEstado}`
                      : "Sin presupuesto"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </section>
  );
}
