"use client";

import CampoMonto from "@/components/ui/CampoMonto";
import AlertaError from "@/components/ui/AlertaError";
import type { GrupoOpciones } from "@/lib/opcionesCategoria";
import type { ErrorDominio } from "@/lib/tipos";

import type { ModoFormularioPresupuesto } from "./usePresupuestos";

interface FormularioPresupuestoProps {
  modo: Exclude<ModoFormularioPresupuesto, "cerrado">;
  gruposGasto: GrupoOpciones[];
  monedaBase: string;
  decimales: number;
  simboloBase: string;
  categoriaId: string;
  monto: string;
  umbral: string;
  error: ErrorDominio | null;
  guardando: boolean;
  onCambiarCategoria: (valor: string) => void;
  onCambiarMonto: (valor: string) => void;
  onCambiarUmbral: (valor: string) => void;
  onCancelar: () => void;
  onSubmit: (e: React.FormEvent) => void;
}

export default function FormularioPresupuesto({
  modo,
  gruposGasto,
  monedaBase,
  decimales,
  simboloBase,
  categoriaId,
  monto,
  umbral,
  error,
  guardando,
  onCambiarCategoria,
  onCambiarMonto,
  onCambiarUmbral,
  onCancelar,
  onSubmit,
}: FormularioPresupuestoProps) {
  return (
    <section
      className="form-card"
      aria-label={
        modo === "cambiar"
          ? "Cambiar presupuesto mensual"
          : "Definir nuevo presupuesto mensual"
      }
    >
      <div className="form-card-header">
        <h2 className="form-title">
          {modo === "cambiar"
            ? "Cambiar límite mensual"
            : "Definir presupuesto mensual"}
        </h2>
        <p className="field-hint">
          Rige desde el mes en curso y se repite cada mes hasta que lo cambies o
          lo quites. Los gastos en subcategorías también cuentan para su
          categoría padre.
        </p>
      </div>

      {error && <AlertaError error={error} />}

      <form onSubmit={onSubmit}>
        <div className="form-row">
          <div className="form-group">
            <label className="form-label" htmlFor="presupuesto-categoria">
              Categoría o subcategoría de gasto
            </label>
            <select
              id="presupuesto-categoria"
              className={`form-control ${error?.campo === "categoria" ? "input-error" : ""}`}
              value={categoriaId}
              disabled={modo === "cambiar" || guardando}
              onChange={(e) => onCambiarCategoria(e.target.value)}
            >
              <option value="">Selecciona una categoría…</option>
              {gruposGasto.map((grupo) => (
                <optgroup
                  key={grupo.categoria.id}
                  label={grupo.categoria.nombre}
                >
                  <option value={grupo.categoria.id}>
                    {grupo.categoria.nombre}
                  </option>
                  {grupo.subcategorias.map((sub) => (
                    <option key={sub.id} value={sub.id}>
                      {grupo.categoria.nombre} › {sub.nombre}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
            <span className="field-hint">
              Solo categorías activas de gasto (no ingresos ni archivadas).
            </span>
          </div>

          <div className="form-group">
            <label className="form-label" htmlFor="presupuesto-monto">
              Límite mensual ({monedaBase})
            </label>
            <CampoMonto
              id="presupuesto-monto"
              decimales={decimales}
              className={`form-control ${error?.campo === "monto" ? "input-error" : ""}`}
              value={monto}
              disabled={guardando}
              onValueChange={onCambiarMonto}
            />
            <span className="field-hint">
              Monto positivo expresado en tu moneda base ({simboloBase}).
            </span>
          </div>

          <div className="form-group">
            <label className="form-label" htmlFor="presupuesto-umbral">
              Umbral de aviso (%)
            </label>
            <input
              id="presupuesto-umbral"
              type="number"
              min={1}
              max={99}
              step={1}
              className={`form-control ${error?.campo === "umbral" ? "input-error" : ""}`}
              value={umbral}
              disabled={guardando}
              onChange={(e) => onCambiarUmbral(e.target.value)}
            />
            <span className="field-hint">
              Entre 1% y 99% (por defecto 80%).
            </span>
          </div>
        </div>

        <div className="form-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onCancelar}
            disabled={guardando}
          >
            Cancelar
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={guardando}
          >
            {guardando
              ? "Guardando…"
              : modo === "cambiar"
                ? "Guardar cambio"
                : "Guardar presupuesto"}
          </button>
        </div>
      </form>
    </section>
  );
}
