import type { Detalle } from "@/features/social/types";

interface Props {
  detalle: Detalle;
}

export default function ListaBalancesGrupo({ detalle }: Props) {
  return (
    <section className="form-card social-wide">
      <h2 className="form-title">Balances</h2>

      <p className="social-muted">
        Positivo: le deben. Negativo: debe.
      </p>

      {detalle.balances.map((b) => {
        const esNegativo = b.balance.startsWith("-");
        const esCero = Number(b.balance) === 0;

        const claseBalance = esCero
          ? ""
          : esNegativo
            ? "amount-negative"
            : "amount-positive";

        return (
          <div className="social-row" key={b.usuario_id}>
            <div>
              <strong>{b.nombre_visible}</strong>

              <p className="social-muted">
                Pagó {b.pagado} · Le corresponde {b.corresponde}
              </p>
            </div>

            <strong className={claseBalance}>
              {b.balance} {detalle.moneda}
            </strong>
          </div>
        );
      })}
    </section>
  );
}