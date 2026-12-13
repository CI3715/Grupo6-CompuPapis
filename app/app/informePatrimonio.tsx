"use client";

import { useEffect, useState } from "react";

import AvisoTasasFaltantes from "@/app/AvisoTasasFaltantes";
import { GraficaLinea, TablaValores } from "@/features/informes/graficas";
import {
  avisosPorMes,
  consultarInformePatrimonio,
  validarRango,
} from "@/lib/informes";
import { etiquetaMes } from "@/lib/graficas";
import type { FiltrosInforme, InformePatrimonio } from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

export default function EvolucionPatrimonio({
  filtros,
  formatearEnBase,
}: {
  filtros: FiltrosInforme;
  formatearEnBase: (codigo: string, valor: string) => string;
}) {
  const [estado, setEstado] = useState<{
    clave: string;
    informe: InformePatrimonio | null;
    error: string | null;
  } | null>(null);

  const [recargaLocal, setRecargaLocal] = useState(0);
  const rangoValido = validarRango(filtros.desde, filtros.hasta) === null;
  const clave = `${filtros.desde}|${filtros.hasta}|${filtros.cuentaId ?? ""}|${recargaLocal}`;

  useEffect(() => {
    if (!rangoValido) return;
    let activo = true;
    consultarInformePatrimonio(filtros)
      .then((informe) => {
        if (activo) setEstado({ clave, informe, error: null });
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const e = normalizarError(err);
        setEstado({
          clave,
          informe: null,
          // Un fallo técnico (p. ej. el comando aún no existe) no es un error del usuario.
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
  const mesesEvolucion = informe
    ? informe.saldoAlFinal?.mes &&
      !informe.evolucion.some((p) => p.mes === informe.saldoAlFinal.mes)
      ? [...informe.evolucion, informe.saldoAlFinal]
      : informe.evolucion
    : [];
  const mesEnCurso =
    informe?.saldoAlFinal?.mes &&
    !informe.evolucion.some((p) => p.mes === informe.saldoAlFinal.mes)
      ? informe.saldoAlFinal.mes
      : null;
  const avisos = informe ? avisosPorMes(mesesEvolucion) : [];

  return (
    <section className="form-card" aria-label="Evolución del patrimonio">
      <h2 className="section-title">
        Evolución al cierre de cada mes
        {informe ? ` en ${informe.monedaBase}` : ""}
      </h2>

      {!rangoValido ? (
        <p className="social-muted">
          Corrige el rango de fechas para ver la evolución.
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
        // Lo decide Rust: un saldo en cero o un mes sin tasa no cuentan como «sin datos».
        <div className="empty-state">
          <p className="empty-title">Sin datos en el rango</p>
          <p className="empty-description">
            No hay saldos para mostrar entre las fechas elegidas.
          </p>
        </div>
      ) : (
        informe && (
          <>
            <GraficaLinea
              titulo={`Evolución del patrimonio en ${informe.monedaBase}`}
              meses={mesesEvolucion}
              formatear={(v) => formatearEnBase(informe.monedaBase, v)}
            />
            <TablaValores
              titulo={`Patrimonio al cierre de cada mes en ${informe.monedaBase}`}
              columnas={["Mes", `Patrimonio en ${informe.monedaBase}`]}
              filas={mesesEvolucion.map((p) => ({
                id: p.mes,
                celdas: [
                  p.mes === mesEnCurso
                    ? `${etiquetaMes(p.mes)} (en curso)`
                    : etiquetaMes(p.mes),
                  p.valor === null
                    ? "Falta tasa"
                    : formatearEnBase(informe.monedaBase, p.valor),
                ],
              }))}
            />
            <AvisoTasasFaltantes
              titulo="Algunos meses no se dibujan porque falta una tasa:"
              avisos={avisos}
              onTasaRegistrada={() => setRecargaLocal((v) => v + 1)}
            />
          </>
        )
      )}
    </section>
  );
}
