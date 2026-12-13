"use client";

import type { ErrorDominio } from "@/lib/tipos";

interface AlertaErrorProps {
  error: ErrorDominio | string;
  onReintentar?: () => void;
  etiquetaReintento?: string;
}

export default function AlertaError({
  error,
  onReintentar,
  etiquetaReintento = "Reintentar",
}: AlertaErrorProps) {
  const texto =
    typeof error === "string"
      ? error
      : `Revisa el campo «${error.campo}»: ${error.mensaje}`;

  return (
    <div
      className={`error-alert ${onReintentar ? "error-alert-with-action" : ""}`.trim()}
      role="alert"
    >
      <span>{texto}</span>
      {onReintentar && (
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          onClick={onReintentar}
        >
          {etiquetaReintento}
        </button>
      )}
    </div>
  );
}
