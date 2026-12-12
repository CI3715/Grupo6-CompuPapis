"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import {
  calcularAnchoRelativoBarra,
  textoAccesibleBarraPresupuesto,
  textoAccesiblePuntoGrafica,
} from "@/lib/accesibilidad";
import { formatearMontoLocal } from "@/lib/money";
import FormularioTasa from "@/app/FormularioTasa";
import {
  describirResultadoAvance,
  rangoMesEnCurso,
  validarRangoInforme,
} from "@/lib/presupuestos";
import type {
  Cuenta,
  ErrorDominio,
  InformeGastosPorCategoria,
  Moneda,
  PresupuestoEnInforme,
  ResumenCuentas,
  TasaFaltanteGasto
} from "@/lib/tipos";
import {
  formatearFecha,
  normalizarError,
  obtenerClaseBadgeMoneda,
} from "@/lib/utilidades";

interface PantallaInformeGastosProps {
  onIrPresupuestos: () => void;
  onIrTasas: () => void;
}

function BloquePresupuestoInforme({
  presupuesto,
  etiquetaCategoria,
  obtenerSimbolo,
}: {
  presupuesto: PresupuestoEnInforme;
  etiquetaCategoria: string;
  obtenerSimbolo: (codigo: string) => string;
}) {
  const vista = describirResultadoAvance(presupuesto.resultado);
  const simboloLimite = obtenerSimbolo(presupuesto.limite.moneda);
  const limiteFmt = formatearMontoLocal(
    presupuesto.limite.cantidad,
    simboloLimite,
  );

  if (presupuesto.resultado.tipo === "pendiente_por_tasas_faltantes") {
    return (
      <div className="report-budget-strip">
        <div className="report-budget-strip-top">
          <span className="report-budget-label">
            Presupuesto: <strong>{limiteFmt}</strong> (umbral{" "}
            {presupuesto.umbralAviso}%)
          </span>
          <span className={vista.claseBadge}>{vista.etiquetaEstado}</span>
        </div>
        <p className="field-hint">
          Sin porcentaje hasta registrar la tasa faltante.
        </p>
      </div>
    );
  }

  return (
    <div className="report-budget-strip">
      <div className="report-budget-strip-top">
        <span className="report-budget-label">
          Presupuesto: <strong>{limiteFmt}</strong> (umbral{" "}
          {presupuesto.umbralAviso}%)
        </span>
        <div className="report-budget-strip-badges">
          <strong className="budget-percentage-value">
            {vista.porcentajeTexto}
          </strong>
          <span className={vista.claseBadge}>{vista.etiquetaEstado}</span>
        </div>
      </div>

      <progress
        className={vista.claseBarra ?? "budget-bar-fill"}
        value={vista.anchoBarra ?? 0}
        max={100}
        aria-label={textoAccesibleBarraPresupuesto({
          categoria: etiquetaCategoria,
          gastadoFormateado: formatearMontoLocal(
            presupuesto.resultado.gastadoEnBase.cantidad,
            obtenerSimbolo(presupuesto.resultado.gastadoEnBase.moneda),
          ),
          limiteFormateado: limiteFmt,
          porcentajeMostrado: presupuesto.resultado.porcentajeMostrado,
          estadoEtiqueta: vista.etiquetaEstado,
        })}
      />

      {presupuesto.resultado.estado === "excedido" &&
        presupuesto.resultado.montoExcedido && (
          <p className="budget-exceeded-note">
            Excedido por{" "}
            <strong>
              {formatearMontoLocal(
                presupuesto.resultado.montoExcedido.cantidad,
                obtenerSimbolo(presupuesto.resultado.montoExcedido.moneda),
              )}
            </strong>
          </p>
        )}
    </div>
  );
}

