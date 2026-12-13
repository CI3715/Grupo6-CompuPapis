"use client";

import { useId, useState } from "react";

import {
  centroBanda,
  etiquetaMes,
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
                  className={
                    negativo ? "grafica-relleno-negativo" : "grafica-relleno"
                  }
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

const ANCHO = 640;
const ALTO_LINEA = 224;
const ALTO_FLUJO = 256;
const MARGEN = 20;

function estiloTooltipHorizontal(pctX: number): React.CSSProperties {
  if (pctX < 22) {
    return { left: `${Math.max(pctX, 2)}%`, transform: "translateX(0)" };
  }
  if (pctX > 78) {
    return { left: `${Math.min(pctX, 98)}%`, transform: "translateX(-100%)" };
  }
  return { left: `${pctX}%`, transform: "translateX(-50%)" };
}

// Marca de un mes que no se dibuja porque falta una tasa.
function MarcaFaltante({
  x,
  alto,
  mes,
  tasa,
}: {
  x: number;
  alto: number;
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
        y2={alto - MARGEN}
        className="grafica-faltante-linea"
      />
      <circle
        cx={x}
        cy={alto - MARGEN}
        r="4.5"
        className="grafica-faltante-punto"
      />
    </g>
  );
}

function construirAreasLinea(
  puntos: ({ x: number; y: number } | null)[],
  baseY: number,
): string[] {
  const areas: string[] = [];
  let segmento: { x: number; y: number }[] = [];

  const cerrarSegmento = () => {
    if (segmento.length >= 2) {
      const primero = segmento[0];
      const ultimo = segmento[segmento.length - 1];
      const linea = segmento
        .map(
          (p, idx) =>
            `${idx === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`,
        )
        .join(" ");
      areas.push(
        `${linea} L${ultimo.x.toFixed(1)},${baseY.toFixed(1)} L${primero.x.toFixed(1)},${baseY.toFixed(1)} Z`,
      );
    }
    segmento = [];
  };

  for (const p of puntos) {
    if (p) {
      segmento.push(p);
    } else {
      cerrarSegmento();
    }
  }
  cerrarSegmento();
  return areas;
}

export function GraficaLinea({
  titulo,
  meses,
  formatear,
}: {
  titulo: string;
  meses: {
    mes: string;
    valor: string | null;
    tasaFaltante?: TasaFaltante | null;
  }[];
  formatear: (valor: string) => string;
}) {
  const gradId = useId().replace(/:/g, "");
  const [activo, setActivo] = useState<number | null>(null);

  const puntos = puntosLinea(
    meses.map((m) => m.valor),
    ANCHO,
    ALTO_LINEA,
    MARGEN,
  );
  const trazo = trazoLinea(puntos);
  const baseY = ALTO_LINEA - MARGEN;
  const areas = construirAreasLinea(puntos, baseY);
  const etiquetas = indicesEtiquetas(meses.length);
  const hayFaltantes = meses.some((m) => m.valor === null);

  const guiasY = [0, 0.33, 0.66, 1].map(
    (t) => MARGEN + t * (ALTO_LINEA - 2 * MARGEN),
  );

  const anchoHit =
    meses.length > 1
      ? (ANCHO - 2 * MARGEN) / (meses.length - 1)
      : ANCHO - 2 * MARGEN;

  const mesActivo = activo !== null ? meses[activo] : null;
  const puntoActivo = activo !== null ? puntos[activo] : null;
  const xActivo =
    activo !== null ? posicionX(activo, meses.length, ANCHO, MARGEN) : null;

  // Variación respecto al mes anterior válido (solo para indicador visual en tooltip)
  const variacionActiva = (() => {
    if (activo === null || !mesActivo || mesActivo.valor === null) return null;
    for (let j = activo - 1; j >= 0; j -= 1) {
      const prevVal = meses[j].valor;
      if (prevVal !== null) {
        const actualNum = Number(mesActivo.valor);
        const prevNum = Number(prevVal);
        if (Number.isFinite(actualNum) && Number.isFinite(prevNum)) {
          const diff = actualNum - prevNum;
          return {
            diff,
            texto: `${diff > 0 ? "+" : diff < 0 ? "-" : ""}${formatear(Math.abs(diff).toFixed(2))}`,
            positivo: diff > 0,
            negativo: diff < 0,
          };
        }
        break;
      }
    }
    return null;
  })();

  return (
    <figure className="grafica-linea" onMouseLeave={() => setActivo(null)}>
      <div className="grafica-lienzo">
        {mesActivo && xActivo !== null && (
          <div
            className="grafica-tooltip"
            style={estiloTooltipHorizontal((xActivo / ANCHO) * 100)}
            role="status"
            aria-live="polite"
          >
            <span className="grafica-tooltip-mes">
              {etiquetaMes(mesActivo.mes)}
            </span>
            {mesActivo.valor !== null ? (
              <>
                <strong className="grafica-tooltip-valor">
                  {formatear(mesActivo.valor)}
                </strong>
                {variacionActiva && (
                  <span
                    className={`grafica-tooltip-delta ${
                      variacionActiva.positivo
                        ? "grafica-tooltip-delta-pos"
                        : variacionActiva.negativo
                          ? "grafica-tooltip-delta-neg"
                          : ""
                    }`}
                  >
                    {variacionActiva.positivo
                      ? "▲ "
                      : variacionActiva.negativo
                        ? "▼ "
                        : "• "}
                    {variacionActiva.texto} vs mes anterior
                  </span>
                )}
              </>
            ) : (
              <span className="grafica-tooltip-alerta">
                Falta tasa de cambio
              </span>
            )}
          </div>
        )}

        <svg
          viewBox={`0 0 ${ANCHO} ${ALTO_LINEA}`}
          role="img"
          aria-label={titulo}
          className="grafica-linea-svg"
        >
          <defs>
            <linearGradient id={`area-${gradId}`} x1="0" y1="0" x2="0" y2="1">
              <stop
                offset="0%"
                stopColor="var(--brand-primary)"
                stopOpacity="0.22"
              />
              <stop
                offset="100%"
                stopColor="var(--brand-primary)"
                stopOpacity="0.01"
              />
            </linearGradient>
          </defs>

          {guiasY.map((y, idx) => (
            <line
              key={idx}
              x1={MARGEN}
              x2={ANCHO - MARGEN}
              y1={y}
              y2={y}
              className={
                idx === guiasY.length - 1 ? "grafica-eje" : "grafica-guia"
              }
            />
          ))}

          {areas.map((d, idx) => (
            <path key={idx} d={d} fill={`url(#area-${gradId})`} />
          ))}

          {meses.map((m, i) =>
            m.valor === null ? (
              <MarcaFaltante
                key={`faltante-${m.mes}`}
                x={posicionX(i, meses.length, ANCHO, MARGEN)}
                alto={ALTO_LINEA}
                mes={m.mes}
                tasa={m.tasaFaltante ?? null}
              />
            ) : null,
          )}

          {xActivo !== null && (
            <line
              x1={xActivo}
              x2={xActivo}
              y1={MARGEN}
              y2={baseY}
              className="grafica-crosshair"
            />
          )}

          {trazo && <path d={trazo} className="grafica-trazo" />}

          {puntos.map((p, i) => {
            const valor = meses[i].valor;
            if (!p || valor === null) return null;
            const esActivo = activo === i;
            return (
              <g key={meses[i].mes}>
                {esActivo && (
                  <circle
                    cx={p.x}
                    cy={p.y}
                    r="10"
                    className="grafica-punto-halo"
                  />
                )}
                <circle
                  cx={p.x}
                  cy={p.y}
                  r={esActivo ? "5.5" : "4"}
                  className={
                    esActivo
                      ? "grafica-punto grafica-punto-activo"
                      : "grafica-punto"
                  }
                >
                  <title>{`${etiquetaMes(meses[i].mes)}: ${formatear(valor)}`}</title>
                </circle>
              </g>
            );
          })}

          {meses.map((m, i) => {
            const xCentro = posicionX(i, meses.length, ANCHO, MARGEN);
            const xInicio = Math.max(0, xCentro - anchoHit / 2);
            const xFin = Math.min(ANCHO, xCentro + anchoHit / 2);
            return (
              <rect
                key={`hit-${m.mes}`}
                x={xInicio}
                y={0}
                width={Math.max(xFin - xInicio, 12)}
                height={ALTO_LINEA}
                className="grafica-hit"
                onMouseEnter={() => setActivo(i)}
                onClick={() => setActivo((prev) => (prev === i ? null : i))}
              />
            );
          })}

          {puntoActivo && activo !== null && (
            <circle
              cx={puntoActivo.x}
              cy={puntoActivo.y}
              r="5.5"
              className="grafica-punto grafica-punto-activo"
              pointerEvents="none"
            />
          )}
        </svg>
      </div>

      <div className="grafica-meses" aria-hidden="true">
        {etiquetas.map((i) => {
          const borde =
            i === 0
              ? " grafica-mes-inicio"
              : i === meses.length - 1
                ? " grafica-mes-fin"
                : "";
          return (
            <span
              key={meses[i].mes}
              className={`grafica-mes${borde}${activo === i ? " grafica-mes-activo" : ""}`}
              style={{
                left: `${(posicionX(i, meses.length, ANCHO, MARGEN) / ANCHO) * 100}%`,
              }}
            >
              {etiquetaMes(meses[i].mes)}
            </span>
          );
        })}
      </div>

      <p className="field-hint grafica-pista-hover">
        Pasa el cursor o toca un mes para ver el saldo exacto y su variación.
      </p>

      {hayFaltantes && (
        <p className="field-hint grafica-nota-faltante">
          <i
            className="grafica-muestra grafica-muestra-faltante"
            aria-hidden="true"
          />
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
  const [activo, setActivo] = useState<number | null>(null);

  const banda = (ANCHO - 2 * MARGEN) / Math.max(meses.length, 1);
  const anchoCol = Math.min(banda * 0.52, 34);
  const utilH = ALTO_FLUJO - 2 * MARGEN;

  // Escala bancaria divergente desde 0: Ingresos suben (+), Gastos bajan (-), Neto cruza el mismo eje 0.
  let maxArriba = 0;
  let maxAbajo = 0;
  for (const m of meses) {
    const ing = m.ingresos !== null ? Math.max(0, Number(m.ingresos) || 0) : 0;
    const gas = m.gastos !== null ? Math.max(0, Number(m.gastos) || 0) : 0;
    const net = m.neto !== null ? Number(m.neto) || 0 : 0;
    maxArriba = Math.max(maxArriba, ing, net > 0 ? net : 0);
    maxAbajo = Math.max(maxAbajo, gas, net < 0 ? Math.abs(net) : 0);
  }

  const tieneAmbos = maxArriba > 0 && maxAbajo > 0;
  const paddingMin = Math.max(maxArriba, maxAbajo) * 0.14;
  const arribaEfectivo =
    maxArriba === 0 && maxAbajo === 0
      ? 1
      : tieneAmbos
        ? maxArriba
        : Math.max(maxArriba, paddingMin);
  const abajoEfectivo =
    maxArriba === 0 && maxAbajo === 0
      ? 1
      : tieneAmbos
        ? maxAbajo
        : Math.max(maxAbajo, paddingMin);

  const spanTotal = arribaEfectivo + abajoEfectivo;
  const ceroY = MARGEN + (arribaEfectivo / spanTotal) * utilH;
  const escalaPx = utilH / spanTotal;

  const puntosMes = meses.map((m, i) => {
    const centro = centroBanda(i, meses.length, ANCHO, MARGEN);
    const ingNum =
      m.ingresos !== null ? Math.max(0, Number(m.ingresos) || 0) : null;
    const gasNum =
      m.gastos !== null ? Math.max(0, Number(m.gastos) || 0) : null;
    const netNum = m.neto !== null ? Number(m.neto) : null;

    const barraIngreso =
      ingNum !== null && ingNum > 0
        ? {
            y: ceroY - ingNum * escalaPx,
            alto: Math.max(ingNum * escalaPx, 2),
          }
        : null;

    const barraGasto =
      gasNum !== null && gasNum > 0
        ? {
            y: ceroY,
            alto: Math.max(gasNum * escalaPx, 2),
          }
        : null;

    const puntoNeto =
      netNum !== null && Number.isFinite(netNum)
        ? { x: centro, y: ceroY - netNum * escalaPx }
        : null;

    return { centro, barraIngreso, barraGasto, puntoNeto };
  });

  const trazo = trazoLinea(puntosMes.map((p) => p.puntoNeto));
  const etiquetas = indicesEtiquetas(meses.length);
  const texto = (v: string | null) =>
    v === null ? "Falta tasa" : formatear(v);
  const hayFaltantes = meses.some((m) => m.neto === null);

  const guiasY = [
    MARGEN,
    MARGEN + (ceroY - MARGEN) * 0.5,
    ceroY + (ALTO_FLUJO - MARGEN - ceroY) * 0.5,
    ALTO_FLUJO - MARGEN,
  ];

  const mesActivo = activo !== null ? meses[activo] : null;
  const puntoMesActivo = activo !== null ? puntosMes[activo] : null;
  const netoActivoNegativo = mesActivo?.neto?.startsWith("-") ?? false;

  return (
    <figure className="grafica-linea" onMouseLeave={() => setActivo(null)}>
      <div className="grafica-leyenda" aria-hidden="true">
        <span>
          <i className="grafica-muestra grafica-muestra-ingreso" />
          Ingresos (arriba)
        </span>
        <span>
          <i className="grafica-muestra grafica-muestra-gasto" />
          Gastos (abajo)
        </span>
        <span>
          <i className="grafica-muestra grafica-muestra-neto" />
          Flujo neto
        </span>
        {hayFaltantes && (
          <span>
            <i className="grafica-muestra grafica-muestra-faltante" />
            Mes sin tasa
          </span>
        )}
      </div>

      <div className="grafica-lienzo">
        {mesActivo && puntoMesActivo && (
          <div
            className="grafica-tooltip grafica-tooltip-flujo"
            style={estiloTooltipHorizontal(
              (puntoMesActivo.centro / ANCHO) * 100,
            )}
            role="status"
            aria-live="polite"
          >
            <span className="grafica-tooltip-mes">
              {etiquetaMes(mesActivo.mes)}
            </span>
            {mesActivo.neto !== null ? (
              <div className="grafica-tooltip-filas">
                <div className="grafica-tooltip-fila">
                  <span className="grafica-tooltip-lbl">
                    <i className="grafica-dot grafica-dot-ingreso" />
                    Ingresos
                  </span>
                  <strong className="grafica-tooltip-num-ingreso">
                    {texto(mesActivo.ingresos)}
                  </strong>
                </div>
                <div className="grafica-tooltip-fila">
                  <span className="grafica-tooltip-lbl">
                    <i className="grafica-dot grafica-dot-gasto" />
                    Gastos
                  </span>
                  <strong className="grafica-tooltip-num-gasto">
                    {texto(mesActivo.gastos)}
                  </strong>
                </div>
                <div className="grafica-tooltip-fila grafica-tooltip-fila-neto">
                  <span className="grafica-tooltip-lbl">
                    <i className="grafica-dot grafica-dot-neto" />
                    Flujo neto
                  </span>
                  <strong
                    className={
                      netoActivoNegativo
                        ? "grafica-tooltip-num-gasto"
                        : "grafica-tooltip-num-neto"
                    }
                  >
                    {texto(mesActivo.neto)}
                  </strong>
                </div>
              </div>
            ) : (
              <span className="grafica-tooltip-alerta">
                Falta tasa de cambio
              </span>
            )}
          </div>
        )}

        <svg
          viewBox={`0 0 ${ANCHO} ${ALTO_FLUJO}`}
          role="img"
          aria-label={titulo}
          className="grafica-linea-svg"
        >
          {guiasY.map((y, idx) => (
            <line
              key={idx}
              x1={MARGEN}
              x2={ANCHO - MARGEN}
              y1={y}
              y2={y}
              className="grafica-guia"
            />
          ))}

          {activo !== null && puntoMesActivo && (
            <rect
              x={puntoMesActivo.centro - banda * 0.44}
              y={MARGEN}
              width={banda * 0.88}
              height={ALTO_FLUJO - 2 * MARGEN}
              rx="8"
              className="grafica-columna-activa"
            />
          )}

          <line
            x1={MARGEN}
            x2={ANCHO - MARGEN}
            y1={ceroY}
            y2={ceroY}
            className="grafica-eje-cero"
          />
          <text
            x={MARGEN - 4}
            y={ceroY + 3.5}
            textAnchor="end"
            className="grafica-cero-etiqueta"
          >
            0
          </text>

          {puntosMes.map((p, i) =>
            meses[i].neto === null ? (
              <MarcaFaltante
                key={`faltante-${meses[i].mes}`}
                x={p.centro}
                alto={ALTO_FLUJO}
                mes={meses[i].mes}
                tasa={meses[i].tasaFaltante ?? null}
              />
            ) : null,
          )}

          {puntosMes.map((p, i) => {
            const datos = meses[i];
            const mes = etiquetaMes(datos.mes);
            const atenuada = activo !== null && activo !== i;
            return (
              <g
                key={datos.mes}
                className={
                  atenuada ? "grafica-grupo-atenuado" : "grafica-grupo-normal"
                }
              >
                {p.barraIngreso && (
                  <rect
                    x={p.centro - anchoCol / 2}
                    y={p.barraIngreso.y}
                    width={anchoCol}
                    height={p.barraIngreso.alto}
                    rx="5"
                    className="grafica-barra-ingreso"
                  >
                    <title>{`${mes} · Ingresos: ${texto(datos.ingresos)}`}</title>
                  </rect>
                )}
                {p.barraGasto && (
                  <rect
                    x={p.centro - anchoCol / 2}
                    y={p.barraGasto.y}
                    width={anchoCol}
                    height={p.barraGasto.alto}
                    rx="5"
                    className="grafica-barra-gasto"
                  >
                    <title>{`${mes} · Gastos: ${texto(datos.gastos)}`}</title>
                  </rect>
                )}
              </g>
            );
          })}

          {trazo && <path d={trazo} className="grafica-trazo" />}

          {puntosMes.map((p, i) => {
            if (!p.puntoNeto) return null;
            const esActivo = activo === i;
            return (
              <g key={`neto-${meses[i].mes}`}>
                {esActivo && (
                  <circle
                    cx={p.puntoNeto.x}
                    cy={p.puntoNeto.y}
                    r="10"
                    className="grafica-punto-halo"
                  />
                )}
                <circle
                  cx={p.puntoNeto.x}
                  cy={p.puntoNeto.y}
                  r={esActivo ? "5.5" : "4"}
                  className={
                    esActivo
                      ? "grafica-punto grafica-punto-activo"
                      : "grafica-punto"
                  }
                >
                  <title>{`${etiquetaMes(meses[i].mes)} · Flujo neto: ${texto(meses[i].neto)}`}</title>
                </circle>
              </g>
            );
          })}

          {puntosMes.map((p, i) => (
            <rect
              key={`hit-${meses[i].mes}`}
              x={p.centro - banda / 2}
              y={0}
              width={banda}
              height={ALTO_FLUJO}
              className="grafica-hit"
              onMouseEnter={() => setActivo(i)}
              onClick={() => setActivo((prev) => (prev === i ? null : i))}
            />
          ))}
        </svg>
      </div>

      <div className="grafica-meses" aria-hidden="true">
        {etiquetas.map((i) => (
          <span
            key={meses[i].mes}
            className={`grafica-mes${activo === i ? " grafica-mes-activo" : ""}`}
            style={{
              left: `${(centroBanda(i, meses.length, ANCHO, MARGEN) / ANCHO) * 100}%`,
            }}
          >
            {etiquetaMes(meses[i].mes)}
          </span>
        ))}
      </div>

      <p className="field-hint grafica-pista-hover">
        Pasa el cursor o toca un mes para comparar ingresos, gastos y flujo
        neto.
      </p>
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
            <tr
              key={f.id}
              className={f.secundaria ? "tabla-fila-secundaria" : undefined}
            >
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
