"use client";

import type { SugerenciaCategoria } from "@/lib/tipos";

interface SugerenciaCategoriaBannerProps {
  sugerencia: SugerenciaCategoria | null;
  mostrandoComoSugerida: boolean;
  categoriaActual: string;
  onAceptar: () => void;
  onCambiarManual: () => void;
}

export default function SugerenciaCategoriaBanner({
  sugerencia,
  mostrandoComoSugerida,
  categoriaActual,
  onAceptar,
  onCambiarManual,
}: SugerenciaCategoriaBannerProps) {
  if (!sugerencia) return null;

  const estaAplicada =
    mostrandoComoSugerida && categoriaActual === sugerencia.categoriaValor;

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
        <p className="suggestion-reason">
          Motivo: {sugerencia.motivo}.{" "}
          {estaAplicada
            ? "Puedes aceptarla al confirmar el gasto o cambiarla antes de guardar."
            : "Mantienes tu selección manual; puedes aplicarla si lo prefieres."}
        </p>
      </div>

      <div className="suggestion-box-actions">
        {estaAplicada ? (
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            onClick={onCambiarManual}
          >
            Cambiar categoría
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-primary btn-xs"
            onClick={onAceptar}
          >
            Aceptar sugerencia
          </button>
        )}
      </div>
    </div>
  );
}
