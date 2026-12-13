import type { GastoEnCola, PendienteAplicar } from "@/lib/tipos";
import { formatearFecha } from "@/lib/utilidades";

interface Props {
  pendientes: PendienteAplicar[];
  cola: GastoEnCola[];
  ocupado: boolean;
  obtenerNombreGrupo: (id: string) => string;
  onDescartarRechazo: (clave: string) => void;
}

export default function BannersSyncGrupos({
  pendientes,
  cola,
  ocupado,
  obtenerNombreGrupo,
  onDescartarRechazo,
}: Props) {
  return (
    <>
      {pendientes.length > 0 && (
        <section className="form-card">
          <h2 className="form-title">Partes pendientes de aplicar</h2>
          <p className="social-notice" role="status">
            Estas partes llegaron de tus grupos, pero aún no elegiste la cuenta
            donde aplicarlas. Abre el grupo y elige una cuenta: se aplicarán en
            cuanto la elijas.
          </p>
          {pendientes.map((p) => (
            <div className="social-row" key={p.id}>
              <div>
                <strong>
                  {obtenerNombreGrupo(p.grupo_id)} · {p.concepto}
                </strong>
                <p className="social-muted">
                  {formatearFecha(p.fecha)}
                  {p.recibio_residuo ? " · incluye 0,01 de redondeo" : ""}
                </p>
              </div>
              <strong>
                {p.monto_parte} {p.moneda}
              </strong>
            </div>
          ))}
        </section>
      )}

      {cola.length > 0 && (
        <section className="form-card">
          <h2 className="form-title">Gastos en cola</h2>
          {cola.map((g) =>
            g.estado === "rechazado" ? (
              <div className="error-alert" role="alert" key={g.clave}>
                <div>
                  <strong>No se pudo enviar «{g.concepto}»: </strong>
                  <span>{g.motivo ?? "El servidor rechazó la operación."}</span>
                </div>
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={ocupado}
                  onClick={() => onDescartarRechazo(g.clave)}
                >
                  Entendido
                </button>
              </div>
            ) : (
              <div className="social-row" key={g.clave}>
                <div>
                  <strong>{g.concepto}</strong>
                  <p className="social-muted">Pendiente de envío</p>
                </div>
                <strong>{g.monto}</strong>
              </div>
            ),
          )}
        </section>
      )}
    </>
  );
}
