"use client";

import { useEffect, useState } from "react";

import { GraficaAgrupada, TablaValores } from "@/app/graficas";
import { etiquetaMes } from "@/lib/graficas";
import { consultarInformeEvolucion, sinDatos, validarRango } from "@/lib/informes";
import type { FiltrosInforme, InformeEvolucion } from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

export default function InformeEvolucionPantalla({
  filtros,
  formatearEnBase,
}: {
  filtros: FiltrosInforme;
  formatearEnBase: (codigo: string, valor: string) => string;
}) {
  const [estado, setEstado] = useState<{
    clave: string;
    informe: InformeEvolucion | null;
    error: string | null;
  } | null>(null);

  const rangoValido = validarRango(filtros.desde, filtros.hasta) === null;
  const clave = `${filtros.desde}|${filtros.hasta}|${filtros.cuentaId ?? ""}`;

  useEffect(() => {
    if (!rangoValido) return;
    let activo = true;
    consultarInformeEvolucion(filtros)
      .then((informe) => {
        if (activo) setEstado({ clave, informe, error: null });
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const e = normalizarError(err);
        setEstado({
          clave,
          informe: null,
          error: e.mensaje,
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
  const faltantes = informe?.meses.filter((m) => m.tasaFaltante) ?? [];

  return (
    <>
      <section className="hero-card" aria-label="Resultado del período">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Informes</span>
            <h1 className="hero-title">Evolución mensual</h1>
            <div className="hero-meta-row">
              {base && <span className="hero-badge">{base}</span>}
              <span className="hero-meta-text">
                Del {formatearFecha(filtros.desde)} al {formatearFecha(filtros.hasta)}
              </span>
            </div>
          </div>
          <div className="hero-balance-block">
            <span className="hero-eyebrow">Neto del período{base ? ` en ${base}` : ""}</span>
            <p className="hero-amount">
              {informe?.totalNeto ? formatear(informe.totalNeto) : "—"}
            </p>
          </div>
        </div>
        {informe && (
          <div className="hero-pills">
            <div className="hero-chip">
              <span className="hero-chip-label">Ingresos</span>
              <span className="hero-chip-value">
                {informe.totalIngresos ? formatear(informe.totalIngresos) : "—"}
              </span>
            </div>
            <div className="hero-chip">
              <span className="hero-chip-label">Gastos</span>
              <span className="hero-chip-value">
                {informe.totalGastos ? formatear(informe.totalGastos) : "—"}
              </span>
            </div>
          </div>
        )}
      </section>

      <section className="form-card" aria-label="Ingresos y gastos por mes">
        <h2 className="section-title">Ingresos y gastos por mes{base ? ` en ${base}` : ""}</h2>

        {!rangoValido ? (
          <p className="social-muted">Corrige el rango de fechas para ver el informe.</p>
        ) : !actual ? (
          <p className="social-muted" role="status">
            Consultando evolución…
          </p>
        ) : actual.error ? (
          <div className="error-alert" role="alert">
            {actual.error}
          </div>
        ) : informe &&
          sinDatos(informe.meses.flatMap((m) => [m.ingresos, m.gastos])) ? (
          <div className="empty-state">
            <p className="empty-title">Sin movimientos en el rango</p>
            <p className="empty-description">
              No hay ingresos ni gastos registrados entre las fechas elegidas.
            </p>
          </div>
        ) : (
          informe && (
            <>
              <GraficaAgrupada
                titulo={`Ingresos, gastos y neto por mes en ${base}`}
                meses={informe.meses}
                formatear={formatear}
              />
              <TablaValores
                titulo={`Ingresos, gastos y neto por mes en ${base}`}
                columnas={["Mes", "Ingresos", "Gastos", "Neto"]}
                filas={informe.meses.map((m) => ({
                  id: m.mes,
                  celdas: [
                    etiquetaMes(m.mes),
                    ...[m.ingresos, m.gastos, m.neto].map((v) =>
                      v === null ? "Falta tasa" : formatear(v),
                    ),
                  ],
                }))}
              />
            </>
          )
        )}
      </section>

      {faltantes.length > 0 && (
        <div className="warning-alert" role="status">
          <strong>Algunos meses no se dibujan porque falta una tasa:</strong>
          {faltantes.map((m) =>
            m.tasaFaltante ? (
              <p key={m.mes}>
                {etiquetaMes(m.mes)}: falta la tasa de {m.tasaFaltante.origen} a{" "}
                {m.tasaFaltante.destino} al {formatearFecha(m.tasaFaltante.fecha)}.
              </p>
            ) : null,
          )}
        </div>
      )}
    </>
  );
}