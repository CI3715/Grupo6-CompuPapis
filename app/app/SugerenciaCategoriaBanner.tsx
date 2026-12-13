"use client";

import type { SugerenciaCategoria } from "@/lib/tipos";

interface SugerenciaCategoriaBannerProps {
  sugerencia: SugerenciaCategoria | null;
  aceptada: boolean;
  onAceptar: () => void;
}

export default function SugerenciaCategoriaBanner({
  sugerencia,
  aceptada,
  onAceptar,
}: SugerenciaCategoriaBannerProps) {
  if (!sugerencia || aceptada) return null;

  return (
    <div
      className="suggestion-box"
      role="status"
      aria-live="polite"
      data-origen={sugerencia.origen}
    >
      <div className="suggestion-box-content">
        <div className="suggestion-box-header">
          <span className="badge badge-sugerida">Sugerida</span>
          <strong className="suggestion-category">{sugerencia.etiqueta}</strong>
        </div>
        <p className="suggestion-reason">Motivo: {sugerencia.motivo}.</p>
      </div>

      <div className="suggestion-box-actions">
        <button
          type="button"
          className="btn btn-primary btn-xs"
          onClick={onAceptar}
        >
          Aceptar sugerencia
        </button>
      </div>
    </div>
  );
}
