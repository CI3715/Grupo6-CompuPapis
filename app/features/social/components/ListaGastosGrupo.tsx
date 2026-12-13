import type { Detalle } from "@/features/social/types";
import { formatearFecha } from "@/lib/utilidades";

interface Props {
  detalle: Detalle;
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

              {g.partes.map((p) => (
                <p className="social-muted" key={p.usuario_id}>
                  @{p.nombre_usuario}: {p.monto} {detalle.moneda}
                  {p.recibio_residuo === true
                    ? " · incluye 0,01 de redondeo"
                    : ""}
                </p>
              ))}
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
