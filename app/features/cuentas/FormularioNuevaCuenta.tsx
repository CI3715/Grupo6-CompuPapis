"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import CampoMonto from "@/components/ui/CampoMonto";
import type { ErrorDominio, Moneda } from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

interface FormularioNuevaCuentaProps {
  monedas: Moneda[];
  onCuentaCreada: () => Promise<void>;
  onCancelar: () => void;
}

export default function FormularioNuevaCuenta({
  monedas,
  onCuentaCreada,
  onCancelar,
}: FormularioNuevaCuentaProps) {
  const [nombre, setNombre] = useState("");
  const [tipo, setTipo] = useState("efectivo");
  const [moneda, setMoneda] = useState("");
  const [saldoInicial, setSaldoInicial] = useState("0.00");
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [guardando, setGuardando] = useState(false);

  const manejarCrearCuenta = async (e: React.FormEvent) => {
    e.preventDefault();
    if (guardando) return;
    setError(null);
    setGuardando(true);
    try {
      await invoke("crear_cuenta", { nombre, tipo, moneda, saldoInicial });
      setNombre("");
      setSaldoInicial("0.00");
      setMoneda("");
      await onCuentaCreada();
    } catch (err: unknown) {
      setError(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  return (
    <section className="form-card" aria-label="Registrar nueva cuenta">
      <h2 className="form-title">Registrar nueva cuenta</h2>
      <p className="form-subtitle">
        Los datos se guardan únicamente en este dispositivo. La moneda no podrá
        cambiarse después de creada.
      </p>

      {error && (
        <div className="error-alert" role="alert">
          <div className="error-alert-body">
            <strong aria-hidden="true">!</strong>
            <div>
              <strong>Revisa el campo «{error.campo}»: </strong>
              <span>{error.mensaje}</span>
            </div>
          </div>
        </div>
      )}

      <form onSubmit={manejarCrearCuenta}>
        <div className="form-group">
          <label className="form-label" htmlFor="cuenta-nombre">
            Nombre de la cuenta
          </label>
          <input
            id="cuenta-nombre"
            type="text"
            value={nombre}
            onChange={(e) => setNombre(e.target.value)}
            placeholder="Ej: Cartera, Cuenta nómina, Billetera dólares"
            className={`form-control ${error?.campo === "nombre" ? "input-error" : ""}`}
          />
        </div>

        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="cuenta-tipo">
              Tipo de cuenta
            </label>
            <select
              id="cuenta-tipo"
              value={tipo}
              onChange={(e) => setTipo(e.target.value)}
              className={`form-control ${error?.campo === "tipo" ? "input-error" : ""}`}
            >
              <option value="efectivo">Efectivo</option>
              <option value="banco">Banco</option>
              <option value="billetera digital">Billetera digital</option>
            </select>
          </div>

          <div>
            <label className="form-label" htmlFor="cuenta-moneda">
              Moneda
            </label>
            <select
              id="cuenta-moneda"
              value={moneda}
              onChange={(e) => setMoneda(e.target.value)}
              className={`form-control ${error?.campo === "moneda" ? "input-error" : ""}`}
            >
              <option value="" disabled hidden>
                Seleccione...
              </option>
              {monedas.map((m) => (
                <option key={m.codigo} value={m.codigo}>
                  {m.codigo} ({m.simbolo})
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="form-label" htmlFor="cuenta-saldo-inicial">
              Saldo inicial
            </label>
            <CampoMonto
              id="cuenta-saldo-inicial"
              decimales={
                monedas.find((m) => m.codigo === moneda)?.decimales ?? 2
              }
              value={saldoInicial}
              onValueChange={setSaldoInicial}
              className={`form-control ${error?.campo === "saldo_inicial" ? "input-error" : ""}`}
            />
          </div>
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
            {guardando ? "Guardando…" : "Guardar cuenta"}
          </button>
        </div>
      </form>
    </section>
  );
}
