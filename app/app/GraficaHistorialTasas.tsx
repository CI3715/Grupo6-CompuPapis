"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import type { ErrorDominio, Tasa } from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

interface PuntoTasa {
  tasa: Tasa;
  dias: number;
  altura: string;
}

interface DatosGrafica {
  origen: string;
  destino: string;
  minimo: string | null;
  maximo: string | null;
  dias: number;
  puntos: PuntoTasa[];
}

interface Props {
  grupos: Record<string, Tasa[]>;
}

function DibujarGrafica({ datos }: { datos: DatosGrafica }) {
  const n = datos.puntos.length;

  if (n === 0) {
    return <p>No hay tasas entre esas fechas.</p>;
  }

  let linea = "";
  const circulos = [];
  const filas = [];

  // Recorremos las tasas que vamos a mostrar
  for (let i = 0; i < n; i++) {
    const p = datos.puntos[i];
    const t = p.tasa;

    let x = 160;

    // Calculamos donde va el punto en la grafica
    if (datos.dias > 0) {
      x = 20 + (280 * p.dias) / datos.dias;
    }

    const y = 140 - 120 * Number(p.altura);

    linea = linea + x + "," + y + " ";

    circulos.push(
      <circle key={t.id} cx={x} cy={y} r={3} fill="var(--brand-primary)">
        <title>
          {formatearFecha(t.fecha)} - {t.valor} {t.destino} - {t.fuente}
        </title>
      </circle>,
    );

    // Armamos tambien las filas de la tabla
    filas.push(
      <tr key={t.id}>
        <td>{formatearFecha(t.fecha)}</td>
        <td>{t.valor}</td>
        <td>{t.fuente}</td>
      </tr>,
    );
  }

  const primera = datos.puntos[0].tasa.fecha;
  const ultima = datos.puntos[n - 1].tasa.fecha;

  return (
    <div className="form-divider">
      <h3>
        {datos.origen} → {datos.destino}
      </h3>

      <p>
        {formatearFecha(primera)} - {formatearFecha(ultima)}
      </p>

      <p>
        Mayor: {datos.maximo} {datos.destino}
      </p>

      <svg
        viewBox="0 0 320 160"
        width="100%"
        role="img"
        aria-label="Historial de tasas"
      >
        {/* Ponemos las lineas de referencia */}
        <line
          x1={20}
          y1={20}
          x2={300}
          y2={20}
          stroke="currentColor"
          strokeOpacity={0.2}
        />

        <line
          x1={20}
          y1={80}
          x2={300}
          y2={80}
          stroke="currentColor"
          strokeOpacity={0.2}
        />

        <line
          x1={20}
          y1={140}
          x2={300}
          y2={140}
          stroke="currentColor"
          strokeOpacity={0.2}
        />

        {n > 1 && (
          <polyline
            points={linea}
            fill="none"
            stroke="var(--brand-primary)"
            strokeWidth="2"
          />
        )}

        {circulos}
      </svg>

      <p>
        Menor: {datos.minimo} {datos.destino}
      </p>

      <p>Las tasas del mismo día aparecen en la misma posición horizontal.</p>

      <h3>Valores registrados</h3>

      <div style={{ overflowX: "auto" }}>
        <table style={{ width: "100%", textAlign: "left" }}>
          <thead>
            <tr>
              <th>Fecha</th>
              <th>Valor ({datos.destino})</th>
              <th>Fuente</th>
            </tr>
          </thead>

          <tbody>{filas}</tbody>
        </table>
      </div>
    </div>
  );
}

export default function GraficaHistorialTasas({ grupos }: Props) {
  const [datos, setDatos] = useState<DatosGrafica | null>(null);
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [ocupado, setOcupado] = useState(false);

  async function consultar(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();

    if (ocupado) {
      return;
    }

    // Leemos lo que eligio el usuario
    const campos = new FormData(e.currentTarget);

    const par = String(campos.get("par") ?? "");
    const desde = String(campos.get("desde") ?? "");
    const hasta = String(campos.get("hasta") ?? "");

    const tasas = grupos[par];

    if (!tasas || tasas.length === 0) {
      return;
    }

    setOcupado(true);
    setError(null);
    setDatos(null);

    try {
      // Buscamos las tasas de las monedas que se eligieron
      const resp = await invoke<DatosGrafica>("consultar_grafica_tasas", {
        origen: tasas[0].origen,
        destino: tasas[0].destino,
        desde: desde || null,
        hasta: hasta || null,
      });

      setDatos(resp);
    } catch (err: unknown) {
      setError(normalizarError(err));
    } finally {
      setOcupado(false);
    }
  }

  return (
    <section className="form-card">
      <h2 className="form-title">Evolución de las tasas</h2>

      <form onSubmit={consultar}>
        <fieldset
          disabled={ocupado}
          style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}
        >
          <div className="form-group">
            <label className="form-label" htmlFor="grafica-tasa-par">
              Par de monedas
            </label>
            <select
              id="grafica-tasa-par"
              name="par"
              className="form-control"
              required
            >
              {Object.keys(grupos).map((par) => (
                <option key={par} value={par}>
                  {par}
                </option>
              ))}
            </select>
          </div>

          <div className="form-row">
            <div>
              <label className="form-label" htmlFor="grafica-tasa-desde">
                Desde
              </label>
              <input
                id="grafica-tasa-desde"
                name="desde"
                type="date"
                className="form-control"
              />
            </div>

            <div>
              <label className="form-label" htmlFor="grafica-tasa-hasta">
                Hasta
              </label>
              <input
                id="grafica-tasa-hasta"
                name="hasta"
                type="date"
                className="form-control"
              />
            </div>
          </div>

          <p className="field-hint">
            Deja las fechas vacías si quieres ver todas las tasas del par.
          </p>

          <div className="form-actions form-actions-spaced">
            <button className="btn btn-primary" type="submit">
              {ocupado ? "Cargando..." : "Ver gráfica"}
            </button>
          </div>
        </fieldset>
      </form>

      {error && (
        <div className="error-alert" role="alert">
          {error.mensaje}
        </div>
      )}

      {datos && <DibujarGrafica datos={datos} />}
    </section>
  );
}
