"use client";

import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Cuenta, EventoRechazado, ResumenCuentas } from "../lib/tipos";

function mensajeDe(err: unknown): string {
  if (typeof err === "object" && err !== null && "mensaje" in err) {
    return String((err as { mensaje: unknown }).mensaje);
  }
  return String(err);
}

export function RechazadoItem({
  r,
  etiqueta,
  alResolver,
}: {
  r: EventoRechazado;
  etiqueta: string;
  alResolver: () => Promise<void>;
}) {
  const puedeResolver = r.tipo === "GastoDeGrupoAplicado";
  const [resuelto, setResuelto] = useState(r.resuelto);
  const [abierto, setAbierto] = useState(false);
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [cuentaId, setCuentaId] = useState("");
  const [enviando, setEnviando] = useState(false);
  const [error, setError] = useState("");

  const abrir = async () => {
    setError("");
    setAbierto(true);
    try {
      const res = await invoke<ResumenCuentas>("listar_cuentas");
      setCuentas(res.cuentas);
      setCuentaId(res.cuentas[0]?.id ?? "");
    } catch (err) {
      setError(mensajeDe(err));
    }
  };

  const confirmar = async () => {
    setError("");
    setEnviando(true);
    try {
      await invoke("resolver_conflicto_gasto_grupo", {
        eventoId: r.eventoId,
        cuentaId,
      });
      setResuelto(true);
      setAbierto(false);
      await alResolver();
    } catch (err) {
      setError(mensajeDe(err));
    } finally {
      setEnviando(false);
    }
  };

  return (
    <div className="mt-sm">
      <p className="account-meta text-normal">
        {etiqueta} {r.eventoId.slice(0, 8)}: {r.motivo}
        {resuelto && " — Resuelto: el gasto se aplica a la cuenta elegida."}
      </p>
      {puedeResolver && !resuelto && !abierto && (
        <button
          type="button"
          className="btn btn-secondary btn-sm"
          onClick={() => void abrir()}
        >
          Resolver
        </button>
      )}
      {abierto && (
        <div className="social-inline">
          <label className="form-label" htmlFor={`cuenta-${r.eventoId}`}>
            Cuenta para este gasto
          </label>
          <select
            id={`cuenta-${r.eventoId}`}
            className="form-control"
            value={cuentaId}
            onChange={(e) => setCuentaId(e.target.value)}
          >
            {cuentas.map((c) => (
              <option key={c.id} value={c.id}>
                {c.nombre} ({c.moneda})
              </option>
            ))}
          </select>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={enviando || !cuentaId}
            onClick={() => void confirmar()}
          >
            {enviando ? "Guardando…" : "Confirmar"}
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => setAbierto(false)}
          >
            Cancelar
          </button>
        </div>
      )}
      {error && (
        <p className="account-meta text-normal" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}