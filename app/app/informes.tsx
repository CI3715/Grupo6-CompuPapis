"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import EvolucionPatrimonio from "@/app/informePatrimonio";
import InformeGastosPantalla from "@/app/informeGastos";
import InformeEvolucionPantalla from "@/app/informeEvolucion";
import PantallaPatrimonio from "@/app/patrimonio";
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
import { normalizarError } from "@/lib/utilidades";

const INFORMES: { id: TipoInforme; etiqueta: string }[] = [
  { id: "patrimonio", etiqueta: "Patrimonio" },
  { id: "gastos", etiqueta: "Gasto por categoría" },
  { id: "evolucion", etiqueta: "Evolución mensual" },
];

function Filtros({
  filtros,
  cuentas,
  onCambiar,
}: {
  filtros: FiltrosInforme;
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
          <input
            id="informe-desde"
            type="date"
            value={filtros.desde}
            onChange={(e) => onCambiar({ ...filtros, desde: e.target.value })}
            className={`form-control ${errorRango ? "input-error" : ""}`}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="informe-hasta">
            Hasta
          </label>
          <input
            id="informe-hasta"
            type="date"
            value={filtros.hasta}
            onChange={(e) => onCambiar({ ...filtros, hasta: e.target.value })}
            className={`form-control ${errorRango ? "input-error" : ""}`}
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

interface PropsInformes {
  onIrTasas: () => void;
}

export default function PantallaInformes({ onIrTasas }: PropsInformes) {
  const [informe, setInforme] = useState<TipoInforme>("patrimonio");
  const [filtros, setFiltros] = useState<FiltrosInforme | null>(null);
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  // Cambia al elegir otra moneda base: obliga a recargar la evolución del patrimonio.
  const [versionBase, setVersionBase] = useState(0);

  // Formato de un monto exacto en una moneda, con sus decimales.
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

  // Fecha y cuentas se cargan por separado: si una falla, la otra sigue.
  useEffect(() => {
    let activo = true;
    invoke<string>("fecha_local_actual")
      .then((hoy) => {
        if (activo) setFiltros({ ...rangoPorDefecto(hoy), cuentaId: null });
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
  }, []);

  return (
    <main className="page-view">
      <div className="social-tabs" role="tablist" aria-label="Tipo de informe">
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

      {error && (
        <div className="error-alert" role="alert">
          {error.mensaje}
        </div>
      )}

      {filtros && (
        <Filtros filtros={filtros} cuentas={cuentas} onCambiar={setFiltros} />
      )}

      <div role="tabpanel" aria-label={actual.etiqueta}>
        {informe === "patrimonio" && (
          <PantallaPatrimonio
            onVolver={() => undefined}
            onIr={onIrTasas}
            embebido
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
        )}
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
    </main>
  );
}
