"use client";

import SelectorFecha from "@/components/ui/SelectorFecha";
import type { Cuenta, ErrorDominio } from "@/lib/tipos";

interface FiltrosInformeGastosProps {
  desde: string;
  hasta: string;
  maxFecha?: string;
  cuentaId: string;
  cuentas: Cuenta[];
  cargando: boolean;
  tieneRangoDefault: boolean;
  error: ErrorDominio | null;
  onCambiarDesde: (valor: string) => void;
  onCambiarHasta: (valor: string) => void;
  onCambiarCuenta: (valor: string) => void;
  onRestablecerMes: () => void;
  onSubmit: (e: React.FormEvent) => void;
}

export default function FiltrosInformeGastos({
  desde,
  hasta,
  maxFecha,
  cuentaId,
  cuentas,
  cargando,
  tieneRangoDefault,
  error,
  onCambiarDesde,
  onCambiarHasta,
  onCambiarCuenta,
  onRestablecerMes,
  onSubmit,
}: FiltrosInformeGastosProps) {
  return (
    <section className="form-card" aria-label="Filtros del informe de gastos">
      <form onSubmit={onSubmit}>
        <div className="form-row">
          <div className="form-group">
            <label className="form-label" htmlFor="informe-desde">
              Desde
            </label>
            <SelectorFecha
              id="informe-desde"
              max={maxFecha || undefined}
              required
              className={error?.campo === "desde" ? "input-error" : ""}
              value={desde}
              onChange={onCambiarDesde}
            />
          </div>

          <div className="form-group">
            <label className="form-label" htmlFor="informe-hasta">
              Hasta
            </label>
            <SelectorFecha
              id="informe-hasta"
              max={maxFecha || undefined}
              required
              className={error?.campo === "hasta" ? "input-error" : ""}
              value={hasta}
              onChange={onCambiarHasta}
            />
          </div>

          <div className="form-group">
            <label className="form-label" htmlFor="informe-cuenta">
              Cuenta
            </label>
            <select
              id="informe-cuenta"
              className={`form-control ${error?.campo === "cuenta" ? "input-error" : ""}`}
              value={cuentaId}
              onChange={(e) => onCambiarCuenta(e.target.value)}
            >
              <option value="">Todas las cuentas</option>
              {cuentas.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombre} ({c.moneda})
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="form-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onRestablecerMes}
            disabled={!tieneRangoDefault || cargando}
          >
            Mes en curso
          </button>
          <button type="submit" className="btn btn-primary" disabled={cargando}>
            {cargando ? "Consultando…" : "Aplicar filtros"}
          </button>
        </div>
      </form>
    </section>
  );
}
