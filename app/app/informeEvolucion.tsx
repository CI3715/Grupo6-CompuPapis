"use client";

import { useEffect, useState } from "react";

import AvisoTasasFaltantes from "@/app/AvisoTasasFaltantes";
import { GraficaAgrupada, TablaValores } from "@/features/informes/graficas";
import { etiquetaMes } from "@/lib/graficas";
import {
  avisosPorMes,
  consultarInformeEvolucion,
  validarRango,
} from "@/lib/informes";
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

  const [recargaLocal, setRecargaLocal] = useState(0);
  const rangoValido = validarRango(filtros.desde, filtros.hasta) === null;
  const clave = `${filtros.desde}|${filtros.hasta}|${filtros.cuentaId ?? ""}|${recargaLocal}`;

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
  const avisos = informe ? avisosPorMes(informe.meses) : [];
  // Meses que no se pudieron convertir: se muestran sus montos originales, sin sumarlos.
  const sinConvertir =
    informe?.meses.filter((m) => m.neto === null && m.porMoneda.length > 0) ??
    [];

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
                Del {formatearFecha(filtros.desde)} al{" "}
                {formatearFecha(filtros.hasta)}
              </span>
            </div>
          </div>
          <div className="hero-balance-block">
            <span className="hero-eyebrow">
              Neto del período{base ? ` en ${base}` : ""}
            </span>
            <p className="hero-amount">
              {informe && informe.totalNeto !== null
                ? formatear(informe.totalNeto)
                : "—"}
            </p>
          </div>
        </div>
        {informe && (
          <div className="hero-pills">
            <div className="hero-chip">
              <span className="hero-chip-label">Ingresos</span>
              <span className="hero-chip-value">
                {informe.totalIngresos !== null
                  ? formatear(informe.totalIngresos)
                  : "—"}
              </span>
            </div>
            <div className="hero-chip">
              <span className="hero-chip-label">Gastos</span>
              <span className="hero-chip-value">
                {informe.totalGastos !== null
                  ? formatear(informe.totalGastos)
                  : "—"}
              </span>
            </div>
          </div>
        )}
      </section>

      <section className="form-card" aria-label="Ingresos y gastos por mes">
        <h2 className="section-title">
          Ingresos y gastos por mes{base ? ` en ${base}` : ""}
        </h2>

        {!rangoValido ? (
          <p className="social-muted">
            Corrige el rango de fechas para ver el informe.
          </p>
        ) : !actual ? (
          <p className="social-muted" role="status">
            Consultando evolución…
          </p>
        ) : actual.error ? (
          <div className="error-alert" role="alert">
            {actual.error}
          </div>
        ) : informe && informe.sinDatos ? (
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

      <AvisoTasasFaltantes
        titulo="Algunos meses no se dibujan porque falta una tasa:"
        avisos={avisos}
        onTasaRegistrada={() => setRecargaLocal((v) => v + 1)}
      />

      {sinConvertir.length > 0 && (
        <section
          className="form-card"
          aria-label="Montos originales sin convertir"
        >
          <h2 className="section-title">
            Montos originales de los meses sin convertir
          </h2>
          <TablaValores
            titulo="Montos originales por moneda"
            columnas={["Mes", "Moneda", "Ingresos", "Gastos", "Neto"]}
            filas={sinConvertir.flatMap((m) =>
              m.porMoneda.map((p) => ({
                id: `${m.mes}-${p.moneda}`,
                celdas: [
                  etiquetaMes(m.mes),
                  p.moneda,
                  formatearEnBase(p.moneda, p.ingresos),
                  formatearEnBase(p.moneda, p.gastos),
                  formatearEnBase(p.moneda, p.neto),
                ],
              })),
            )}
          />
        </section>
      )}
    </>
  );
}
