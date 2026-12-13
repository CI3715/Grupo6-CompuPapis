"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Cuenta } from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  formatearFecha,
  normalizarError,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";
import { formatearMontoLocal } from "@/lib/money";

interface Fila {
  nombre: string;
  moneda: string;
  primero: string | null;
  segundo: string | null;
  diferencia: string | null;
  porcentaje: string | null;
}

interface Periodo {
  desde: string;
  hasta: string;
  dias: number;
  meses: number;
  movimientos: number;
  cuentas: number;
  faltantes: {
    origen: string;
    destino: string;
    fecha: string;
  }[];
}

interface Barra {
  nombre: string;
  primero: string;
  segundo: string;
  ancho1: string;
  ancho2: string;
}

interface Comparacion {
  moneda_base: string;
  periodo1: Periodo;
  periodo2: Periodo;
  resumen: Fila[];
  promedios: Fila[];
  por_moneda: Fila[];
  categorias: Fila[];
  barras: Barra[];
}

function monto(valor: string | null, moneda: string) {
  if (valor === null) {
    return "No disponible";
  }

  return formatearMontoLocal(valor, moneda);
}

function Tabla({ filas }: { filas: Fila[] }) {
  if (filas.length === 0) {
    return <p>No hay datos para comparar.</p>;
  }

  const datos = [];

  // Armamos la tabla con los datos de los 2 periodos
  for (let i = 0; i < filas.length; i++) {
    const f = filas[i];
    let porc = "No disponible";

    if (f.porcentaje !== null) {
      porc = f.porcentaje.replace(".", ",") + " %";
    }

    datos.push(
      <tr key={i}>
        <td>{f.nombre}</td>
        <td>{monto(f.primero, f.moneda)}</td>
        <td>{monto(f.segundo, f.moneda)}</td>
        <td>{monto(f.diferencia, f.moneda)}</td>
        <td>{porc}</td>
      </tr>,
    );
  }

  return (
    <div style={{ overflowX: "auto" }}>
      <table style={{ width: "100%", textAlign: "left" }}>
        <thead>
          <tr>
            <th>Concepto</th>
            <th>Período 1</th>
            <th>Período 2</th>
            <th>Diferencia</th>
            <th>Variación</th>
          </tr>
        </thead>

        <tbody>{datos}</tbody>
      </table>
    </div>
  );
}

function MostrarPeriodo({ p, n }: { p: Periodo; n: number }) {
  const tasas = [];

  // Vemos si faltaron tasas para este periodo
  for (const t of p.faltantes) {
    tasas.push(
      <p key={t.origen + t.destino + t.fecha}>
        {t.origen} → {t.destino} ({formatearFecha(t.fecha)})
      </p>,
    );
  }

  return (
    <div className="form-group">
      <h3>Período {n}</h3>

      <p>
        {formatearFecha(p.desde)} - {formatearFecha(p.hasta)}
      </p>
      <p>Días: {p.dias}</p>
      <p>Movimientos: {p.movimientos}</p>

      {p.movimientos === 0 && <p>No hay ingresos ni gastos.</p>}

      {p.cuentas === 0 && <p>No hay cuentas al cierre.</p>}

      {tasas.length > 0 && (
        <div className="warning-alert" role="note">
          <p>Faltan estas tasas:</p>
          {tasas}
        </div>
      )}
    </div>
  );
}

function Grafica({ datos }: { datos: Comparacion }) {
  if (datos.barras.length === 0) {
    return <p>No hay suficientes datos para mostrar la gráfica.</p>;
  }

  const barras = [];
  const moneda = datos.moneda_base;

  // Dibujamos las barras de ingresos y gastos
  for (const b of datos.barras) {
    barras.push(
      <div className="form-group" key={b.nombre}>
        <h3>{b.nombre}</h3>

        <p>Período 1: {monto(b.primero, moneda)}</p>

        <div style={{ background: "var(--bg-subtle)" }}>
          <div
            style={{
              width: b.ancho1 + "%",
              height: 18,
              background: "var(--text-muted)",
            }}
          />
        </div>

        <p>Período 2: {monto(b.segundo, moneda)}</p>

        <div style={{ background: "var(--bg-subtle)" }}>
          <div
            style={{
              width: b.ancho2 + "%",
              height: 18,
              background: "var(--brand-primary)",
            }}
          />
        </div>
      </div>,
    );
  }

  return <div>{barras}</div>;
}