export default function PantallaInformeGastos({
  onIrPresupuestos,
  onIrTasas,
}: PantallaInformeGastosProps) {
  const [rangoDefault, setRangoDefault] = useState<{
    desde: string;
    hasta: string;
  } | null>(null);
  const [desde, setDesde] = useState("");
  const [hasta, setHasta] = useState("");
  const [cuentaId, setCuentaId] = useState("");

  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [informe, setInforme] = useState<InformeGastosPorCategoria | null>(
    null,
  );
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [tasaFaltanteSeleccionada, setTasaFaltanteSeleccionada] =
    useState<TasaFaltanteGasto | null>(null);

  const obtenerSimbolo = useCallback(
    (codigo: string) =>
      monedas.find((m) => m.codigo === codigo)?.simbolo ?? codigo,
    [monedas],
  );

  const consultarInforme = useCallback(
    async (
      desdeConsulta: string,
      hastaConsulta: string,
      cuentaConsulta: string,
    ) => {
      const errRango = validarRangoInforme(desdeConsulta, hastaConsulta);
      if (errRango) {
        setError(errRango);
        return;
      }

      setCargando(true);
      setError(null);
      try {
        const res = await invoke<InformeGastosPorCategoria>(
          "consultar_informe_gastos_por_categoria",
          {
            desde: desdeConsulta,
            hasta: hastaConsulta,
            cuentaId: cuentaConsulta || null,
          },
        );
        setInforme(res);
      } catch (err: unknown) {
        setError(normalizarError(err));
      } finally {
        setCargando(false);
      }
    },
    [],
  );

  useEffect(() => {
    let activo = true;
    const inicializar = async () => {
      try {
        const [hoy, resumenCuentas, listaMonedas] = await Promise.all([
          invoke<string>("fecha_local_actual"),
          invoke<ResumenCuentas>("listar_cuentas"),
          invoke<Moneda[]>("listar_monedas"),
        ]);
        if (!activo) return;
        const rango = rangoMesEnCurso(hoy);
        setRangoDefault(rango);
        setDesde(rango.desde);
        setHasta(rango.hasta);
        setCuentas(resumenCuentas.cuentas);
        setMonedas(listaMonedas);
        await consultarInforme(rango.desde, rango.hasta, "");
      } catch (err: unknown) {
        if (!activo) return;
        setError(normalizarError(err));
        setCargando(false);
      }
    };
    void inicializar();
    return () => {
      activo = false;
    };
  }, [consultarInforme]);

  const manejarAplicarFiltros = (e: React.FormEvent) => {
    e.preventDefault();
    void consultarInforme(desde, hasta, cuentaId);
  };

  const manejarRestablecerMes = () => {
    if (!rangoDefault) return;
    setDesde(rangoDefault.desde);
    setHasta(rangoDefault.hasta);
    setCuentaId("");
    void consultarInforme(rangoDefault.desde, rangoDefault.hasta, "");
  };

  const simboloBase = informe ? obtenerSimbolo(informe.monedaBase) : "";
  const maximoCategoriaBase = informe
    ? informe.categorias.reduce((max, cat) => {
        const valor = cat.totalEnBase ? Number(cat.totalEnBase.cantidad) : 0;
        return Number.isFinite(valor) && valor > max ? valor : max;
      }, 0)
    : 0;
  const filtroModificado =
    Boolean(cuentaId) ||
    Boolean(
      rangoDefault &&
      (desde !== rangoDefault.desde || hasta !== rangoDefault.hasta),
    );

  return (
    <main className="page-view">
      {/* TARJETA HERO */}
      <section
        className="hero-card"
        aria-label="Resumen de gasto por categoría"
      >
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Informe de gastos</span>
            <h1 className="hero-title">Gasto por categoría</h1>
            <p className="hero-subtitle">
              {informe
                ? `Del ${formatearFecha(informe.desde)} al ${formatearFecha(informe.hasta)} · ${informe.cuentaNombre ? `Cuenta: ${informe.cuentaNombre}` : "Todas las cuentas"}`
                : "Analiza tus gastos por categoría y subcategoría en tu moneda base."}
            </p>
          </div>

          <div className="hero-actions">
            <button
              type="button"
              className="btn btn-hero-ghost"
              onClick={onIrPresupuestos}
            >
              Ver presupuestos
            </button>
            <button
              type="button"
              className="btn btn-hero-light"
              onClick={onIrTasas}
            >
              Tasas de cambio
            </button>
          </div>
        </div>

        {informe && (
          <div className="hero-pills">
            <div className="hero-chip">
              <span className="hero-chip-label">
                Total en {informe.monedaBase}
              </span>
              <strong className="hero-chip-value">
                {informe.totalGeneralEnBase
                  ? formatearMontoLocal(
                      informe.totalGeneralEnBase.cantidad,
                      simboloBase,
                    )
                  : "Pendiente (falta tasa)"}
              </strong>
            </div>
            <div className="hero-chip">
              <span className="hero-chip-label">Gastos en el rango</span>
              <strong className="hero-chip-value">
                {informe.cantidadGastos}
              </strong>
            </div>
            <div className="hero-chip">
              <span className="hero-chip-label">Categorías con gasto</span>
              <strong className="hero-chip-value">
                {informe.categorias.length}
              </strong>
            </div>
          </div>
        )}
      </section>

      {/* FILTROS */}
      <section className="form-card" aria-label="Filtros del informe de gastos">
        <form onSubmit={manejarAplicarFiltros}>
          <div className="form-row">
            <div className="form-group">
              <label className="form-label" htmlFor="informe-desde">
                Desde
              </label>
              <input
                id="informe-desde"
                type="date"
                className={`form-control ${error?.campo === "desde" ? "input-error" : ""}`}
                value={desde}
                onChange={(e) => setDesde(e.target.value)}
              />
            </div>

            <div className="form-group">
              <label className="form-label" htmlFor="informe-hasta">
                Hasta
              </label>
              <input
                id="informe-hasta"
                type="date"
                className={`form-control ${error?.campo === "hasta" ? "input-error" : ""}`}
                value={hasta}
                onChange={(e) => setHasta(e.target.value)}
              />
            </div>

            <div className="form-group">
              <label className="form-label" htmlFor="informe-cuenta">
                Cuenta
              </label>
              <select
                id="informe-cuenta"
                className={`form-control ${error?.campo === "cuenta" ? "input-error" : ""}`}
                value={cuentaId}
                onChange={(e) => setCuentaId(e.target.value)}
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

          <div className="form-actions">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={manejarRestablecerMes}
              disabled={!rangoDefault || cargando}
            >
              Mes en curso
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={cargando}
            >
              {cargando ? "Consultando…" : "Aplicar filtros"}
            </button>
          </div>
        </form>
      </section>

      {error && (
        <div className="error-alert error-alert-with-action" role="alert">
          <span>
            Revisa el campo «{error.campo}»: {error.mensaje}
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            onClick={() => void consultarInforme(desde, hasta, cuentaId)}
          >
            Reintentar
          </button>
        </div>
      )}

      {cargando && informe && (
        <div className="status-loading-card" role="status" aria-live="polite">
          <span className="status-loading-dot" aria-hidden="true" />
          <span>Actualizando informe con los filtros seleccionados…</span>
        </div>
      )}

      {/* AVISO DE TASAS FALTANTES */}
      {informe && informe.tasasFaltantes.length > 0 && (
        <section
          className="budget-missing-rate-box report-missing-rates"
          role="status"
          aria-label="Tasas de cambio faltantes en el informe"
        >
          <div className="budget-missing-rate-header">
            <strong>
              Faltan tasas de cambio para valorar algunos gastos en{" "}
              {informe.monedaBase}
            </strong>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() =>
                setTasaFaltanteSeleccionada(informe.tasasFaltantes[0])
              }
            >
              Registrar tasa faltante
            </button>
          </div>
          <ul className="budget-missing-rate-list">
            {informe.tasasFaltantes.map((tasa) => (
              <li key={`${tasa.origen}-${tasa.destino}-${tasa.fecha}`}>
                <span>{tasa.mensaje} </span>
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => setTasaFaltanteSeleccionada(tasa)}
                >
                  Registrar esta tasa
                </button>
              </li>
            ))}
          </ul>
          {tasaFaltanteSeleccionada && (
            <FormularioTasa
              monedas={monedas}
              titulo={`Registrar tasa faltante (${tasaFaltanteSeleccionada.origen} → ${tasaFaltanteSeleccionada.destino})`}
              valoresIniciales={{
                origen: tasaFaltanteSeleccionada.origen,
                destino: tasaFaltanteSeleccionada.destino,
                vigenteDesde: tasaFaltanteSeleccionada.fecha,
              }}
              onCancelar={() => setTasaFaltanteSeleccionada(null)}
              onGuardado={async () => {
                setTasaFaltanteSeleccionada(null);
                await consultarInforme(desde, hasta, cuentaId);
              }}
            />
          )}
          {informe.subtotalesGeneralesPorMoneda.length > 0 && (
            <div className="budget-subtotals-inline">
              <span className="field-hint">
                Subtotales por moneda en el rango:
              </span>
              {informe.subtotalesGeneralesPorMoneda.map((sub) => (
                <span
                  key={sub.codigo}
                  className={obtenerClaseBadgeMoneda(sub.codigo)}
                >
                  {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                </span>
              ))}
            </div>
          )}
        </section>
      )}

      {/* NOTA CUANDO NO APLICAN PRESUPUESTOS */}
      {informe && !informe.presupuestosAplicables && (
        <div className="info-alert" role="status">
          El límite y estado de presupuesto se muestran cuando consultas un mes
          calendario completo para todas las cuentas.
        </div>
      )}

      {/* COMPARATIVA VISUAL Y TABLA DE VALORES EXACTOS (RNF-20) */}
      {informe && informe.categorias.length > 0 && (
        <section
          className="card report-chart-card"
          aria-label="Gráfica comparativa de gasto por categoría"
        >
          <div className="section-header-inline">
            <h2 className="section-title">Distribución por categoría</h2>
            <span className={obtenerClaseBadgeMoneda(informe.monedaBase)}>
              Valores en {informe.monedaBase}
            </span>
          </div>

          <ul className="chart-bar-list">
            {informe.categorias.map((cat) => {
              const valorNumerico = cat.totalEnBase
                ? Number(cat.totalEnBase.cantidad)
                : null;
              const valorFmt = cat.totalEnBase
                ? formatearMontoLocal(
                    cat.totalEnBase.cantidad,
                    obtenerSimbolo(cat.totalEnBase.moneda),
                  )
                : null;
              const limiteFmt = cat.presupuesto
                ? formatearMontoLocal(
                    cat.presupuesto.limite.cantidad,
                    obtenerSimbolo(cat.presupuesto.limite.moneda),
                  )
                : null;
              const estadoTexto = cat.presupuesto
                ? describirResultadoAvance(cat.presupuesto.resultado)
                    .etiquetaEstado
                : null;
              const tasaFaltanteTexto =
                cat.tasasFaltantes.length > 0
                  ? cat.tasasFaltantes.map((t) => t.mensaje).join(" · ")
                  : null;
              const ancho = calcularAnchoRelativoBarra(
                valorNumerico,
                maximoCategoriaBase,
              );
              const descripcionAccesible = textoAccesiblePuntoGrafica({
                etiqueta: cat.categoriaNombre,
                valorFormateado: valorFmt,
                limiteFormateado: limiteFmt,
                estadoPresupuesto: estadoTexto,
                tasaFaltante: tasaFaltanteTexto,
              });

              return (
                <li key={cat.categoriaId} className="chart-bar-item">
                  <div className="chart-bar-header">
                    <span className="chart-bar-label">
                      {cat.categoriaNombre}
                      {cat.archivada && (
                        <span className="badge badge-archivada">Archivada</span>
                      )}
                    </span>
                    <span className="chart-bar-value">
                      {valorFmt ?? (
                        <span className="badge badge-tasa-faltante">
                          Tasa faltante
                        </span>
                      )}
                    </span>
                  </div>

                  {valorFmt !== null ? (
                    <progress
                      className="chart-bar-progress"
                      value={ancho}
                      max={100}
                      aria-label={descripcionAccesible}
                    />
                  ) : (
                    <p
                      className="chart-bar-missing-note"
                      aria-label={descripcionAccesible}
                    >
                      Sin barra por tasa faltante ({tasaFaltanteTexto}).
                    </p>
                  )}
                </li>
              );
            })}
          </ul>

          <details className="exact-values-details">
            <summary className="exact-values-summary">
              Ver tabla de valores exactos ({informe.categorias.length})
            </summary>
            <div className="exact-values-table-wrap">
              <table className="exact-values-table">
                <caption className="sr-only">
                  Valores exactos de gasto por categoría del{" "}
                  {formatearFecha(informe.desde)} al{" "}
                  {formatearFecha(informe.hasta)} en {informe.monedaBase}
                </caption>
                <thead>
                  <tr>
                    <th scope="col">Categoría</th>
                    <th scope="col">Gastos</th>
                    <th scope="col">Total ({informe.monedaBase})</th>
                    <th scope="col">Presupuesto</th>
                  </tr>
                </thead>
                <tbody>
                  {informe.categorias.map((cat) => (
                    <tr key={cat.categoriaId}>
                      <td>
                        {cat.categoriaNombre}
                        {cat.archivada ? " (Archivada)" : ""}
                      </td>
                      <td>{cat.cantidadGastos}</td>
                      <td>
                        {cat.totalEnBase
                          ? formatearMontoLocal(
                              cat.totalEnBase.cantidad,
                              obtenerSimbolo(cat.totalEnBase.moneda),
                            )
                          : "Pendiente (falta tasa)"}
                      </td>
                      <td>
                        {cat.presupuesto
                          ? `${formatearMontoLocal(
                              cat.presupuesto.limite.cantidad,
                              obtenerSimbolo(cat.presupuesto.limite.moneda),
                            )} · ${describirResultadoAvance(cat.presupuesto.resultado).etiquetaEstado}`
                          : "Sin presupuesto"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </details>
        </section>
      )}

      {/* DESGLOSE POR CATEGORÍA Y SUBCATEGORÍA */}
      <section className="section-block" aria-label="Desglose por categoría">
        <div className="section-header-inline">
          <h2 className="section-title">
            Desglose por categoría ({informe?.categorias.length ?? 0})
          </h2>
          {informe && (
            <span className={obtenerClaseBadgeMoneda(informe.monedaBase)}>
              Valorado en {informe.monedaBase}
            </span>
          )}
        </div>

        {cargando && !informe ? (
          <div className="status-loading-card" role="status" aria-live="polite">
            <span className="status-loading-dot" aria-hidden="true" />
            <span>Generando informe de gastos…</span>
          </div>
        ) : !informe || informe.categorias.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">
              No hay gastos registrados para los filtros seleccionados
            </p>
            <p className="empty-description">
              Prueba con otro rango de fechas o selecciona «Todas las cuentas»
              para ver tus gastos clasificados por categoría y subcategoría.
            </p>
            {filtroModificado && rangoDefault && (
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={manejarRestablecerMes}
              >
                Ver mes en curso (todas las cuentas)
              </button>
            )}
          </div>
        ) : (
          <div className="budget-list">
            {informe.categorias.map((cat) => (
              <article
                key={cat.categoriaId}
                className={`card report-category-card ${cat.archivada ? "account-card-archivada" : ""}`}
              >
                <div className="report-category-header">
                  <div className="account-card-info">
                    <div className="account-name-row">
                      <h3 className="account-name">{cat.categoriaNombre}</h3>
                      {cat.archivada && (
                        <span className="badge badge-archivada">Archivada</span>
                      )}
                      <span className="badge badge-gasto">
                        {cat.cantidadGastos}{" "}
                        {cat.cantidadGastos === 1 ? "gasto" : "gastos"}
                      </span>
                    </div>
                    {cat.subtotalesPorMoneda.length > 1 && (
                      <div className="budget-subtotals-inline mt-xs">
                        {cat.subtotalesPorMoneda.map((sub) => (
                          <span
                            key={sub.codigo}
                            className={obtenerClaseBadgeMoneda(sub.codigo)}
                          >
                            {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>

                  <div className="account-balance-box">
                    <span className="account-balance-label">
                      Total en {informe.monedaBase}
                    </span>
                    {cat.totalEnBase ? (
                      <span className="account-balance-value">
                        {formatearMontoLocal(
                          cat.totalEnBase.cantidad,
                          obtenerSimbolo(cat.totalEnBase.moneda),
                        )}
                      </span>
                    ) : (
                      <span className="badge badge-tasa-faltante">
                        Tasa faltante
                      </span>
                    )}
                  </div>
                </div>

                {cat.tasasFaltantes.length > 0 && (
                  <div className="budget-missing-rate-box mt-sm">
                    <ul className="budget-missing-rate-list">
                      {cat.tasasFaltantes.map((tasa) => (
                        <li
                          key={`${tasa.origen}-${tasa.destino}-${tasa.fecha}`}
                        >
                          {tasa.mensaje}
                        </li>
                      ))}
                    </ul>
                    {cat.subtotalesPorMoneda.length > 0 && (
                      <div className="budget-subtotals-inline">
                        <span className="field-hint">Sin convertir:</span>
                        {cat.subtotalesPorMoneda.map((sub) => (
                          <span
                            key={sub.codigo}
                            className={obtenerClaseBadgeMoneda(sub.codigo)}
                          >
                            {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                )}

                {cat.presupuesto && (
                  <BloquePresupuestoInforme
                    presupuesto={cat.presupuesto}
                    etiquetaCategoria={cat.categoriaNombre}
                    obtenerSimbolo={obtenerSimbolo}
                  />
                )}

                {/* DESGLOSE POR SUBCATEGORÍA */}
                {cat.subcategorias.length > 0 && (
                  <div
                    className="report-subcategories"
                    aria-label={`Subcategorías de ${cat.categoriaNombre}`}
                  >
                    <span className="report-subcategories-label">
                      Desglose por subcategoría
                    </span>
                    <div className="report-subcategory-list">
                      {cat.subcategorias.map((sub) => (
                        <div
                          key={sub.categoriaId}
                          className={`report-subcategory-row ${sub.archivada ? "is-archivada" : ""}`}
                        >
                          <div className="report-subcategory-main">
                            <div className="account-name-row">
                              <span
                                className="subcategoria-marca"
                                aria-hidden="true"
                              >
                                ↳
                              </span>
                              <span className="report-subcategory-name">
                                {sub.categoriaNombre}
                              </span>
                              {sub.archivada && (
                                <span className="badge badge-archivada">
                                  Archivada
                                </span>
                              )}
                              <span className="field-hint">
                                {sub.cantidadGastos}{" "}
                                {sub.cantidadGastos === 1 ? "gasto" : "gastos"}
                              </span>
                            </div>

                            <div className="report-subcategory-amount">
                              {sub.totalEnBase ? (
                                <strong>
                                  {formatearMontoLocal(
                                    sub.totalEnBase.cantidad,
                                    obtenerSimbolo(sub.totalEnBase.moneda),
                                  )}
                                </strong>
                              ) : (
                                <span className="badge badge-tasa-faltante">
                                  Tasa faltante
                                </span>
                              )}
                            </div>
                          </div>

                          {sub.tasasFaltantes.length > 0 && (
                            <p className="field-hint mt-xs">
                              {sub.tasasFaltantes
                                .map((t) => t.mensaje)
                                .join(" · ")}
                            </p>
                          )}

                          {sub.presupuesto && (
                            <BloquePresupuestoInforme
                              presupuesto={sub.presupuesto}
                              etiquetaCategoria={`${cat.categoriaNombre} › ${sub.categoriaNombre}`}
                              obtenerSimbolo={obtenerSimbolo}
                            />
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </article>
            ))}
          </div>
        )}
      </section>
    </main>
  );
}
