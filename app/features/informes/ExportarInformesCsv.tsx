"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type FormEvent } from "react";
import type { Cuenta } from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  normalizarError,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";
import { rangoMesEnCurso, validarRangoInforme } from "@/lib/presupuestos";

export default function ExportarInformesCsv({
  cuentas,
}: {
  cuentas: Cuenta[];
}) {
  const [hoy, setHoy] = useState(obtenerFechaLocalInicial);
  const [error, setError] = useState("");
  const [archivo, setArchivo] = useState("");
  const [ocupado, setOcupado] = useState(false);

  // Buscamos la fecha actual para saber hasta donde podemos revisar
  useEffect(() => {
    let activo = true;

    invoke<string>("fecha_local_actual")
      .then((fecha) => {
        if (activo) {
          actualizarFechaLocalCache(fecha);
          setHoy((prev) => (prev === fecha ? prev : fecha));
        }
      })
      .catch((err) => {
        if (activo) {
          setError(normalizarError(err).mensaje);
        }
      });

    return () => {
      activo = false;
    };
  }, []);

  async function exportar(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();

    if (ocupado || hoy === "") {
      return;
    }

    setError("");
    setArchivo("");

    const datos = new FormData(e.currentTarget);

    const desde = String(datos.get("desde") ?? "");
    const hasta = String(datos.get("hasta") ?? "");

    // Primero vemos si podemos trabajar con las fechas que nos dieron
    const revision = validarRangoInforme(desde, hasta);

    if (revision) {
      setError(revision.mensaje);
      return;
    }

    if (hasta > hoy) {
      setError("La fecha final no puede ser mayor a la de hoy.");
      return;
    }

    const tipo = String(datos.get("tipo") ?? "");
    const cuenta = String(datos.get("cuenta") ?? "");
    const ruta = String(datos.get("ruta") ?? "").trim();

    // Mandamos null si queremos tomar todas las cuentas
    let id: string | null = null;

    if (cuenta !== "") {
      id = cuenta;
    }

    // Vemos si el usuario puso donde quiere guardar el archivo
    let destino: string | null = null;

    if (ruta !== "") {
      destino = ruta;
    }

    setOcupado(true);

    try {
      const resp = await invoke<string>("exportar_informe_csv", {
        tipo,
        desde,
        hasta,
        cuentaId: id,
        ruta: destino,
      });

      // Aqui guardamos la ruta que nos devuelve Rust
      setArchivo(resp);
    } catch (err) {
      setError(normalizarError(err).mensaje);
    } finally {
      setOcupado(false);
    }
  }

  function limpiar() {
    setError("");
    setArchivo("");
  }

  let inicio = "";

  if (hoy !== "") {
    inicio = rangoMesEnCurso(hoy).desde;
  }

  return (
    <div className="page-view">
      <section className="form-card" aria-label="Exportar informes a CSV">
        <h2 className="form-title">Exportar informes a CSV</h2>

        {hoy !== "" && (
          <form onSubmit={exportar} onChange={limpiar}>
            <fieldset
              disabled={ocupado}
              style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}
            >
              <div className="form-group">
                <label className="form-label" htmlFor="csv-tipo">
                  Informe
                </label>
                <select id="csv-tipo" name="tipo" className="form-control">
                  <option value="patrimonio">Patrimonio</option>
                  <option value="gastos">Gastos por categoría</option>
                  <option value="evolucion">Evolución mensual</option>
                </select>
              </div>

              {/* Escogemos desde que dia hasta que dia queremos consultar */}
              <div className="form-row">
                <div className="form-group">
                  <label className="form-label" htmlFor="csv-desde">
                    Desde
                  </label>
                  <input
                    id="csv-desde"
                    name="desde"
                    type="date"
                    className="form-control"
                    defaultValue={inicio}
                    max={hoy}
                    required
                  />
                </div>

                <div className="form-group">
                  <label className="form-label" htmlFor="csv-hasta">
                    Hasta
                  </label>
                  <input
                    id="csv-hasta"
                    name="hasta"
                    type="date"
                    className="form-control"
                    defaultValue={hoy}
                    max={hoy}
                    required
                  />
                </div>
              </div>

              <div className="form-group">
                <label className="form-label" htmlFor="csv-cuenta">
                  Cuenta
                </label>
                <select id="csv-cuenta" name="cuenta" className="form-control">
                  <option value="">Todas las cuentas</option>

                  {cuentas.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.nombre} ({c.moneda})
                    </option>
                  ))}
                </select>
              </div>

              <div className="form-group">
                <label className="form-label" htmlFor="csv-ruta">
                  Ruta del archivo (opcional)
                </label>
                <input
                  id="csv-ruta"
                  name="ruta"
                  type="text"
                  className="form-control"
                  placeholder="Ruta completa del archivo .csv"
                />

                <p className="field-hint">
                  Si no pones una ruta, se guarda en la carpeta de informes de
                  la aplicación.
                </p>
              </div>

              <div className="warning-alert" role="note">
                El archivo no está cifrado. Guárdalo en un lugar seguro.
                <p>Separador: punto y coma (;).</p>
                <p>Codificación: UTF-8. Decimales con punto.</p>
              </div>

              <div className="form-actions">
                <button className="btn btn-primary" type="submit">
                  {ocupado ? "Guardando..." : "Exportar CSV"}
                </button>
              </div>
            </fieldset>
          </form>
        )}

        {hoy === "" && error === "" && <p>Cargando...</p>}

        {error !== "" && (
          <div className="error-alert" role="alert">
            {error}
          </div>
        )}

        {archivo !== "" && (
          <div
            className="success-alert diagnostico-identificador"
            role="status"
          >
            Se guardó el informe en <code>{archivo}</code>
          </div>
        )}
      </section>
    </div>
  );
}
