"use client";

interface EstadoCargaProps {
  mensaje: string;
  className?: string;
}

export default function EstadoCarga({
  mensaje,
  className = "",
}: EstadoCargaProps) {
  return (
    <div
      className={`status-loading-card ${className}`.trim()}
      role="status"
      aria-live="polite"
    >
      <span className="status-loading-dot" aria-hidden="true" />
      <span>{mensaje}</span>
    </div>
  );
}
