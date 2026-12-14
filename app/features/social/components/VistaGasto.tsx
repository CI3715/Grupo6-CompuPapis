"use client";

import { dividirGasto, type ReglaDivision } from "@/lib/division";
import { formatearMontoLocal } from "@/lib/money";
import CampoMonto from "@/components/ui/CampoMonto";
import SelectorFecha from "@/components/ui/SelectorFecha";
import { useRef, useState } from "react";

type Miembro = {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
  es_admin: boolean;
};

export default function VistaGasto({
  miembros,
  moneda,
  decimales = 2,
  registrar,
}: {
  miembros: Miembro[];
  moneda: string;
  decimales?: number;
  registrar: (datos: {
    concepto: string;
    monto: string;
    fecha: string;
    pagado_por: string;
    regla: ReglaDivision;
    participantes: { usuario_id: string; valor: string | null }[];
  }) => Promise<{ pendiente?: boolean }>;
}) {
  const [monto, setMonto] = useState("");
  const [guardando, setGuardando] = useState(false);
  const envioEnCurso = useRef(false);
  const [errorServidor, setErrorServidor] = useState("");
  const [exito, setExito] = useState(false);
  const [pendienteEnvio, setPendienteEnvio] = useState(false);
  const [concepto, setConcepto] = useState("");
  const [fecha, setFecha] = useState("");
  const [pagador, setPagador] = useState("");
  const [regla, setRegla] = useState<ReglaDivision>("iguales");
  const [participantes, setParticipantes] = useState<string[]>([]);
  const [valores, setValores] = useState<Record<string, string>>({});
  let partes: ReturnType<typeof dividirGasto> = [];
  let mensaje = "";
  if (monto || participantes.length) {
    try {
      partes = dividirGasto(
        monto,
        regla,
        miembros
          .filter((m) => participantes.includes(m.id))
          .map((m) => ({
            id: m.id,
            nombre_usuario: m.nombre_usuario,
            valor: valores[m.id] ?? "",
          })),
        decimales,
      );
    } catch (error: unknown) {
      mensaje = error instanceof Error ? error.message : "Revisa la división.";
    }
  }
  return (
    <section className="form-card social-wide">
      <h2 className="form-title">Vista previa de gasto</h2>
      <p className="social-muted">
        Calcula las partes antes de registrar el gasto.
      </p>
      <div className="form-row">
        <div>
          <label className="form-label" htmlFor="concepto-gasto">
            Concepto
          </label>
          <input
            id="concepto-gasto"
            className="form-control"
            value={concepto}
            onChange={(e) => setConcepto(e.target.value)}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="fecha-gasto">
            Fecha
          </label>
          <SelectorFecha
            id="fecha-gasto"
            value={fecha}
            required
            onChange={setFecha}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="pagador-gasto">
            Quién pagó
          </label>
          <select
            id="pagador-gasto"
            className="form-control"
            value={pagador}
            onChange={(e) => setPagador(e.target.value)}
          >
            <option value="">Selecciona un miembro</option>
            {miembros.map((m) => (
              <option key={m.id} value={m.id}>
                {m.nombre_visible}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label className="form-label" htmlFor="monto-gasto">
            Monto ({moneda})
          </label>
          <CampoMonto
            className="form-control"
            id="monto-gasto"
            decimales={decimales}
            value={monto}
            onValueChange={setMonto}
          />
        </div>
        <div>
          <label className="form-label" htmlFor="regla-gasto">
            División
          </label>
          <select
            className="form-control"
            id="regla-gasto"
            value={regla}
            onChange={(e) => setRegla(e.target.value as ReglaDivision)}
          >
            <option value="iguales">Partes iguales</option>
            <option value="porcentajes">Porcentajes</option>
            <option value="montos_fijos">Montos fijos</option>
          </select>
        </div>
      </div>
      <h3 className="social-subheading">Participantes</h3>
      {miembros.map((m) => (
        <div key={m.id} className="social-row">
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={participantes.includes(m.id)}
              onChange={(e) =>
                setParticipantes((prev) =>
                  e.target.checked
                    ? [...prev, m.id]
                    : prev.filter((id) => id !== m.id),
                )
              }
            />
            <span>
              {m.nombre_visible}{" "}
              <span className="social-muted">@{m.nombre_usuario}</span>
            </span>
          </label>
          {regla === "montos_fijos" && participantes.includes(m.id) && (
            <CampoMonto
              className="form-control social-value"
              aria-label={`Monto de ${m.nombre_visible}`}
              decimales={decimales}
              value={valores[m.id] ?? ""}
              onValueChange={(valor) =>
                setValores((prev) => ({ ...prev, [m.id]: valor }))
              }
            />
          )}
          {regla === "porcentajes" && participantes.includes(m.id) && (
            <input
              className="form-control social-value"
              inputMode="decimal"
              aria-label={`${regla === "porcentajes" ? "Porcentaje" : "Monto"} de ${m.nombre_visible}`}
              placeholder="0,00"
              value={valores[m.id] ?? ""}
              onChange={(e) =>
                setValores((prev) => ({ ...prev, [m.id]: e.target.value }))
              }
            />
          )}
        </div>
      ))}
      {mensaje && (
        <p className="social-muted" role="status">
          {mensaje}
        </p>
      )}
      {partes.length > 0 && (
        <div>
          <h3 className="social-subheading">Partes</h3>
          {partes.map((p) => (
            <div className="social-part-row" key={p.id}>
              <div className="social-part-header">
                <span className="social-part-user">
                  @{p.nombre_usuario}
                  <span className="badge badge-porcentaje">
                    {p.porcentajeTexto}
                  </span>
                  {p.residuo && (
                    <span className="badge badge-grupo">
                      +{p.unidadResiduo} de redondeo
                    </span>
                  )}
                </span>
                <strong>
                  {formatearMontoLocal(p.monto, moneda, false, decimales)}
                </strong>
              </div>
              <div className="social-part-bar-track" aria-hidden="true">
                <div
                  className="social-part-bar-fill"
                  style={{ width: `${p.porcentajeAncho}%` }}
                />
              </div>
            </div>
          ))}
        </div>
      )}
      {errorServidor && (
        <p className="error-alert" role="alert">
          {errorServidor}
        </p>
      )}
      {exito && (
        <p className="social-notice" role="status">
          {pendienteEnvio
            ? "Gasto guardado: pendiente de envío. Se enviará cuando vuelva la conexión."
            : "Gasto registrado."}
        </p>
      )}
      <div className="form-actions form-actions-spaced">
        <button
          type="button"
          className="btn btn-primary"
          disabled={
            guardando ||
            !concepto.trim() ||
            !fecha ||
            !pagador ||
            partes.length === 0
          }
          onClick={() => {
            if (envioEnCurso.current) return;
            envioEnCurso.current = true;
            setGuardando(true);
            setErrorServidor("");
            setExito(false);
            setPendienteEnvio(false);
            void registrar({
              concepto: concepto.trim(),
              monto,
              fecha,
              pagado_por: pagador,
              regla,
              participantes: participantes.map((usuario_id) => ({
                usuario_id,
                valor:
                  regla === "iguales" ? null : (valores[usuario_id] ?? ""),
              })),
            })
              .then((resultado) => {
                setMonto("");
                setConcepto("");
                setParticipantes([]);
                setValores({});
                setExito(true);
                setPendienteEnvio(resultado.pendiente === true);
              })
              .catch((e: unknown) =>
                setErrorServidor(
                  typeof e === "object" && e !== null && "mensaje" in e
                    ? String(e.mensaje)
                    : "No se pudo registrar el gasto.",
                ),
              )
              .finally(() => {
                envioEnCurso.current = false;
                setGuardando(false);
              });
          }}
        >
          {guardando ? "Guardando…" : "Registrar gasto"}
        </button>
      </div>
    </section>
  );
}
