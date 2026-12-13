"use client";

import type { SugerenciaCategoria } from "@/lib/tipos";

interface SugerenciaCategoriaBannerProps {
  sugerencia: SugerenciaCategoria | null;
  aceptada: boolean;
  onAceptar: () => void;
}

function formatearMotivo(sugerencia: SugerenciaCategoria): string {
  const motivoLimpio = sugerencia.motivo.trim();
  const origenTexto = String(sugerencia.origen).toLowerCase();

  if (
    origenTexto.includes("diccionario") ||
    /diccionario/i.test(motivoLimpio)
  ) {
    const matchComillas = /«([^»]+)»/.exec(motivoLimpio);
    const matchParen = /\(([^)]+)\)/.exec(motivoLimpio);
    const palabra = matchComillas?.[1] ?? matchParen?.[1];
    if (palabra) {
      return `Relacionada con la palabra «${palabra}».`;
    }
    return "Relacionada con palabras habituales de esta categoría.";
  }

  if (!motivoLimpio) return "";
  const conMayuscula =
    motivoLimpio.charAt(0).toUpperCase() + motivoLimpio.slice(1);
  return conMayuscula.endsWith(".") ? conMayuscula : `${conMayuscula}.`;
}

export default function SugerenciaCategoriaBanner({
  sugerencia,
  aceptada,
  onAceptar,
}: SugerenciaCategoriaBannerProps) {
  if (!sugerencia || aceptada) return null;

  const textoMotivo = formatearMotivo(sugerencia);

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
        {textoMotivo && <p className="suggestion-reason">{textoMotivo}</p>}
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
