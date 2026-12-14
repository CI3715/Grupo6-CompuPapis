"use client";

import { useEffect, useRef, useState } from "react";
import type { Moneda } from "@/lib/tipos";

interface Props {
  monedasDisponibles: Moneda[];
  ocupado: boolean;
  onCancelar?: () => void;
  onCrear: (datos: {
    nombre: string;
    descripcion: string | null;
    actividad: string | null;
    moneda: string;
  }) => Promise<void>;
}

export default function FormularioCrearGrupo({
  monedasDisponibles,
  ocupado,
  onCancelar,
  onCrear,
}: Props) {
  const [nombre, setNombre] = useState("");
  const [descripcion, setDescripcion] = useState("");
  const [actividad, setActividad] = useState("");
  const [moneda, setMoneda] = useState("");
  const seccionRef = useRef<HTMLElement>(null);
  const nombreInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    seccionRef.current?.scrollIntoView({
      behavior: "smooth",
      block: "center",
    });
    nombreInputRef.current?.focus({ preventScroll: true });
  }, []);

  const monedaSeleccionada = monedasDisponibles.some((m) => m.codigo === moneda)
    ? moneda
    : (monedasDisponibles.find((m) => m.codigo === "USD")?.codigo ??
      monedasDisponibles[0]?.codigo ??
      "");

  const manejarEnvio = async (e: React.FormEvent) => {
    e.preventDefault();

    if (ocupado || !monedaSeleccionada) return;

    await onCrear({
      nombre: nombre.trim(),
      descripcion: descripcion.trim() || null,
      actividad: actividad.trim() || null,
      moneda: monedaSeleccionada,
    });

    setNombre("");
    setDescripcion("");
    setActividad("");
  };

  return (
    <section ref={seccionRef} className="form-card social-wide">
      <h2 className="form-title">Crear grupo</h2>

      <form onSubmit={(e) => void manejarEnvio(e)}>
        <label className="form-label" htmlFor="nombre-grupo">
          Nombre
        </label>

        <input
          ref={nombreInputRef}
          id="nombre-grupo"
          className="form-control"
          value={nombre}
          required
          onChange={(e) => setNombre(e.target.value)}
        />

        <label className="form-label mt-3.5" htmlFor="descripcion-grupo">
          Descripción (opcional)
        </label>

        <input
          id="descripcion-grupo"
          className="form-control"
          value={descripcion}
          onChange={(e) => setDescripcion(e.target.value)}
        />

        <label className="form-label mt-3.5" htmlFor="actividad-grupo">
          Fecha o actividad (opcional)
        </label>

        <input
          id="actividad-grupo"
          className="form-control"
          placeholder="Por ejemplo, viaje en marzo"
          value={actividad}
          onChange={(e) => setActividad(e.target.value)}
        />

        <label className="form-label mt-3.5" htmlFor="moneda-grupo">
          Moneda del grupo
        </label>

        <select
          id="moneda-grupo"
          className="form-control"
          value={monedaSeleccionada}
          required
          disabled={ocupado || monedasDisponibles.length === 0}
          onChange={(e) => setMoneda(e.target.value)}
        >
          {monedasDisponibles.length === 0 && (
            <option value="">Cargando monedas...</option>
          )}

          {monedasDisponibles.map((m) => (
            <option key={m.codigo} value={m.codigo}>
              {m.codigo} - {m.nombre} ({m.simbolo})
            </option>
          ))}
        </select>

        <div className="form-actions form-actions-spaced">
          {onCancelar && (
            <button
              type="button"
              className="btn btn-ghost"
              disabled={ocupado}
              onClick={onCancelar}
            >
              Cancelar
            </button>
          )}
          <button
            type="submit"
            className="btn btn-primary"
            disabled={
              ocupado || !monedaSeleccionada || monedasDisponibles.length === 0
            }
          >
            Crear grupo
          </button>
        </div>
      </form>
    </section>
  );
}
