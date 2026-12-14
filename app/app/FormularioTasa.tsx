"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import CampoMonto from "@/components/ui/CampoMonto";
import SelectorFecha from "@/components/ui/SelectorFecha";
import { formatearMontoLocal } from "@/lib/money";

import { validarFormularioTasa } from "@/lib/tasas";
import type { DatosFormularioTasa, ErrorDominio, Moneda } from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

interface FormularioTasaProps {
  monedas: Moneda[];
  valoresIniciales?: DatosFormularioTasa;
  titulo?: string;
  avisoCorreccion?: boolean;
  onCancelar: () => void;
  onGuardado: () => Promise<void> | void;
}

function FormularioTasaContenido({
  monedas,
  valoresIniciales,
  titulo = "Registrar tasa de cambio",
  avisoCorreccion = false,
  onCancelar,
  onGuardado,
}: FormularioTasaProps) {
  const [origen, setOrigen] = useState(valoresIniciales?.origen ?? "");
  const [destino, setDestino] = useState(valoresIniciales?.destino ?? "");
  const [valor, setValor] = useState(
    (valoresIniciales?.valor ?? "").replace(",", "."),
  );
  const [vigenteDesde, setVigenteDesde] = useState(
    valoresIniciales?.vigenteDesde ?? valoresIniciales?.fecha ?? "",
  );
  const [vigenteHasta, setVigenteHasta] = useState(
    valoresIniciales?.vigenteHasta ?? "",
  );
  const [fuente, setFuente] = useState(valoresIniciales?.fuente ?? "");
  const [guardando, setGuardando] = useState(false);
  const [errorTasa, setErrorTasa] = useState<ErrorDominio | null>(null);
  const decimalesTasa = Math.max(
    monedas.find((moneda) => moneda.codigo === origen)?.decimales ?? 2,
    monedas.find((moneda) => moneda.codigo === destino)?.decimales ?? 2,
  );

  const manejarSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const errLocal = validarFormularioTasa({
      origen,
      destino,
      valor,
      fecha: vigenteDesde,
      vigenteDesde,
      vigenteHasta,
      fuente,
    });
    if (errLocal) {
      setErrorTasa(errLocal);
      return;
    }

    setGuardando(true);
    setErrorTasa(null);
    try {
      await invoke("registrar_tasa", {
        origen,
        destino,
        valor: valor.replace(",", "."),
        fecha: vigenteDesde,
        vigenteDesde,
        vigenteHasta: vigenteHasta.trim() || null,
        fuente,
      });
      await onGuardado();
    } catch (err: unknown) {
      setErrorTasa(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  return (
    <section className="form-card" aria-label={titulo}>
      <h2 className="form-title">{titulo}</h2>
      <p className="form-subtitle">
        Valor: cuántas unidades de la moneda destino equivalen a 1 unidad de la
        moneda origen. Se guarda únicamente en este dispositivo.
      </p>
      {avisoCorreccion && (
        <p className="field-hint">
          Se registrará una nueva tasa y se conservará la original. Si el par o
          las fechas eran incorrectos, elimina la original después de guardar la
          corrección.
        </p>
      )}
      <p className="field-hint" role="status" aria-live="polite">
        {origen && destino
          ? `1 ${origen} equivale a ${formatearMontoLocal(valor || "0", destino, false, decimalesTasa)}.`
          : "Selecciona las dos monedas para ver la equivalencia."}
      </p>

      {errorTasa && (
        <div className="error-alert" role="alert">
          <div className="error-alert-body">
            <strong aria-hidden="true">!</strong>
            <div>
              <strong>Revisa el campo «{errorTasa.campo}»: </strong>
              <span>{errorTasa.mensaje}</span>
            </div>
          </div>
        </div>
      )}

      <form onSubmit={manejarSubmit}>
        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="tasa-origen">
              Moneda origen
            </label>
            <select
              id="tasa-origen"
              value={origen}
              onChange={(e) => setOrigen(e.target.value)}
              className={`form-control ${errorTasa?.campo === "origen" ? "input-error" : ""}`}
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
            <label className="form-label" htmlFor="tasa-destino">
              Moneda destino
            </label>
            <select
              id="tasa-destino"
              value={destino}
              onChange={(e) => setDestino(e.target.value)}
              className={`form-control ${errorTasa?.campo === "destino" ? "input-error" : ""}`}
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
            <label className="form-label" htmlFor="tasa-valor">
              Valor
            </label>
            <CampoMonto
              id="tasa-valor"
              decimales={decimalesTasa}
              value={valor}
              onValueChange={setValor}
              className={`form-control ${errorTasa?.campo === "valor" ? "input-error" : ""}`}
            />
          </div>
        </div>

        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="tasa-vigente-desde">
              Inicio de vigencia
            </label>
            <SelectorFecha
              id="tasa-vigente-desde"
              value={vigenteDesde}
              required
              onChange={setVigenteDesde}
              className={
                errorTasa?.campo === "vigenteDesde" ||
                errorTasa?.campo === "fecha"
                  ? "input-error"
                  : ""
              }
            />
          </div>
          <div>
            <label className="form-label" htmlFor="tasa-vigente-hasta">
              Fin de vigencia (opcional)
            </label>
            <SelectorFecha
              id="tasa-vigente-hasta"
              value={vigenteHasta}
              onChange={setVigenteHasta}
              className={
                errorTasa?.campo === "vigenteHasta" ? "input-error" : ""
              }
            />
          </div>
          <div>
            <label className="form-label" htmlFor="tasa-fuente">
              Fuente
            </label>
            <input
              id="tasa-fuente"
              type="text"
              value={fuente}
              onChange={(e) => setFuente(e.target.value)}
              placeholder="Ej: BCV, Binance P2P, estimación propia"
              className={`form-control ${errorTasa?.campo === "fuente" ? "input-error" : ""}`}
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
            {guardando ? "Guardando…" : "Guardar tasa"}
          </button>
        </div>
      </form>
    </section>
  );
}

export default function FormularioTasa(props: FormularioTasaProps) {
  const vi = props.valoresIniciales;
  const claveInicial = `${vi?.origen ?? ""}|${vi?.destino ?? ""}|${vi?.valor ?? ""}|${vi?.vigenteDesde ?? vi?.fecha ?? ""}|${vi?.vigenteHasta ?? ""}|${vi?.fuente ?? ""}`;
  return <FormularioTasaContenido key={claveInicial} {...props} />;
}