export default function CompararPeriodos({ cuentas }: { cuentas: Cuenta[] }) {
  const [hoy, setHoy] = useState(obtenerFechaLocalInicial);
  const [datos, setDatos] = useState<Comparacion | null>(null);
  const [error, setError] = useState("");
  const [ocupado, setOcupado] = useState(false);

  useEffect(() => {
    let activo = true;
    invoke<string>("fecha_local_actual")
      .then((fecha) => {
        if (!activo) return;
        actualizarFechaLocalCache(fecha);
        setHoy((prev) => (prev === fecha ? prev : fecha));
      })
      .catch(() => {
        // Si no se puede consultar la fecha local, la validación del núcleo sigue activa.
      });
    return () => {
      activo = false;
    };
  }, []);

  async function consultar(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();

    if (ocupado) {
      return;
    }

    // Leemos las fechas que puso el usuario
    const campos = new FormData(e.currentTarget);

    const d1 = String(campos.get("desde1") ?? "");
    const h1 = String(campos.get("hasta1") ?? "");
    const d2 = String(campos.get("desde2") ?? "");
    const h2 = String(campos.get("hasta2") ?? "");

    const cuenta = String(campos.get("cuenta") ?? "");

    let id: string | null = null;

    if (cuenta !== "") {
      id = cuenta;
    }

    setOcupado(true);
    setDatos(null);
    setError("");

    try {
      // Mandamos los datos de los 2 periodos a Rust
      const resp = await invoke<Comparacion>("consultar_comparacion_periodos", {
        desde1: d1,
        hasta1: h1,
        desde2: d2,
        hasta2: h2,
        cuentaId: id,
      });

      setDatos(resp);
    } catch (err) {
      setError(normalizarError(err).mensaje);
    } finally {
      setOcupado(false);
    }
  }

  const opciones = [];

  // Ponemos las cuentas que puede escoger el usuario
  for (const c of cuentas) {
    opciones.push(
      <option key={c.id} value={c.id}>
        {c.nombre} ({c.moneda})
      </option>,
    );
  }

  return (
    <div className="page-view">
      <details className="form-card">
        <summary>Comparar períodos</summary>

        <form onSubmit={consultar}>
          <fieldset
            disabled={ocupado}
            style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}
          >
            <h3 className="form-section-heading">Primer período</h3>

            <div className="form-row">
              <div>
                <label className="form-label" htmlFor="comp-desde1">
                  Desde
                </label>
                <input
                  id="comp-desde1"
                  name="desde1"
                  type="date"
                  max={hoy || undefined}
                  className="form-control"
                  required
                />
              </div>

              <div>
                <label className="form-label" htmlFor="comp-hasta1">
                  Hasta
                </label>
                <input
                  id="comp-hasta1"
                  name="hasta1"
                  type="date"
                  max={hoy || undefined}
                  className="form-control"
                  required
                />
              </div>
            </div>

            <h3 className="form-section-heading">Segundo período</h3>

            <div className="form-row">
              <div>
                <label className="form-label" htmlFor="comp-desde2">
                  Desde
                </label>
                <input
                  id="comp-desde2"
                  name="desde2"
                  type="date"
                  max={hoy || undefined}
                  className="form-control"
                  required
                />
              </div>

              <div>
                <label className="form-label" htmlFor="comp-hasta2">
                  Hasta
                </label>
                <input
                  id="comp-hasta2"
                  name="hasta2"
                  type="date"
                  max={hoy || undefined}
                  className="form-control"
                  required
                />
              </div>
            </div>

            <div className="form-group">
              <label className="form-label" htmlFor="comp-cuenta">
                Cuenta
              </label>
              <select
                id="comp-cuenta"
                name="cuenta"
                className="form-control"
              >
                <option value="">Todas las cuentas</option>
                {opciones}
              </select>
            </div>

            <div className="form-actions">
              <button className="btn btn-primary" type="submit">
                {ocupado ? "Consultando..." : "Comparar"}
              </button>
            </div>
          </fieldset>
        </form>

        {error && (
          <div className="error-alert" role="alert">
            {error}
          </div>
        )}

        {/* Mostramos lo que nos devolvio Rust */}
        {datos && (
          <div className="form-divider">
            <MostrarPeriodo p={datos.periodo1} n={1} />
            <MostrarPeriodo p={datos.periodo2} n={2} />

            {datos.periodo1.dias !== datos.periodo2.dias && (
              <p>Los períodos tienen distinta duración.</p>
            )}

            <h3>Ingresos y gastos</h3>

            <Grafica datos={datos} />

            <h3>Resumen en {datos.moneda_base}</h3>

            <Tabla filas={datos.resumen} />

            <p>La diferencia es el segundo valor menos el primero.</p>

            <p>
              Para el porcentaje usamos el valor absoluto del primero. Si es
              cero, no se calcula.
            </p>

            <p>El patrimonio es el del último día de cada período.</p>

            <h3>Promedios mensuales</h3>

            <Tabla filas={datos.promedios} />

            <p>También se cuentan los meses incompletos.</p>

            <h3>Gastos por categoría</h3>

            <Tabla filas={datos.categorias} />

            <p>Las categorías donde más aumentaron los gastos salen primero.</p>

            <h3>Montos por moneda</h3>

            <Tabla filas={datos.por_moneda} />
          </div>
        )}
      </details>
    </div>
  );
}
