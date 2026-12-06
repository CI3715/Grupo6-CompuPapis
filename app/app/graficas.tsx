"use client";

import {
  etiquetaMes,
  indicesEtiquetas,
  posicionX,
  puntosLinea,
  segmentosBarras,
  trazoLinea,
} from "@/lib/graficas";

export interface ItemBarra {
  id: string;
  etiqueta: string;
  valor: string | null; // null = falta una tasa
  detalle?: string;
  limite?: string | null; // presupuesto: se dibuja como marca vertical
  insignia?: { texto: string; clase: string };
  hijos?: React.ReactNode; // contenido desplegable (subcategorías)
}

export function GraficaBarras({
  titulo,
  items,
  formatear,
}: {
  titulo: string;
  items: ItemBarra[];
  formatear: (valor: string) => string;
}) {
  // Valores y límites comparten escala, para que la marca del presupuesto sea comparable.
  const escala = segmentosBarras([
    ...items.map((i) => i.valor),
    ...items.map((i) => i.limite ?? null),
  ]);
  const segmentos = escala.slice(0, items.length);
  const limites = escala.slice(items.length);

  return (
    <ul className="grafica-barras" aria-label={titulo}>
      {items.map((item, i) => {
        const s = segmentos[i];
        const l = limites[i];
        const negativo = item.valor?.startsWith("-") ?? false;
        return (
          <li key={item.id} className="grafica-barra-fila">
            <div className="grafica-barra-cabecera">
              <span className="grafica-barra-etiqueta">
                {item.etiqueta}
                {item.insignia && (
                  <span className={`${item.insignia.clase} grafica-insignia`}>
                    {item.insignia.texto}
                  </span>
                )}
              </span>
              <span className="grafica-barra-valor">
                {item.valor === null ? "Falta tasa" : formatear(item.valor)}
              </span>
            </div>
            <svg
              className="grafica-barra-pista"
              viewBox="0 0 100 10"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              {s && s.ancho > 0 && (
                <rect
                  x={s.inicio * 100}
                  y="0"
                  width={s.ancho * 100}
                  height="10"
                  className={negativo ? "grafica-relleno-negativo" : "grafica-relleno"}
                />
              )}
              {l && (
                <rect
                  x={Math.min((l.inicio + l.ancho) * 100, 99.4)}
                  y="0"
                  width="0.6"
                  height="10"
                  className="grafica-limite"
                />
              )}
            </svg>
            {item.detalle && <span className="field-hint">{item.detalle}</span>}
            {item.hijos}
          </li>
        );
      })}
    </ul>
  );
}

const ANCHO = 600;
const ALTO = 200;
const MARGEN = 16;

export function GraficaLinea({
  titulo,
  meses,
  formatear,
}: {
  titulo: string;
  meses: { mes: string; valor: string | null }[];
  formatear: (valor: string) => string;
}) {
  const puntos = puntosLinea(
    meses.map((m) => m.valor),
    ANCHO,
    ALTO,
    MARGEN,
  );
  const trazo = trazoLinea(puntos);
  const etiquetas = indicesEtiquetas(meses.length);

  return (
    <figure className="grafica-linea">
      <svg
        viewBox={`0 0 ${ANCHO} ${ALTO}`}
        role="img"
        aria-label={titulo}
        className="grafica-linea-svg"
      >
        <line
          x1={MARGEN}
          x2={ANCHO - MARGEN}
          y1={ALTO - MARGEN}
          y2={ALTO - MARGEN}
          className="grafica-eje"
        />
        {trazo && <path d={trazo} className="grafica-trazo" />}
        {puntos.map((p, i) => {
          const valor = meses[i].valor;
          return p && valor !== null ? (
            <circle key={meses[i].mes} cx={p.x} cy={p.y} r="6" className="grafica-punto">
              <title>{`${etiquetaMes(meses[i].mes)}: ${formatear(valor)}`}</title>
            </circle>
          ) : null;
        })}
      </svg>
      <div className="grafica-meses" aria-hidden="true">
        {etiquetas.map((i) => {
          const borde =
            i === 0 ? " grafica-mes-inicio" : i === meses.length - 1 ? " grafica-mes-fin" : "";
          return (
            <span
              key={meses[i].mes}
              className={`grafica-mes${borde}`}
              style={{
                left: `${(posicionX(i, meses.length, ANCHO, MARGEN) / ANCHO) * 100}%`,
              }}
            >
              {etiquetaMes(meses[i].mes)}
            </span>
          );
        })}
      </div>
    </figure>
  );
}