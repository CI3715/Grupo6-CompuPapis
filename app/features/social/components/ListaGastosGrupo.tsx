import type { Detalle } from "@/features/social/types";
import {
  calcularPorcentajeParticipacion,
  unidadResiduoParaEscala,
} from "@/lib/division";
import { formatearFecha } from "@/lib/utilidades";

interface Props {
  detalle: Detalle;
}

function decimalesDeTexto(monto: string): number {
  const idx = monto.indexOf(".");
  return idx === -1 ? 2 : Math.max(2, monto.length - idx - 1);
}

export default function ListaGastosGrupo({ detalle }: Props) {
  return (
    <section className="form-card social-wide">
      <h2 className="form-title">Gastos</h2>

      {detalle.gastos.length === 0 ? (
        <p className="social-muted">Todavía no hay gastos registrados.</p>
      ) : (
        detalle.gastos.map((g) => (
          <div className="social-row" key={g.id}>
            <div>
              <strong>{g.concepto}</strong>

              <p className="social-muted">
                {formatearFecha(g.fecha)} · Pagó{" "}
                {detalle.miembros.find((m) => m.id === g.pagado_por)
                  ?.nombre_visible ?? "un miembro"}
              </p>

              {g.partes.map((p) => {
                const pct = calcularPorcentajeParticipacion(p.monto, g.monto);
                return (
                  <p className="social-muted" key={p.usuario_id}>
                    @{p.nombre_usuario}: {p.monto} {detalle.moneda}
                    {pct ? ` (${pct.texto})` : ""}
                    {p.recibio_residuo === true
                      ? ` · incluye ${unidadResiduoParaEscala(decimalesDeTexto(p.monto))} de redondeo`
                      : ""}
                  </p>
                );
              })}
            </div>

            <strong>
              {g.monto} {detalle.moneda}
            </strong>
          </div>
        ))
      )}
    </section>
  );
}
