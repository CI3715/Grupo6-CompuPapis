"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import AlertaError from "@/components/ui/AlertaError";
import EstadoCarga from "@/components/ui/EstadoCarga";
import { formatearMontoLocal } from "@/lib/money";
import type {
  CategoriaNodo,
  Cuenta,
  ErrorDominio,
  Movimiento,
  ResumenCuentas,
  SubtotalMoneda,
} from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  formatearFecha,
  normalizarError,
  obtenerClaseBadgeMoneda,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";

interface MovimientoConsultado extends Movimiento {
  cuentaId: string;
  cuentaNombre: string;
  moneda: string;
  categoriaPadreId: string | null;
  categoriaArchivada: boolean;
}

interface ResultadoMovimientos {
  movimientos: MovimientoConsultado[];
  cantidad: number;
  subtotales: SubtotalMoneda[];
}

interface DetalleCategoriaViewProps {
  categoria: CategoriaNodo;
  padreNombre: string | null;
  onVolver: () => void;
  onIrInformeGastos?: () => void;
}

export default function DetalleCategoriaView({
  categoria,
  padreNombre,
  onVolver,
  onIrInformeGastos,
}: DetalleCategoriaViewProps) {
  const esGasto = categoria.tipo === "gasto";
  const [hoy, setHoy] = useState(obtenerFechaLocalInicial);
  const [desde, setDesde] = useState("");
  const [hasta, setHasta] = useState("");
  const [cuentaId, setCuentaId] = useState("");
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [resultado, setResultado] = useState<ResultadoMovimientos | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    let activo = true;
    invoke<string>("fecha_local_actual")
      .then((fechaHoy) => {
        if (!activo) return;
        actualizarFechaLocalCache(fechaHoy);
        setHoy((prev) => (prev === fechaHoy ? prev : fechaHoy));
      })
      .catch(() => {
        // Conserva la fecha local inicial del navegador.
      });
    invoke<ResumenCuentas>("listar_cuentas")
      .then((res) => {
        if (activo) setCuentas(res.cuentas);
      })
      .catch(() => {
        // El filtro de cuentas es opcional.
      });
    return () => {
      activo = false;
    };
  }, []);

  useEffect(() => {
    let activo = true;
    const cargar = async () => {
      setCargando(true);
      setError(null);
      try {
        const filtro = {
          cuentaId: cuentaId || null,
          categoriaId: categoria.padreId === null ? categoria.id : null,
          subcategoriaId: categoria.padreId !== null ? categoria.id : null,
          desde: desde || null,
          hasta: hasta || null,
          moneda: null,
          texto: null,
        };
        const resp = await invoke<ResultadoMovimientos>(
          "consultar_movimientos",
          { filtro },
        );
        if (!activo) return;
        setResultado(resp);
      } catch (err: unknown) {
        if (activo) setError(normalizarError(err));
      } finally {
        if (activo) setCargando(false);
      }
    };
    void cargar();
    return () => {
      activo = false;
    };
  }, [categoria.id, categoria.padreId, cuentaId, desde, hasta, version]);

  const hayFiltros = Boolean(desde || hasta || cuentaId);
  const simboloPorMoneda = new Map(
    (resultado?.subtotales ?? []).map((s) => [s.codigo, s.simbolo]),
  );

  return (
    <main className="page-view">
      <section className="hero-card" aria-label={`Detalle de ${categoria.nombre}`}>
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">
              Cuentas Claras •{" "}
              {categoria.padreId
                ? `Subcategoría de ${padreNombre ?? "Categoría"}`
                : esGasto
                  ? "Categoría de gasto"
                  : "Categoría de ingreso"}
            </span>
            <h1 className="hero-title">{categoria.nombre}</h1>
            <div className="hero-meta-row">
              <span className="hero-badge">
                {esGasto ? "Gasto" : "Ingreso"}
              </span>
              {categoria.archivada && (
                <span className="hero-badge">Archivada</span>
              )}
              {resultado && (
                <span className="hero-meta-text">
                  {resultado.cantidad}{" "}
                  {resultado.cantidad === 1 ? "movimiento" : "movimientos"}
                </span>
              )}
            </div>
          </div>
        </div>

        <div className="hero-pills hero-pills-end">
          <button
            type="button"
            className="btn btn-hero btn-sm"
            onClick={onVolver}
          >
            ← Volver a categorías
          </button>
          {esGasto && onIrInformeGastos && (
            <button
              type="button"
              className="btn btn-hero btn-sm"
              onClick={onIrInformeGastos}
            >
              Gasto por categoría →
            </button>
          )}
        </div>
      </section>

      <section className="form-card" aria-label="Filtros de movimientos">
        <div className="form-row form-row-flush">
          <div>
            <label className="form-label" htmlFor="cat-det-desde">
              Desde
            </label>
            <input
              id="cat-det-desde"
              type="date"
              value={desde}
              max={hoy || undefined}
              onChange={(e) => setDesde(e.target.value)}
              className="form-control"
            />
          </div>
          <div>
            <label className="form-label" htmlFor="cat-det-hasta">
              Hasta
            </label>
            <input
              id="cat-det-hasta"
              type="date"
              value={hasta}
              max={hoy || undefined}
              onChange={(e) => setHasta(e.target.value)}
              className="form-control"
            />
          </div>
          <div>
            <label className="form-label" htmlFor="cat-det-cuenta">
              Cuenta
            </label>
            <select
              id="cat-det-cuenta"
              value={cuentaId}
              onChange={(e) => setCuentaId(e.target.value)}
              className="form-control"
            >
              <option value="">Todas las cuentas</option>
              {cuentas.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombre} ({c.moneda})
                </option>
              ))}
            </select>
          </div>
        </div>
        {hayFiltros && (
          <div className="form-actions form-actions-spaced">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => {
                setDesde("");
                setHasta("");
                setCuentaId("");
              }}
            >
              Limpiar filtros
            </button>
          </div>
        )}
      </section>

      {error && (
        <AlertaError
          error={error.mensaje}
          onReintentar={() => setVersion((v) => v + 1)}
        />
      )}

      {cargando && !resultado && (
        <EstadoCarga
          mensaje={`Consultando ${esGasto ? "gastos" : "ingresos"} de ${categoria.nombre}…`}
        />
      )}

      {resultado && resultado.subtotales.length > 0 && (
        <section className="form-card" aria-label="Totales por moneda">
          <h2 className="section-title">
            Total de {esGasto ? "gastos" : "ingresos"} por moneda
          </h2>
          <div className="subtotals-grid">
            {resultado.subtotales.map((sub) => (
              <div key={sub.codigo} className="subtotal-card">
                <div className="subtotal-header">
                  <span className="subtotal-label">Total</span>
                  <span className={obtenerClaseBadgeMoneda(sub.codigo)}>
                    {sub.codigo}
                  </span>
                </div>
                <div className="subtotal-amount">
                  {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {resultado && (
        <section className="form-card" aria-label="Movimientos de la categoría">
          <h2 className="section-title">
            {esGasto ? "Gastos" : "Ingresos"} ({resultado.cantidad})
          </h2>

          {resultado.movimientos.length === 0 ? (
            <div className="empty-state">
              <p className="empty-title">
                Sin {esGasto ? "gastos" : "ingresos"} registrados
              </p>
              <p className="empty-description">
                {hayFiltros
                  ? "No hay movimientos que coincidan con los filtros seleccionados."
                  : `Aún no hay ${esGasto ? "gastos" : "ingresos"} registrados en ${categoria.nombre}.`}
              </p>
            </div>
          ) : (
            <div className="accounts-list">
              {resultado.movimientos.map((m) => {
                const simbolo = simboloPorMoneda.get(m.moneda) ?? m.moneda;
                const esMovimientoGasto = m.tipo === "gasto";
                return (
                  <article key={m.id} className="account-card">
                    <div className="account-card-leading">
                      <span
                        className={`movement-icon ${esMovimientoGasto ? "movement-icon-negative" : "movement-icon-positive"}`}
                        aria-hidden="true"
                      >
                        {esMovimientoGasto ? "↓" : "↑"}
                      </span>
                      <div className="account-card-info">
                        <div className="account-name-row">
                          <span className="account-name">
                            {m.nota?.trim() || m.categoria}
                          </span>
                          <span className={obtenerClaseBadgeMoneda(m.moneda)}>
                            {m.moneda}
                          </span>
                        </div>
                        <span className="account-meta text-normal">
                          {formatearFecha(m.fecha)} · {m.cuentaNombre}
                          {m.categoria && m.categoria !== categoria.nombre
                            ? ` · ${m.categoria}`
                            : ""}
                        </span>
                      </div>
                    </div>

                    <div className="account-balance-box">
                      <span className="account-balance-label">Monto</span>
                      <span className="account-balance-value">
                        {formatearMontoLocal(
                          m.montoVigente,
                          simbolo,
                          false,
                        )}
                      </span>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>
      )}
    </main>
  );
}
