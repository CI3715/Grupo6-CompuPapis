"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import InformeEvolucionPantalla from "@/app/informeEvolucion";
import InformeGastosPantalla from "@/app/informeGastos";
import EvolucionPatrimonio from "@/app/informePatrimonio";
import AlertaError from "@/components/ui/AlertaError";
import SelectorFecha from "@/components/ui/SelectorFecha";
import { rangoPorDefecto, validarRango } from "@/lib/informes";
import { formatearMontoLocal } from "@/lib/money";
import type {
  Cuenta,
  ErrorDominio,
  FiltrosInforme,
  Moneda,
  ResumenCuentas,
  TipoInforme,
} from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  normalizarError,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";

import PatrimonioView from "./PatrimonioView";

const INFORMES: { id: TipoInforme; etiqueta: string }[] = [
  { id: "patrimonio", etiqueta: "Patrimonio" },
  { id: "gastos", etiqueta: "Gasto por categoría" },
  { id: "evolucion", etiqueta: "Evolución mensual" },
];

function FiltrosInformesGenerales({
  filtros,
  hoy,
  cuentas,
  onCambiar,
}: {
  filtros: FiltrosInforme;
  hoy: string;
  cuentas: Cuenta[];
  onCambiar: (f: FiltrosInforme) => void;
}) {
  const errorRango = validarRango(filtros.desde, filtros.hasta);

  return (
    <section className="form-card" aria-label="Filtros del informe">
      <div className="form-row form-row-flush">
        <div>
          <label className="form-label" htmlFor="informe-desde">
            Desde
          </label>
          <SelectorFecha
            id="informe-desde"
            value={filtros.desde}
            max={hoy || undefined}
            required
            onChange={(val) => onCambiar({ ...filtros, desde: val })}
            className={errorRango ? "input-error" : ""}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="informe-hasta">
            Hasta
          </label>
          <SelectorFecha
            id="informe-hasta"
            value={filtros.hasta}
            max={hoy || undefined}
            required
            onChange={(val) => onCambiar({ ...filtros, hasta: val })}
            className={errorRango ? "input-error" : ""}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="informe-cuenta">
            Cuenta
          </label>
          <select
            id="informe-cuenta"
            value={filtros.cuentaId ?? ""}
            onChange={(e) =>
              onCambiar({ ...filtros, cuentaId: e.target.value || null })
            }
            className="form-control"
          >
            <option value="">Todas las cuentas</option>
            {cuentas.map((c) => (
              <option key={c.id} value={c.id}>
                {c.nombre} ({c.moneda})
              </option>
            ))}
          </select>
        </div>
      </div>
      {errorRango && (
        <span className="field-hint categoria-error" role="alert">
          {errorRango}
        </span>
      )}
    </section>
  );
}

interface InformesViewProps {
  onIrTasas: () => void;
}

export default function InformesView({ onIrTasas }: InformesViewProps) {
  const [informe, setInforme] = useState<TipoInforme>("patrimonio");
  const [fechaInicial] = useState(obtenerFechaLocalInicial);
  const [hoy, setHoy] = useState(fechaInicial);
  const [filtros, setFiltros] = useState<FiltrosInforme>(() => ({
    ...rangoPorDefecto(fechaInicial),
    cuentaId: null,
  }));
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [versionBase, setVersionBase] = useState(0);

  const formatearEnBase = (codigo: string, valor: string) => {
    const m = monedas.find((x) => x.codigo === codigo);
    return formatearMontoLocal(
      valor,
      m?.simbolo ?? codigo,
      false,
      m ? Number(m.decimales) : undefined,
    );
  };

  const [error, setError] = useState<ErrorDominio | null>(null);
  const actual = INFORMES.find((i) => i.id === informe) ?? INFORMES[0];

  useEffect(() => {
    let activo = true;
    invoke<string>("fecha_local_actual")
      .then((fechaHoy) => {
        if (!activo) return;
        actualizarFechaLocalCache(fechaHoy);
        setHoy((prev) => (prev === fechaHoy ? prev : fechaHoy));
        if (fechaHoy !== fechaInicial) {
          const rangoInicial = rangoPorDefecto(fechaInicial);
          setFiltros((prev) =>
            prev.desde === rangoInicial.desde &&
            prev.hasta === rangoInicial.hasta
              ? { ...prev, ...rangoPorDefecto(fechaHoy) }
              : prev,
          );
        }
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    invoke<ResumenCuentas>("listar_cuentas")
      .then((r) => {
        if (activo) setCuentas(r.cuentas);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    invoke<Moneda[]>("listar_monedas")
      .then((lista) => {
        if (activo) setMonedas(lista);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [fechaInicial]);

  const controlesInforme = (
    <>
      <div
        className="social-tabs social-tabs-centered"
        role="tablist"
        aria-label="Tipo de informe"
      >
        {INFORMES.map((i) => (
          <button
            key={i.id}
            type="button"
            role="tab"
            aria-selected={informe === i.id}
            className={`btn btn-sm ${informe === i.id ? "btn-primary" : "btn-ghost"}`}
            onClick={() => setInforme(i.id)}
          >
            {i.etiqueta}
          </button>
        ))}
      </div>

      {error && <AlertaError error={error.mensaje} />}

      {filtros && (
        <FiltrosInformesGenerales
          filtros={filtros}
          hoy={hoy}
          cuentas={cuentas}
          onCambiar={setFiltros}
        />
      )}
    </>
  );

  return (
    <main className="page-view">
      {informe === "patrimonio" ? (
        <div role="tabpanel" aria-label={actual.etiqueta}>
          <PatrimonioView
            onVolver={() => undefined}
            onIr={onIrTasas}
            embebido
            despuesDelHero={controlesInforme}
            fechaConsulta={
              filtros && validarRango(filtros.desde, filtros.hasta) === null
                ? filtros.hasta
                : undefined
            }
            cuentaId={filtros?.cuentaId ?? null}
            onBaseCambiada={() => setVersionBase((v) => v + 1)}
            extra={
              filtros && (
                <EvolucionPatrimonio
                  key={versionBase}
                  filtros={filtros}
                  formatearEnBase={formatearEnBase}
                />
              )
            }
          />
        </div>
      ) : (
        <>
          <section className="hero-card" aria-label={actual.etiqueta}>
            <div className="hero-top">
              <div>
                <span className="hero-eyebrow">Cuentas Claras • Informes</span>
                <h1 className="hero-title">{actual.etiqueta}</h1>
                <p className="hero-subtitle">
                  {informe === "gastos"
                    ? "Distribución de gastos por categoría y comparación con presupuestos en el período elegido."
                    : "Ingresos, gastos y resultado neto mes a mes en moneda base."}
                </p>
              </div>
            </div>
          </section>

          {controlesInforme}

          <div role="tabpanel" aria-label={actual.etiqueta}>
            {informe === "gastos" && filtros && (
              <InformeGastosPantalla
                filtros={filtros}
                formatearEnBase={formatearEnBase}
              />
            )}
            {informe === "evolucion" && filtros && (
              <InformeEvolucionPantalla
                filtros={filtros}
                formatearEnBase={formatearEnBase}
              />
            )}
          </div>
        </>
      )}
    </main>
  );
}
