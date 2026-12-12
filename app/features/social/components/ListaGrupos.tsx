import type { Grupos } from "@/features/social/types";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

interface Props {
  grupos: Grupos | null;
  cargandoInicial: boolean;
  ocupado: boolean;
  onAbrirGrupo: (id: string) => void;
  onResponderInvitacion: (id: string, aceptar: boolean) => void;
}

export default function ListaGrupos({
  grupos,
  cargandoInicial,
  ocupado,
  onAbrirGrupo,
  onResponderInvitacion,
}: Props) {
  return (
    <>
      <section className="form-card">
        <h2 className="form-title">Mis grupos</h2>

        {!grupos ? (
          <p className="social-muted">
            {cargandoInicial
              ? "Cargando grupos…"
              : "No se pudieron cargar los grupos."}
          </p>
        ) : grupos.grupos.length ? (
          grupos.grupos.map((g) => (
            <div className="social-row" key={g.id}>
              <div>
                <div className="account-name-row">
                  <strong>{g.nombre}</strong>
                  <span className={obtenerClaseBadgeMoneda(g.moneda)}>
                    {g.moneda}
                  </span>
                </div>
                <p className="social-muted">
                  {g.es_admin ? "Administrador" : "Miembro"}
                </p>
              </div>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                disabled={ocupado}
                onClick={() => onAbrirGrupo(g.id)}
              >
                Ver grupo
              </button>
            </div>
          ))
        ) : (
          <p className="social-muted">
            Todavía no perteneces a ningún grupo.
          </p>
        )}
      </section>

      <section className="form-card social-wide">
        <h2 className="form-title">Invitaciones a grupos</h2>

        {cargandoInicial ? (
          <p className="social-muted">Cargando invitaciones…</p>
        ) : !grupos ? (
          <p className="social-muted">
            No se pudieron cargar las invitaciones.
          </p>
        ) : grupos.invitaciones.length ? (
          grupos.invitaciones.map((g) => (
            <div className="social-row" key={g.id}>
              <div>
                <strong>{g.nombre}</strong>
                <p className="social-muted">{g.moneda}</p>
              </div>
              <div className="social-actions">
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={ocupado}
                  onClick={() => onResponderInvitacion(g.id, true)}
                >
                  Aceptar
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={ocupado}
                  onClick={() => onResponderInvitacion(g.id, false)}
                >
                  Rechazar
                </button>
              </div>
            </div>
          ))
        ) : (
          <p className="social-muted">
            No tienes invitaciones pendientes.
          </p>
        )}
      </section>
    </>
  );
}