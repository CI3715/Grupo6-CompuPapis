"use client";

import { useEffect, useState } from "react";

import AvisoTasasFaltantes from "@/app/AvisoTasasFaltantes";
import { GraficaBarras, TablaValores } from "@/features/informes/graficas";
import { etiquetaMes } from "@/lib/graficas";
import {
  agruparPorMes,
  consultarInformeGastos,
  validarRango,
} from "@/lib/informes";
import type {
  DetallePresupuesto,
  EstadoPresupuestoGrafica,
  FiltrosInforme,
  GastoCategoria,
  InformeGastos,
} from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

const INSIGNIAS: Record<
  EstadoPresupuestoGrafica,
  { texto: string; clase: string }
> = {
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

  const [recargaLocal, setRecargaLocal] = useState(0);
  const rangoValido = validarRango(filtros.desde, filtros.hasta) === null;
  const clave = `${filtros.desde}|${filtros.hasta}|${filtros.cuentaId ?? ""}|${recargaLocal}`;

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

  // Texto bajo cada barra. Solo muestra lo que llegó de Rust: no calcula nada.
  const detalleBarra = (
    total: string | null,
    presupuesto: string | null,
    detalle: DetallePresupuesto | null,
    hayFaltantes: boolean,
  ): string | undefined => {
    const partes: string[] = [];
    if (total === null && hayFaltantes) {
      partes.push("Falta una tasa para convertir este gasto");
    }
    if (presupuesto !== null) {
      partes.push(`Presupuesto: ${formatear(presupuesto)}`);
    } else if (detalle && detalle.faltantes.length > 0) {
      partes.push("No se puede valorar el presupuesto: falta una tasa");
    } else if (detalle) {
      // Límite en otra moneda: se muestra aparte, no en la escala de la gráfica.
      partes.push(
        `Presupuesto en ${detalle.moneda}: ${formatearEnBase(detalle.moneda, detalle.limite)}`,
      );
    }
    return partes.length > 0 ? partes.join(" · ") : undefined;
  };

  const itemsCategoria = (c: GastoCategoria) => ({
    id: c.id,
    etiqueta: c.nombre,
    valor: c.total,
    limite: c.presupuesto,
    insignia: c.estadoPresupuesto ? INSIGNIAS[c.estadoPresupuesto] : undefined,
    detalle: detalleBarra(
      c.total,
      c.presupuesto,
      c.detallePresupuesto,
      c.faltantes.length > 0,
    ),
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
              limite: s.presupuesto,
              insignia: s.estadoPresupuesto
                ? INSIGNIAS[s.estadoPresupuesto]
                : undefined,
              detalle: detalleBarra(
                s.total,
                s.presupuesto,
                s.detallePresupuesto,
                s.faltantes.length > 0,
              ),
            }))}
          />
        </details>
      ) : undefined,
  });

  // Nombre de cada categoría o subcategoría, para rotular los límites por mes.
  const nombres = new Map<string, string>();
  for (const c of informe?.categorias ?? []) {
    nombres.set(c.id, c.nombre);
    for (const s of c.subcategorias)
      nombres.set(s.id, `${c.nombre} › ${s.nombre}`);
  }

  // Límites mensuales originales (nunca se suman entre meses).
  const limitesMensuales = (informe?.limitesPorMes ?? []).flatMap((m) =>
    m.presupuestos.map((p) => ({
      id: `${m.mes}-${p.categoriaId}`,
      mes: m.mes,
      categoria: nombres.get(p.categoriaId) ?? "Categoría archivada",
      limite: formatearEnBase(p.moneda, p.limite),
    })),
  );

  const avisosGasto = informe
    ? informe.faltantesPorMes.length > 0
      ? informe.faltantesPorMes
      : agruparPorMes(informe.faltantes)
    : [];

  // Si falta una tasa de un presupuesto, el gasto igual se calculó: es otro aviso.
  const avisosPresupuesto = (informe?.faltantesPresupuestos ?? []).flatMap(
    (p) =>
      p.meses.map((m) => ({
        mes: m.mes,
        faltantes: m.faltantes,
        categoria: nombres.get(p.categoriaId) ?? "Categoría archivada",
      })),
  );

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
                Del {formatearFecha(filtros.desde)} al{" "}
                {formatearFecha(filtros.hasta)}
              </span>
            </div>
          </div>
          <div className="hero-balance-block">
            <span className="hero-eyebrow">
              Total gastado{base ? ` en ${base}` : ""}
            </span>
            <p className="hero-amount">
              {informe && informe.total !== null
                ? formatear(informe.total)
                : "—"}
            </p>
          </div>
        </div>
      </section>

      <section className="form-card" aria-label="Gastos por categoría">
        <h2 className="section-title">
          Gastos por categoría{base ? ` en ${base}` : ""}
        </h2>

        {!rangoValido ? (
          <p className="social-muted">
            Corrige el rango de fechas para ver el informe.
          </p>
        ) : !actual ? (
          <p className="social-muted" role="status">
            Consultando gastos…
          </p>
        ) : actual.error ? (
          <div className="error-alert" role="alert">
            {actual.error}
          </div>
        ) : informe && informe.sinDatos ? (
          // Lo decide Rust: una categoría con tasa faltante no equivale a «sin gastos».
          <div className="empty-state">
            <p className="empty-title">Sin gastos en el rango</p>
            <p className="empty-description">
              No hay gastos registrados entre las fechas elegidas.
            </p>
          </div>
        ) : (
          informe && (
            <>
              <GraficaBarras
                titulo={`Gastos por categoría en ${base}`}
                formatear={formatear}
                items={informe.categorias.map(itemsCategoria)}
              />
              {!informe.presupuestosAplicables && (
                <p className="social-muted" role="note">
                  El rango abarca más de un mes: el gasto no se compara con un
                  límite mensual.
                </p>
              )}
            </>
          )
        )}
      </section>

      {informe &&
        informe.total === null &&
        informe.subtotalesPorMoneda.length > 0 && (
          <section
            className="form-card"
            aria-label="Gasto por moneda sin convertir"
          >
            <h2 className="section-title">Gasto total por moneda original</h2>
            <TablaValores
              titulo="Gasto total por moneda original, sin convertir"
              columnas={["Moneda", "Gastado"]}
              filas={informe.subtotalesPorMoneda.map((s) => ({
                id: s.codigo,
                celdas: [s.codigo, formatearEnBase(s.codigo, s.subtotal)],
              }))}
            />
          </section>
        )}

      {informe &&
        limitesMensuales.length > 0 &&
        !informe.presupuestosAplicables && (
          <section
            className="form-card"
            aria-label="Límites de presupuesto por mes"
          >
            <h2 className="section-title">Límites de presupuesto por mes</h2>
            <TablaValores
              titulo="Límites de presupuesto de cada mes del rango"
              columnas={["Mes", "Categoría", "Límite"]}
              filas={limitesMensuales.map((l) => ({
                id: l.id,
                celdas: [etiquetaMes(l.mes), l.categoria, l.limite],
              }))}
            />
          </section>
        )}

      <AvisoTasasFaltantes
        titulo={`Algunos gastos no se pudieron convertir a ${base}:`}
        avisos={avisosGasto}
        onTasaRegistrada={() => setRecargaLocal((v) => v + 1)}
      />

      {avisosPresupuesto.length > 0 && (
        <div className="warning-alert" role="status">
          <strong>
            No se pudo valorar el presupuesto de algunas categorías (el gasto sí
            se calculó):
          </strong>
          {avisosPresupuesto.flatMap((a) =>
            a.faltantes.map((f) => (
              <p
                key={`${a.mes}-${a.categoria}-${f.origen}-${f.destino}-${f.fecha}`}
              >
                {a.categoria}, {etiquetaMes(a.mes)}: falta la tasa de {f.origen}{" "}
                a {f.destino} al {formatearFecha(f.fecha)}.
              </p>
            )),
          )}
        </div>
      )}
    </>
  );
}
