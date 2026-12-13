"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import CampoMonto from "@/components/ui/CampoMonto";
import { formatearMontoLocal } from "@/lib/money";
import type { DetalleCuenta, ErrorDominio, Movimiento } from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

interface FormularioCorreccionProps {
  cuentaId: string;
  monedaCuenta: string;
  decimales: number;
  movimiento: Movimiento;
  onCorregido: (nuevoDetalle: DetalleCuenta) => Promise<void>;
  onCancelar: () => void;
}

export default function FormularioCorreccion({
  cuentaId,
  monedaCuenta,
  decimales,
  movimiento,
  onCorregido,
  onCancelar,
}: FormularioCorreccionProps) {
  const [montoCorrecto, setMontoCorrecto] = useState(movimiento.montoVigente);
  const [errorCorreccion, setErrorCorreccion] = useState<ErrorDominio | null>(
    null,
  );
  const [guardando, setGuardando] = useState(false);

  const manejarCorregirMovimiento = async (e: React.FormEvent) => {
    e.preventDefault();
    if (guardando) return;
    setErrorCorreccion(null);
    setGuardando(true);
    try {
      const nuevoDetalle = await invoke<DetalleCuenta>("corregir_movimiento", {
        cuentaId,
        movimientoId: movimiento.id,
        montoCorrecto,
      });
      await onCorregido(nuevoDetalle);
    } catch (err: unknown) {
      setErrorCorreccion(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  return (
    <section className="form-card" aria-label="Corregir movimiento">
      <h3 className="form-title">Corregir movimiento</h3>
      <p className="form-subtitle">
        El movimiento original ({movimiento.categoria} del{" "}
        {formatearFecha(movimiento.fecha)}) no se borrará: se registrará un
        ajuste por la diferencia. Si el movimiento no debió existir, escribe{" "}
        <strong>0</strong>.
      </p>

      {errorCorreccion && (
        <div className="error-alert" role="alert">
          <div className="error-alert-body">
            <strong aria-hidden="true">!</strong>
            <div>
              <strong>Revisa el campo «{errorCorreccion.campo}»: </strong>
              <span>{errorCorreccion.mensaje}</span>
            </div>
          </div>
        </div>
      )}

      <form onSubmit={manejarCorregirMovimiento}>
        <div className="form-group">
          <label className="form-label" htmlFor="monto-correcto">
            Monto correcto ({monedaCuenta}) — Valor vigente actual:{" "}
            {formatearMontoLocal(movimiento.montoVigente, monedaCuenta)}
          </label>
          <CampoMonto
            id="monto-correcto"
            decimales={decimales}
            value={montoCorrecto}
            onValueChange={setMontoCorrecto}
            className={`form-control ${errorCorreccion?.campo === "monto" ? "input-error" : ""}`}
          />
        </div>

        <div className="form-actions">
          <button
            type="button"
            onClick={onCancelar}
            className="btn btn-ghost"
            disabled={guardando}
          >
            Cancelar
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={guardando}
          >
            {guardando ? "Guardando…" : "Registrar ajuste de corrección"}
          </button>
        </div>
      </form>
    </section>
  );
}
