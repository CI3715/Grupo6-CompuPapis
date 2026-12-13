"use client";

import { formatearMontoLocal } from "@/lib/money";
import type { FilaCategoriaInforme } from "@/lib/tipos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import BloquePresupuestoInforme from "./BloquePresupuestoInforme";
import styles from "./Informes.module.css";

interface TarjetaCategoriaInformeProps {
  categoria: FilaCategoriaInforme;
  monedaBase: string;
  obtenerSimbolo: (codigo: string) => string;
}

export default function TarjetaCategoriaInforme({
  categoria: cat,
  monedaBase,
  obtenerSimbolo,
}: TarjetaCategoriaInformeProps) {
  return (
    <article
      className={`card flex flex-col gap-3 ${cat.archivada ? "account-card-archivada" : ""}`}
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="account-card-info">
          <div className="account-name-row">
            <h3 className="account-name">{cat.categoriaNombre}</h3>
            {cat.archivada && (
              <span className="badge badge-archivada">Archivada</span>
            )}
            <span className="badge badge-gasto">
              {cat.cantidadGastos}{" "}
              {cat.cantidadGastos === 1 ? "gasto" : "gastos"}
            </span>
          </div>
          {cat.subtotalesPorMoneda.length > 1 && (
            <div className="mt-1.5 flex flex-wrap items-center gap-2">
              {cat.subtotalesPorMoneda.map((sub) => (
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

        <div className="account-balance-box">
          <span className="account-balance-label">Total en {monedaBase}</span>
          {cat.totalEnBase ? (
            <span className="account-balance-value">
              {formatearMontoLocal(
                cat.totalEnBase.cantidad,
                obtenerSimbolo(cat.totalEnBase.moneda),
              )}
            </span>
          ) : (
            <span className="badge badge-tasa-faltante">Tasa faltante</span>
          )}
        </div>
      </div>

      {cat.tasasFaltantes.length > 0 && (
        <div className={`${styles.missingRateBox} mt-2`}>
          <ul className="m-0 flex list-disc flex-col gap-1 pl-[18px]">
            {cat.tasasFaltantes.map((tasa) => (
              <li key={`${tasa.origen}-${tasa.destino}-${tasa.fecha}`}>
                {tasa.mensaje}
              </li>
            ))}
          </ul>
          {cat.subtotalesPorMoneda.length > 0 && (
            <div className="flex flex-wrap items-center gap-2">
              <span className="field-hint">Sin convertir:</span>
              {cat.subtotalesPorMoneda.map((sub) => (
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

      {cat.presupuesto && (
        <BloquePresupuestoInforme
          presupuesto={cat.presupuesto}
          etiquetaCategoria={cat.categoriaNombre}
          obtenerSimbolo={obtenerSimbolo}
        />
      )}

      {cat.subcategorias.length > 0 && (
        <div
          className="flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3"
          aria-label={`Subcategorías de ${cat.categoriaNombre}`}
        >
          <span className="text-[11.5px] font-bold uppercase tracking-[0.05em] text-[var(--text-muted)]">
            Desglose por subcategoría
          </span>
          <div className="flex flex-col gap-2">
            {cat.subcategorias.map((sub) => (
              <div
                key={sub.categoriaId}
                className={`${styles.subcategoryRow} ${sub.archivada ? styles.subcategoryRowArchived : ""}`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="account-name-row">
                    <span className="subcategoria-marca" aria-hidden="true">
                      ↳
                    </span>
                    <span className="text-sm font-semibold text-[var(--text-main)]">
                      {sub.categoriaNombre}
                    </span>
                    {sub.archivada && (
                      <span className="badge badge-archivada">Archivada</span>
                    )}
                    <span className="field-hint">
                      {sub.cantidadGastos}{" "}
                      {sub.cantidadGastos === 1 ? "gasto" : "gastos"}
                    </span>
                  </div>

                  <div className="text-[14.5px] tabular-nums text-[var(--text-main)]">
                    {sub.totalEnBase ? (
                      <strong>
                        {formatearMontoLocal(
                          sub.totalEnBase.cantidad,
                          obtenerSimbolo(sub.totalEnBase.moneda),
                        )}
                      </strong>
                    ) : (
                      <span className="badge badge-tasa-faltante">
                        Tasa faltante
                      </span>
                    )}
                  </div>
                </div>

                {sub.tasasFaltantes.length > 0 && (
                  <p className="field-hint mt-1.5">
                    {sub.tasasFaltantes.map((t) => t.mensaje).join(" · ")}
                  </p>
                )}

                {sub.presupuesto && (
                  <BloquePresupuestoInforme
                    presupuesto={sub.presupuesto}
                    etiquetaCategoria={`${cat.categoriaNombre} › ${sub.categoriaNombre}`}
                    obtenerSimbolo={obtenerSimbolo}
                  />
                )}
              </div>
            ))}
          </div>
        </div>
      )}
    </article>
  );
}
