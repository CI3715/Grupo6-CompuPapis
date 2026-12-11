"use client";

import {
  centroBanda,
  etiquetaMes,
  geometriaAgrupada,
  indicesEtiquetas,
  posicionX,
  puntosLinea,
  segmentosBarras,
  trazoLinea,
} from "@/lib/graficas";

import type { TasaFaltante } from "@/lib/tipos";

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

// Marca de un mes que no se dibuja porque falta una tasa.
function MarcaFaltante({
  x,
  mes,
  tasa,
}: {
  x: number;
  mes: string;
  tasa: TasaFaltante | null;
}) {
  const texto = tasa
    ? `${etiquetaMes(mes)}: falta la tasa de ${tasa.origen} a ${tasa.destino}`
    : `${etiquetaMes(mes)}: falta una tasa`;
  return (
    <g>
      <title>{texto}</title>
      <line
        x1={x}
        x2={x}
        y1={MARGEN}
        y2={ALTO - MARGEN}
        className="grafica-faltante-linea"
      />
      <circle cx={x} cy={ALTO - MARGEN} r="5" className="grafica-faltante-punto" />
    </g>
  );
}

export function GraficaLinea({
  titulo,
  meses,
  formatear,
}: {
  titulo: string;
  meses: { mes: string; valor: string | null; tasaFaltante?: TasaFaltante | null }[];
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
  const hayFaltantes = meses.some((m) => m.valor === null);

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
        {meses.map((m, i) =>
          m.valor === null ? (
            <MarcaFaltante
              key={`faltante-${m.mes}`}
              x={posicionX(i, meses.length, ANCHO, MARGEN)}
              mes={m.mes}
              tasa={m.tasaFaltante ?? null}
            />
          ) : null,
        )}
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
      {hayFaltantes && (
        <p className="field-hint grafica-nota-faltante">
          <i className="grafica-muestra grafica-muestra-faltante" aria-hidden="true" />
          Línea punteada: mes sin tasa de cambio, no se dibuja.
        </p>
      )}
    </figure>
  );
}

export function GraficaAgrupada({
  titulo,
  meses,
  formatear,
}: {
  titulo: string;
  meses: {
    mes: string;
    ingresos: string | null;
    gastos: string | null;
    neto: string | null;
    tasaFaltante?: TasaFaltante | null;
  }[];
  formatear: (valor: string) => string;
}) {
  const geo = geometriaAgrupada(meses, ANCHO, ALTO, MARGEN);
  const banda = (ANCHO - 2 * MARGEN) / Math.max(meses.length, 1);
  const anchoBarra = Math.min(banda * 0.36, 28);
  const trazo = trazoLinea(geo.meses.map((m) => m.neto));
  const etiquetas = indicesEtiquetas(meses.length);
  const texto = (v: string | null) => (v === null ? "falta tasa" : formatear(v));
  const hayFaltantes = meses.some((m) => m.neto === null);

  return (
    <figure className="grafica-linea">
      <div className="grafica-leyenda" aria-hidden="true">
        <span>
          <i className="grafica-muestra grafica-muestra-ingreso" />
          Ingresos
        </span>
        <span>
          <i className="grafica-muestra grafica-muestra-gasto" />
          Gastos
        </span>
        <span>
          <i className="grafica-muestra grafica-muestra-neto" />
          Neto
        </span>
        {hayFaltantes && (
          <span>
            <i className="grafica-muestra grafica-muestra-faltante" />
            Mes sin tasa
          </span>
        )}
      </div>
      <svg
        viewBox={`0 0 ${ANCHO} ${ALTO}`}
        role="img"
        aria-label={titulo}
        className="grafica-linea-svg"
      >
        <line
          x1={MARGEN}
          x2={ANCHO - MARGEN}
          y1={geo.cero}
          y2={geo.cero}
          className="grafica-eje"
        />
        {geo.meses.map((m, i) =>
          meses[i].neto === null ? (
            <MarcaFaltante
              key={`faltante-${meses[i].mes}`}
              x={m.centro}
              mes={meses[i].mes}
              tasa={meses[i].tasaFaltante ?? null}
            />
          ) : null,
        )}
        {geo.meses.map((m, i) => {
          const datos = meses[i];
          const mes = etiquetaMes(datos.mes);
          return (
            <g key={datos.mes}>
              {m.ingresos && (
                <rect
                  x={m.centro - anchoBarra - 1}
                  y={m.ingresos.y}
                  width={anchoBarra}
                  height={m.ingresos.alto}
                  className="grafica-barra-ingreso"
                >
                  <title>{`${mes} · Ingresos: ${texto(datos.ingresos)}`}</title>
                </rect>
              )}
              {m.gastos && (
                <rect
                  x={m.centro + 1}
                  y={m.gastos.y}
                  width={anchoBarra}
                  height={m.gastos.alto}
                  className="grafica-barra-gasto"
                >
                  <title>{`${mes} · Gastos: ${texto(datos.gastos)}`}</title>
                </rect>
              )}
            </g>
          );
        })}
        {trazo && <path d={trazo} className="grafica-trazo" />}
        {geo.meses.map((m, i) =>
          m.neto ? (
            <circle
              key={meses[i].mes}
              cx={m.neto.x}
              cy={m.neto.y}
              r="6"
              className="grafica-punto"
            >
              <title>{`${etiquetaMes(meses[i].mes)} · Neto: ${texto(meses[i].neto)}`}</title>
            </circle>
          ) : null,
        )}
      </svg>
      <div className="grafica-meses" aria-hidden="true">
        {etiquetas.map((i) => (
          <span
            key={meses[i].mes}
            className="grafica-mes"
            style={{
              left: `${(centroBanda(i, meses.length, ANCHO, MARGEN) / ANCHO) * 100}%`,
            }}
          >
            {etiquetaMes(meses[i].mes)}
          </span>
        ))}
      </div>
    </figure>
  );
}

export interface FilaTabla {
  id: string;
  celdas: string[]; // la primera es el encabezado de la fila
  secundaria?: boolean; // p. ej. una subcategoría
}

export function TablaValores({
  titulo,
  columnas,
  filas,
}: {
  titulo: string;
  columnas: string[];
  filas: FilaTabla[];
}) {
  if (filas.length === 0) return null;
  return (
    <details className="grafica-desglose tabla-valores-contenedor">
      <summary>Ver valores exactos</summary>
      <table className="tabla-valores">
        <caption className="solo-lectores">{titulo}</caption>
        <thead>
          <tr>
            {columnas.map((c) => (
              <th key={c} scope="col">
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {filas.map((f) => (
            <tr key={f.id} className={f.secundaria ? "tabla-fila-secundaria" : undefined}>
              {f.celdas.map((celda, i) =>
                i === 0 ? (
                  <th key={columnas[i]} scope="row" data-etiqueta={columnas[i]}>
                    {celda}
                  </th>
                ) : (
                  <td key={columnas[i]} data-etiqueta={columnas[i]}>
                    {celda}
                  </td>
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}