"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import { textoAccesibleBarraPresupuesto } from "@/lib/accesibilidad";
import { formatearMontoLocal } from "@/lib/money";
import { opcionesActivas } from "@/lib/opcionesCategoria";
import {
  describirResultadoAvance,
  desplazarMes,
  formatearMesLegible,
  mesDesdeFechaIso,
  nombreCategoriaConPadre,
  resumirEstadosPresupuestos,
  validarFormularioPresupuesto,
} from "@/lib/presupuestos";
import type {
  AvancePresupuestoMensual,
  CategoriaNodo,
  ErrorDominio,
  Moneda,
} from "@/lib/tipos";
import { normalizarError, obtenerClaseBadgeMoneda } from "@/lib/utilidades";

interface PantallaPresupuestosProps {
  onIrTasas: () => void;
  onIrInforme: () => void;
  onIrCategorias: () => void;
}

type ModoFormulario = "cerrado" | "definir" | "cambiar";

async function leerCategorias(): Promise<CategoriaNodo[]> {
  const nodos = await invoke<(CategoriaNodo & { duplicada: boolean })[]>(
    "listar_categorias_jerarquicas",
  );
  return nodos.map((n) => ({ ...n, hermanaDuplicada: n.duplicada }));
}

export default function PantallaPresupuestos({
  onIrTasas,
  onIrInforme,
  onIrCategorias,
}: PantallaPresupuestosProps) {
  const [mesActual, setMesActual] = useState("");
  const [mes, setMes] = useState("");
  const [version, setVersion] = useState(0);
  const [monedaBase, setMonedaBase] = useState("USD");
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [categorias, setCategorias] = useState<CategoriaNodo[]>([]);
  const [resultadoAvances, setResultadoAvances] = useState<{
    mes: string;
    version: number;
    lista: AvancePresupuestoMensual[];
  } | null>(null);
  const [errorGeneral, setErrorGeneral] = useState<ErrorDominio | null>(null);
  const [mensajeExito, setMensajeExito] = useState<string | null>(null);

  const cargando =
    !mes ||
    resultadoAvances?.mes !== mes ||
    resultadoAvances.version !== version;
  const avances = resultadoAvances?.lista ?? [];

  // Formulario definir / cambiar presupuesto
  const [modoForm, setModoForm] = useState<ModoFormulario>("cerrado");
  const [categoriaIdForm, setCategoriaIdForm] = useState("");
  const [montoForm, setMontoForm] = useState("");
  const [umbralForm, setUmbralForm] = useState("80");
  const [errorForm, setErrorForm] = useState<ErrorDominio | null>(null);
  const [guardando, setGuardando] = useState(false);

  // Confirmación inline para quitar presupuesto
  const [confirmandoQuitarId, setConfirmandoQuitarId] = useState<string | null>(
    null,
  );

  const obtenerSimbolo = useCallback(
    (codigo: string) =>
      monedas.find((m) => m.codigo === codigo)?.simbolo ?? codigo,
    [monedas],
  );

  useEffect(() => {
    let activo = true;
    Promise.all([
      invoke<string>("fecha_local_actual"),
      invoke<string>("obtener_moneda_base"),
      invoke<Moneda[]>("listar_monedas"),
      leerCategorias(),
    ])
      .then(([hoy, base, listaMonedas, listaCats]) => {
        if (!activo) return;
        const mesHoy = mesDesdeFechaIso(hoy);
        setMesActual(mesHoy);
        setMes((prev) => prev || mesHoy);
        setMonedaBase(base);
        setMonedas(listaMonedas);
        setCategorias(listaCats);
      })
      .catch((err: unknown) => {
        if (activo) setErrorGeneral(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, []);

  useEffect(() => {
    if (!mes) return;
    let activo = true;
    Promise.all([
      invoke<AvancePresupuestoMensual[]>("consultar_avance_presupuestos", {
        mes,
      }),
      invoke<string>("obtener_moneda_base"),
      leerCategorias(),
    ])
      .then(([listaAvances, base, listaCats]) => {
        if (!activo) return;
        setResultadoAvances({ mes, version, lista: listaAvances });
        setMonedaBase(base);
        setCategorias(listaCats);
        setErrorGeneral(null);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        setResultadoAvances({ mes, version, lista: [] });
        setErrorGeneral(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [mes, version]);

  const gruposGasto = opcionesActivas(categorias, "gasto");
  const idsConPresupuestoEnMes = new Set(
    avances.map((a) => a.presupuesto.categoriaId),
  );
  const resumenEstados = resumirEstadosPresupuestos(avances);
  const simboloBase = obtenerSimbolo(monedaBase);

  const abrirDefinir = () => {
    const primeraDisponible =
      gruposGasto
        .flatMap((g) => [g.categoria, ...g.subcategorias])
        .find((op) => !idsConPresupuestoEnMes.has(op.id))?.id ??
      gruposGasto[0]?.categoria.id ??
      "";
    setCategoriaIdForm(primeraDisponible);
    setMontoForm("");
    setUmbralForm("80");
    setErrorForm(null);
    setMensajeExito(null);
    setConfirmandoQuitarId(null);
    setModoForm("definir");
  };

  const abrirCambiar = (item: AvancePresupuestoMensual) => {
    setCategoriaIdForm(item.presupuesto.categoriaId);
    setMontoForm(item.presupuesto.monto.cantidad);
    setUmbralForm(String(item.presupuesto.umbralAviso));
    setErrorForm(null);
    setMensajeExito(null);
    setConfirmandoQuitarId(null);
    setModoForm("cambiar");
  };

  const cerrarFormulario = () => {
    setModoForm("cerrado");
    setErrorForm(null);
  };

  const manejarGuardarPresupuesto = async (e: React.FormEvent) => {
    e.preventDefault();
    if (guardando) return;
    setErrorForm(null);
    setMensajeExito(null);

    const errLocal = validarFormularioPresupuesto({
      categoriaId: categoriaIdForm,
      monto: montoForm,
      umbral: umbralForm,
    });
    if (errLocal) {
      setErrorForm(errLocal);
      return;
    }

    const umbralNumero = umbralForm.trim() === "" ? 80 : Number(umbralForm);
    const comando =
      modoForm === "cambiar" ? "cambiar_presupuesto" : "definir_presupuesto";

    setGuardando(true);
    try {
      await invoke(comando, {
        categoriaId: categoriaIdForm,
        monto: montoForm.trim().replace(",", "."),
        moneda: monedaBase,
        umbralAviso: umbralNumero,
      });
      const nombreCat = nombreCategoriaConPadre(
        categorias,
        categoriaIdForm,
        "la categoría",
      );
      setMensajeExito(
        modoForm === "cambiar"
          ? `Se actualizó el presupuesto mensual de ${nombreCat} desde el mes en curso.`
          : `Se definió el presupuesto mensual de ${nombreCat} desde el mes en curso.`,
      );
      setModoForm("cerrado");
      const mesDestino = mesActual || mes;
      if (mes !== mesDestino) {
        setMes(mesDestino);
      }
      setVersion((v) => v + 1);
    } catch (err: unknown) {
      setErrorForm(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  const manejarQuitarPresupuesto = async (
    categoriaId: string,
    categoriaNombre: string,
  ) => {
    if (guardando) return;
    setGuardando(true);
    setErrorGeneral(null);
    setMensajeExito(null);
    try {
      await invoke("quitar_presupuesto", { categoriaId });
      setConfirmandoQuitarId(null);
      setMensajeExito(
        `Se quitó el presupuesto activo de ${categoriaNombre} desde el mes en curso.`,
      );
      const mesDestino = mesActual || mes;
      if (mes !== mesDestino) {
        setMes(mesDestino);
      }
      setVersion((v) => v + 1);
    } catch (err: unknown) {
      setErrorGeneral(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  return (
    <main className="page-view">
      {/* TARJETA HERO */}
      <section className="hero-card" aria-label="Resumen de presupuestos">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Control mensual</span>
            <h1 className="hero-title">Presupuestos</h1>
            <p className="hero-subtitle">
              Fija límites mensuales por categoría o subcategoría de gasto en tu
              moneda base ({monedaBase}).
            </p>
          </div>

          <div className="hero-actions">
            <button
              type="button"
              className="btn btn-hero-ghost"
              onClick={onIrInforme}
            >
              Gasto por categoría
            </button>
            <button
              type="button"
              className="btn btn-hero-light"
              onClick={abrirDefinir}
              disabled={gruposGasto.length === 0}
            >
              + Nuevo presupuesto
            </button>
          </div>
        </div>

        <div className="hero-pills">
          <div className="hero-chip">
            <span className="hero-chip-label">Activos</span>
            <strong className="hero-chip-value">{resumenEstados.total}</strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">En orden</span>
            <strong className="hero-chip-value">
              {resumenEstados.enOrden}
            </strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">Cerca del límite</span>
            <strong className="hero-chip-value">
              {resumenEstados.cercaDelLimite}
            </strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">Excedidos</span>
            <strong className="hero-chip-value">
              {resumenEstados.excedidos}
            </strong>
          </div>
          {resumenEstados.pendientesTasa > 0 && (
            <div className="hero-chip">
              <span className="hero-chip-label">Falta tasa</span>
              <strong className="hero-chip-value">
                {resumenEstados.pendientesTasa}
              </strong>
            </div>
          )}
        </div>
      </section>

      {/* SELECTOR DE MES (mes mostrado una sola vez y controles alineados) */}
      <section
        className="card budget-toolbar-card"
        aria-label="Selector de mes de consulta"
      >
        <div className="budget-month-controls">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            aria-label="Consultar mes anterior"
            onClick={() => setMes((actual) => desplazarMes(actual, -1))}
            disabled={!mes || cargando}
          >
            ← Anterior
          </button>

          <div className="budget-month-picker">
            <label htmlFor="mes-presupuesto" className="budget-month-label">
              Mes
            </label>
            <input
              id="mes-presupuesto"
              type="month"
              className="form-control budget-month-input"
              aria-label="Mes del presupuesto"
              value={mes}
              onChange={(e) => {
                if (e.target.value) setMes(e.target.value);
              }}
            />
          </div>

          <button
            type="button"
            className="btn btn-secondary btn-sm"
            aria-label="Consultar mes siguiente"
            onClick={() => setMes((actual) => desplazarMes(actual, 1))}
            disabled={!mes || cargando}
          >
            Siguiente →
          </button>

          {mesActual && mes !== mesActual && (
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setMes(mesActual)}
            >
              Mes actual
            </button>
          )}
        </div>

        <div className="budget-toolbar-meta">
          <span className={obtenerClaseBadgeMoneda(monedaBase)}>
            Moneda base: {monedaBase}
          </span>
        </div>
      </section>

      {mesActual && mes && mes !== mesActual && (
        <div className="info-alert" role="status">
          Estás consultando <strong>{formatearMesLegible(mes)}</strong>. Los
          presupuestos que definas, cambies o quites aplican desde el mes en
          curso ({formatearMesLegible(mesActual)}) sin modificar meses
          anteriores.
        </div>
      )}

      {errorGeneral && (
        <div className="error-alert error-alert-with-action" role="alert">
          <span>
            Revisa el campo «{errorGeneral.campo}»: {errorGeneral.mensaje}
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            onClick={() => setVersion((v) => v + 1)}
          >
            Reintentar
          </button>
        </div>
      )}

      {mensajeExito && (
        <div className="success-alert" role="status">
          {mensajeExito}
        </div>
      )}

      {/* FORMULARIO DEFINIR / CAMBIAR */}
      {modoForm !== "cerrado" && (
        <section
          className="form-card"
          aria-label={
            modoForm === "cambiar"
              ? "Cambiar presupuesto mensual"
              : "Definir nuevo presupuesto mensual"
          }
        >
          <div className="form-card-header">
            <h2 className="form-title">
              {modoForm === "cambiar"
                ? "Cambiar límite mensual"
                : "Definir presupuesto mensual"}
            </h2>
            <p className="field-hint">
              Rige desde el mes en curso y se repite cada mes hasta que lo
              cambies o lo quites. Los gastos en subcategorías también cuentan
              para su categoría padre.
            </p>
          </div>

          {errorForm && (
            <div className="error-alert" role="alert">
              Revisa el campo «{errorForm.campo}»: {errorForm.mensaje}
            </div>
          )}

          <form onSubmit={manejarGuardarPresupuesto}>
            <div className="form-row">
              <div className="form-group">
                <label className="form-label" htmlFor="presupuesto-categoria">
                  Categoría o subcategoría de gasto
                </label>
                <select
                  id="presupuesto-categoria"
                  className={`form-control ${errorForm?.campo === "categoria" ? "input-error" : ""}`}
                  value={categoriaIdForm}
                  disabled={modoForm === "cambiar" || guardando}
                  onChange={(e) => setCategoriaIdForm(e.target.value)}
                >
                  <option value="">Selecciona una categoría…</option>
                  {gruposGasto.map((grupo) => (
                    <optgroup
                      key={grupo.categoria.id}
                      label={grupo.categoria.nombre}
                    >
                      <option value={grupo.categoria.id}>
                        {grupo.categoria.nombre}
                      </option>
                      {grupo.subcategorias.map((sub) => (
                        <option key={sub.id} value={sub.id}>
                          {grupo.categoria.nombre} › {sub.nombre}
                        </option>
                      ))}
                    </optgroup>
                  ))}
                </select>
                <span className="field-hint">
                  Solo categorías activas de gasto (no ingresos ni archivadas).
                </span>
              </div>

              <div className="form-group">
                <label className="form-label" htmlFor="presupuesto-monto">
                  Límite mensual ({monedaBase})
                </label>
                <input
                  id="presupuesto-monto"
                  type="text"
                  inputMode="decimal"
                  placeholder="Ej. 60000.00"
                  className={`form-control ${errorForm?.campo === "monto" ? "input-error" : ""}`}
                  value={montoForm}
                  disabled={guardando}
                  onChange={(e) => setMontoForm(e.target.value)}
                />
                <span className="field-hint">
                  Monto positivo expresado en tu moneda base ({simboloBase}).
                </span>
              </div>

              <div className="form-group">
                <label className="form-label" htmlFor="presupuesto-umbral">
                  Umbral de aviso (%)
                </label>
                <input
                  id="presupuesto-umbral"
                  type="number"
                  min={1}
                  max={99}
                  step={1}
                  className={`form-control ${errorForm?.campo === "umbral" ? "input-error" : ""}`}
                  value={umbralForm}
                  disabled={guardando}
                  onChange={(e) => setUmbralForm(e.target.value)}
                />
                <span className="field-hint">
                  Entre 1% y 99% (por defecto 80%).
                </span>
              </div>
            </div>

            <div className="form-actions">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={cerrarFormulario}
                disabled={guardando}
              >
                Cancelar
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={guardando}
              >
                {guardando
                  ? "Guardando…"
                  : modoForm === "cambiar"
                    ? "Guardar cambio"
                    : "Guardar presupuesto"}
              </button>
            </div>
          </form>
        </section>
      )}

      {/* LISTADO DE PRESUPUESTOS */}
      <section className="section-block" aria-label="Listado de presupuestos">
        <div className="section-header-inline">
          <h2 className="section-title">
            Presupuestos de {mes ? formatearMesLegible(mes) : "este mes"} (
            {avances.length})
          </h2>
          {gruposGasto.length === 0 && (
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={onIrCategorias}
            >
              Gestionar categorías
            </button>
          )}
        </div>

        {cargando ? (
          <div className="status-loading-card" role="status" aria-live="polite">
            <span className="status-loading-dot" aria-hidden="true" />
            <span>Calculando avance de presupuestos…</span>
          </div>
        ) : avances.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">
              No hay presupuestos activos para{" "}
              {mes ? formatearMesLegible(mes) : "este mes"}
            </p>
            <p className="empty-description">
              Define un límite mensual para cualquier categoría o subcategoría
              de gasto y controla tu avance con avisos automáticos.
            </p>
            <button
              type="button"
              className="btn btn-primary"
              onClick={abrirDefinir}
              disabled={gruposGasto.length === 0}
            >
              + Definir mi primer presupuesto
            </button>
          </div>
        ) : (
          <div className="budget-list">
            {avances.map((item) => {
              const { presupuesto, gasto, resultado } = item;
              const vista = describirResultadoAvance(resultado);
              const nombreVisible = nombreCategoriaConPadre(
                categorias,
                presupuesto.categoriaId,
                presupuesto.categoriaNombre,
              );
              const simboloPres = obtenerSimbolo(presupuesto.monto.moneda);
              const limiteFmt = formatearMontoLocal(
                presupuesto.monto.cantidad,
                simboloPres,
              );

              return (
                <article
                  key={presupuesto.categoriaId}
                  className="card budget-item-card"
                >
                  <div className="budget-item-header">
                    <div className="budget-item-title-block">
                      <div className="account-name-row">
                        <h3 className="account-name">{nombreVisible}</h3>
                        <span className={vista.claseBadge}>
                          {vista.etiquetaEstado}
                        </span>
                      </div>
                      <p className="budget-item-meta">
                        Límite: <strong>{limiteFmt}</strong> · Umbral de aviso:{" "}
                        <strong>{presupuesto.umbralAviso}%</strong> · Vigente
                        desde {presupuesto.vigenteDesde} ·{" "}
                        {gasto.cantidadGastos}{" "}
                        {gasto.cantidadGastos === 1 ? "gasto" : "gastos"}
                      </p>
                    </div>

                    <div className="budget-item-actions">
                      <button
                        type="button"
                        className="btn btn-secondary btn-xs"
                        onClick={() => abrirCambiar(item)}
                        disabled={guardando}
                      >
                        Cambiar límite
                      </button>
                      <button
                        type="button"
                        className="btn btn-ghost btn-xs"
                        onClick={() =>
                          setConfirmandoQuitarId(
                            confirmandoQuitarId === presupuesto.categoriaId
                              ? null
                              : presupuesto.categoriaId,
                          )
                        }
                        disabled={guardando}
                      >
                        Quitar
                      </button>
                    </div>
                  </div>

                  {resultado.tipo === "calculado" ? (
                    <div className="budget-progress-section">
                      <div className="budget-metrics-row">
                        <span>
                          Gastado:{" "}
                          <strong>
                            {formatearMontoLocal(
                              resultado.gastadoEnBase.cantidad,
                              obtenerSimbolo(resultado.gastadoEnBase.moneda),
                            )}
                          </strong>{" "}
                          de {limiteFmt}
                        </span>
                        <strong className="budget-percentage-value">
                          {vista.porcentajeTexto}
                        </strong>
                      </div>

                      <progress
                        className={vista.claseBarra ?? "budget-bar-fill"}
                        value={vista.anchoBarra ?? 0}
                        max={100}
                        aria-label={textoAccesibleBarraPresupuesto({
                          categoria: nombreVisible,
                          gastadoFormateado: formatearMontoLocal(
                            resultado.gastadoEnBase.cantidad,
                            obtenerSimbolo(resultado.gastadoEnBase.moneda),
                          ),
                          limiteFormateado: limiteFmt,
                          porcentajeMostrado: resultado.porcentajeMostrado,
                          estadoEtiqueta: vista.etiquetaEstado,
                        })}
                      />

                      {resultado.estado === "excedido" &&
                        resultado.montoExcedido && (
                          <p className="budget-exceeded-note" role="status">
                            Excedido por{" "}
                            <strong>
                              {formatearMontoLocal(
                                resultado.montoExcedido.cantidad,
                                obtenerSimbolo(resultado.montoExcedido.moneda),
                              )}
                            </strong>{" "}
                            sobre el límite mensual.
                          </p>
                        )}

                      {resultado.estado === "cerca_del_limite" && (
                        <p className="budget-warning-note" role="status">
                          Alcanzaste el umbral del {presupuesto.umbralAviso}% de
                          este presupuesto.
                        </p>
                      )}
                    </div>
                  ) : (
                    <div className="budget-missing-rate-box" role="status">
                      <div className="budget-missing-rate-header">
                        <strong>
                          No se puede calcular el avance ni el porcentaje por
                          falta de tasa de cambio
                        </strong>
                        <button
                          type="button"
                          className="btn btn-secondary btn-xs"
                          onClick={onIrTasas}
                        >
                          Registrar tasa
                        </button>
                      </div>
                      <ul className="budget-missing-rate-list">
                        {resultado.tasasFaltantes.map((tasa) => (
                          <li
                            key={`${tasa.origen}-${tasa.destino}-${tasa.fecha}`}
                          >
                            {tasa.mensaje}
                          </li>
                        ))}
                      </ul>
                      {resultado.subtotalesPorMoneda.length > 0 && (
                        <div className="budget-subtotals-inline">
                          <span className="field-hint">
                            Gastado sin convertir:
                          </span>
                          {resultado.subtotalesPorMoneda.map((sub) => (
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

                  {confirmandoQuitarId === presupuesto.categoriaId && (
                    <div className="budget-confirm-remove" role="alert">
                      <span>
                        ¿Quitar el presupuesto de{" "}
                        <strong>{nombreVisible}</strong> a partir del mes en
                        curso? Los meses anteriores conservarán su historial.
                      </span>
                      <div className="budget-confirm-actions">
                        <button
                          type="button"
                          className="btn btn-secondary btn-xs"
                          onClick={() => setConfirmandoQuitarId(null)}
                          disabled={guardando}
                        >
                          Cancelar
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger btn-xs"
                          onClick={() =>
                            void manejarQuitarPresupuesto(
                              presupuesto.categoriaId,
                              nombreVisible,
                            )
                          }
                          disabled={guardando}
                        >
                          Sí, quitar presupuesto
                        </button>
                      </div>
                    </div>
                  )}
                </article>
              );
            })}
          </div>
        )}
      </section>
    </main>
  );
}
