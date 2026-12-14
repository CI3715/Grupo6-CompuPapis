"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { formatearMontoLocal } from "@/lib/money";

interface Pago {
  deudor_id: string;
  acreedor_id: string;
  deudor: string;
  acreedor: string;
  monto: string;
}

interface Propuesta {
  grupo_id: string;
  moneda: string;
  pagos: Pago[];
  minimo_comprobado: boolean;
}

interface Props {
  grupoId: string;
  decimales?: number;
  ocupado: boolean;
  ejecutar: (accion: () => Promise<void>, mensaje?: string) => Promise<void>;
}

export default function SimplificarDeudas({
  grupoId,
  decimales = 2,
  ocupado,
  ejecutar,
}: Props) {
  const [propuesta, setPropuesta] = useState<Propuesta | null>(null);

  async function consultar() {
    if (ocupado) {
      return;
    }

    // Quitamos la propuesta anterior antes de hacer otra consulta
    setPropuesta(null);

    async function buscar() {
      // Le pedimos a Rust los pagos del grupo
      const resp = await invoke<Propuesta>("operacion_social", {
        accion: "simplificar_deudas",
        datos: {
          id: grupoId,
        },
      });

      if (resp.grupo_id !== grupoId) {
        throw new Error("Los datos son de otro grupo.");
      }

      setPropuesta(resp);
    }

    await ejecutar(buscar);
  }

  const pagos = [];

  // Armamos la lista con los pagos que nos dio Rust
  if (propuesta !== null) {
    for (let i = 0; i < propuesta.pagos.length; i++) {
      const p = propuesta.pagos[i];
      const monto = formatearMontoLocal(
        p.monto,
        propuesta.moneda,
        false,
        decimales,
      );

      pagos.push(
        <div className="social-row" key={i}>
          <div>
            <strong>{p.deudor}</strong>
            <p className="social-muted">Le paga a {p.acreedor}</p>
          </div>

          <strong>{monto}</strong>
        </div>,
      );
    }
  }

  return (
    <section className="form-card social-wide">
      <h2 className="form-title">Simplificar deudas</h2>

      <p className="social-muted">
        Consulta cómo pueden pagarse las deudas del grupo con menos pagos.
      </p>

      <div className="form-actions form-actions-spaced">
        <button
          className="btn btn-primary"
          type="button"
          disabled={ocupado}
          onClick={() => void consultar()}
        >
          {ocupado ? "Espera..." : "Ver pagos sugeridos"}
        </button>
      </div>

      {/* Mostramos los pagos sin cambiar los balances del grupo */}
      {propuesta !== null && (
        <div className="form-divider">
          {pagos.length === 0 ? (
            <p>No hay deudas pendientes entre los miembros.</p>
          ) : (
            <>
              <p>Cantidad de pagos: {pagos.length}</p>

              {pagos}
            </>
          )}

          {!propuesta.minimo_comprobado && (
            <p className="social-muted">
              No se comprobó si esta es la menor cantidad posible de pagos.
            </p>
          )}

          <p>Estos son pagos sugeridos. Los balances no han cambiado.</p>
        </div>
      )}
    </section>
  );
}
