"use client";

import { useEffect, useState } from "react";

import { GraficaBarras } from "@/app/graficas";
import { consultarInformeGastos, sinDatos, validarRango } from "@/lib/informes";
import type {
  EstadoPresupuesto,
  FiltrosInforme,
  GastoCategoria,
  InformeGastos,
} from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

const INSIGNIAS: Record<EstadoPresupuesto, { texto: string; clase: string }> = {
  normal: { texto: "Dentro del presupuesto", clase: "badge badge-ingreso" },
  riesgo: { texto: "En riesgo", clase: "badge badge-corregido" },
  excedido: { texto: "Excedido", clase: "badge badge-gasto" },
};

export default function InformeGastosPantalla({
  filtros,
  formatearEnBase,
}: {
  filtros: FiltrosInforme;
  formatearEnBase: (codigo: string, valor: string) => string;
}) {
  const [estado, setEstado] = useState<{
    clave: string;
    informe: InformeGastos | null;
    error: string | null;
  } | null>(null);

  const rangoValido = validarRango(filtros.desde, filtros.hasta) === null;
  const clave = `${filtros.desde}|${filtros.hasta}|${filtros.cuentaId ?? ""}`;

  useEffect(() => {
    if (!rangoValido) return;
    let activo = true;
    consultarInformeGastos(filtros)
      .then((informe) => {
        if (activo) setEstado({ clave, informe, error: null });
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const e = normalizarError(err);
        setEstado({
          clave,
          informe: null,
          error:
            e.campo === "general"
              ? "Este informe todavía no está disponible."
              : e.mensaje,
        });
      });
    return () => {
      activo = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [clave, rangoValido]);

  const actual = estado?.clave === clave ? estado : null;
  const informe = actual?.informe ?? null;
  const base = informe?.monedaBase ?? "";
  const formatear = (v: string) => formatearEnBase(base, v);

  const itemsCategoria = (c: GastoCategoria) => ({
    id: c.id,
    etiqueta: c.nombre,
    valor: c.total,
    limite: c.presupuesto,
    insignia: c.estadoPresupuesto ? INSIGNIAS[c.estadoPresupuesto] : undefined,
    detalle: c.presupuesto ? `Presupuesto: ${formatear(c.presupuesto)}` : undefined,
    hijos:
      c.subcategorias.length > 0 ? (
        <details className="grafica-desglose">
          <summary>Ver subcategorías ({c.subcategorias.length})</summary>
          <GraficaBarras
            titulo={`Subcategorías de ${c.nombre}`}
            formatear={formatear}
            items={c.subcategorias.map((s) => ({
              id: s.id,
              etiqueta: s.nombre,
              valor: s.total,
            }))}
          />
        </details>
      ) : undefined,
  });

  return (
    <>
      <section className="hero-card" aria-label="Total de gastos">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Informes</span>
            <h1 className="hero-title">Gasto por categoría</h1>
            <div className="hero-meta-row">
              {base && <span className="hero-badge">{base}</span>}
              <span className="hero-meta-text">
                Del {formatearFecha(filtros.desde)} al {formatearFecha(filtros.hasta)}
              </span>
            </div>
          </div>
          <div className="hero-balance-block">
            <span className="hero-eyebrow">Total gastado{base ? ` en ${base}` : ""}</span>
            <p className="hero-amount">
              {informe?.total ? formatear(informe.total) : "—"}
            </p>
          </div>
        </div>
      </section>

      <section className="form-card" aria-label="Gastos por categoría">
        <h2 className="section-title">Gastos por categoría{base ? ` en ${base}` : ""}</h2>

        {!rangoValido ? (
          <p className="social-muted">Corrige el rango de fechas para ver el informe.</p>
        ) : !actual ? (
          <p className="social-muted" role="status">
            Consultando gastos…
          </p>
        ) : actual.error ? (
          <div className="offline-notice" role="status">
            {actual.error}
          </div>
        ) : informe && sinDatos(informe.categorias.map((c) => c.total)) ? (
          <div className="empty-state">
            <p className="empty-title">Sin gastos en el rango</p>
            <p className="empty-description">
              No hay gastos registrados entre las fechas elegidas.
            </p>
          </div>
        ) : (
          informe && (
            <GraficaBarras
              titulo={`Gastos por categoría en ${base}`}
              formatear={formatear}
              items={informe.categorias.map(itemsCategoria)}
            />
          )
        )}
      </section>

      {informe && informe.faltantes.length > 0 && (
        <div className="warning-alert" role="status">
          <strong>Algunos gastos no se pudieron convertir a {base}:</strong>
          {informe.faltantes.map((f) => (
            <p key={`${f.origen}-${f.destino}-${f.fecha}`}>
              Falta la tasa de {f.origen} a {f.destino} al {formatearFecha(f.fecha)}.
            </p>
          ))}
        </div>
      )}
    </>
  );
}