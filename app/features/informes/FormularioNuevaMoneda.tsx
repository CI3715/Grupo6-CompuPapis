"use client";

import type { ErrorDominio } from "@/lib/tipos";

interface FormularioNuevaMonedaProps {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: string;
  error: ErrorDominio | null;
  onCambiarCodigo: (valor: string) => void;
  onCambiarNombre: (valor: string) => void;
  onCambiarSimbolo: (valor: string) => void;
  onCambiarDecimales: (valor: string) => void;
  onCancelar: () => void;
  onSubmit: (e: React.FormEvent) => void;
}

export default function FormularioNuevaMoneda({
  codigo,
  nombre,
  simbolo,
  decimales,
  error,
  onCambiarCodigo,
  onCambiarNombre,
  onCambiarSimbolo,
  onCambiarDecimales,
  onCancelar,
  onSubmit,
}: FormularioNuevaMonedaProps) {
  return (
    <div className="form-divider">
      <h2 className="form-title">Registrar moneda propia</h2>
      <p className="form-subtitle">
        Una vez creada podrás usarla en cuentas nuevas y en tasas.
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

      <form onSubmit={onSubmit}>
        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="moneda-codigo">
              Código (3 a 5 letras)
            </label>
            <input
              id="moneda-codigo"
              type="text"
              value={codigo}
              onChange={(e) => onCambiarCodigo(e.target.value.toUpperCase())}
              placeholder="Ej: BTC"
              className={`form-control ${error?.campo === "codigo" ? "input-error" : ""}`}
            />
          </div>
          <div>
            <label className="form-label" htmlFor="moneda-nombre">
              Nombre
            </label>
            <input
              id="moneda-nombre"
              type="text"
              value={nombre}
              onChange={(e) => onCambiarNombre(e.target.value)}
              placeholder="Ej: Bitcoin"
              className={`form-control ${error?.campo === "nombre" ? "input-error" : ""}`}
            />
          </div>
          <div>
            <label className="form-label" htmlFor="moneda-simbolo">
              Símbolo
            </label>
            <input
              id="moneda-simbolo"
              type="text"
              value={simbolo}
              onChange={(e) => onCambiarSimbolo(e.target.value)}
              placeholder="Ej: ₿"
              className={`form-control ${error?.campo === "simbolo" ? "input-error" : ""}`}
            />
          </div>
          <div>
            <label className="form-label" htmlFor="moneda-decimales">
              Decimales (0 a 8)
            </label>
            <input
              id="moneda-decimales"
              type="text"
              inputMode="numeric"
              value={decimales}
              onChange={(e) => onCambiarDecimales(e.target.value)}
              placeholder="2"
              className={`form-control ${error?.campo === "decimales" ? "input-error" : ""}`}
            />
          </div>
        </div>

        <div className="form-actions">
          <button type="button" onClick={onCancelar} className="btn btn-ghost">
            Cancelar
          </button>
          <button type="submit" className="btn btn-primary">
            Guardar moneda
          </button>
        </div>
      </form>
    </div>
  );
}
