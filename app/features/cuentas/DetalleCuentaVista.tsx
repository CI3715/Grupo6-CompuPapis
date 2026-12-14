"use client";

import { invoke } from "@tauri-apps/api/core";
import Link from "next/link";
import { useEffect, useState } from "react";

import { leerNodosCategorias, useAppContext } from "@/app/AppProvider";
import FormularioCorreccion from "@/features/cuentas/FormularioCorreccion";
import FormularioMovimiento from "@/features/cuentas/FormularioMovimiento";
import { formatearMontoLocal } from "@/lib/money";
import { rutaDePantalla } from "@/lib/rutas";
import type { DetalleCuenta, ErrorDominio, Movimiento } from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";

interface DetalleCuentaVistaProps {
  cuentaId: string;
}

export default function DetalleCuentaVista({
  cuentaId,
}: DetalleCuentaVistaProps) {
  const {
    resumen,
    monedas,
    categorias,
    setCategorias,
    cargarDatos,
    obtenerSimbolo,
    versionSync,
    setAvisosPresupuesto,
  } = useAppContext();

  const [estadoDetalle, setEstadoDetalle] = useState<{
    cuentaId: string;
    versionSync: number;
    datos: DetalleCuenta | null;
    error: ErrorDominio | null;
  } | null>(null);

  const [formMovimiento, setFormMovimiento] = useState<{
    tipo: "gasto" | "ingreso";
    fecha: string;
  } | null>(null);
  const [movimientoACorregir, setMovimientoACorregir] =
    useState<Movimiento | null>(null);
  const [errorAccion, setErrorAccion] = useState<ErrorDominio | null>(null);

  useEffect(() => {
    let activo = true;
    invoke<DetalleCuenta>("obtener_detalle_cuenta", { cuentaId })
      .then((det) => {
        if (!activo) return;
        setEstadoDetalle({
          cuentaId,
          versionSync,
          datos: det,
          error: null,
        });
      })
      .catch((err: unknown) => {
        if (!activo) return;
        setEstadoDetalle({
          cuentaId,
          versionSync,
          datos: null,
          error: normalizarError(err),
        });
      });
    return () => {
      activo = false;
    };
  }, [cuentaId, versionSync]);

  const cuenta = resumen.cuentas.find((c) => c.id === cuentaId);
  const cargando =
    !estadoDetalle ||
    estadoDetalle.cuentaId !== cuentaId ||
    estadoDetalle.versionSync !== versionSync;
  const detalleCuenta =
    estadoDetalle?.cuentaId === cuentaId ? estadoDetalle.datos : null;
  const errorDetalle =
    estadoDetalle?.cuentaId === cuentaId ? estadoDetalle.error : null;

  const abrirFormularioMovimiento = async (tipoMov: "gasto" | "ingreso") => {
    setErrorAccion(null);
    try {
      const [fechaHoy, nodos] = await Promise.all([
        invoke<string>("fecha_local_actual"),
        leerNodosCategorias(),
      ]);
      setCategorias(nodos);
      setMovimientoACorregir(null);
      setFormMovimiento({ tipo: tipoMov, fecha: fechaHoy });
    } catch (err: unknown) {
      setErrorAccion(normalizarError(err));
    }
  };

  if (cargando && !detalleCuenta) {
    return (
      <main className="page-view">
        <div className="detalle-back">
          <Link
            href={rutaDePantalla("cuentas")}
            className="btn btn-ghost btn-sm"
          >
            ← Volver a cuentas
          </Link>
        </div>
        <div className="status-loading-card" role="status" aria-live="polite">
          <span className="status-loading-dot" aria-hidden="true" />
          <span>Cargando detalle de la cuenta…</span>
        </div>
      </main>
    );
  }

  if (!cuenta || !detalleCuenta) {
    return (
      <main className="page-view">
        <div className="detalle-back">
          <Link
            href={rutaDePantalla("cuentas")}
            className="btn btn-ghost btn-sm"
          >
            ← Volver a cuentas
          </Link>
        </div>
        <div className="error-alert" role="alert">
          {errorDetalle
            ? errorDetalle.mensaje
            : "No se encontró la cuenta solicitada."}
        </div>
      </main>
    );
  }

  return (
    <main className="page-view">
      <div className="detalle-back">
        <Link href={rutaDePantalla("cuentas")} className="btn btn-ghost btn-sm">
          ← Volver a cuentas
        </Link>
      </div>

      {/* Tarjeta Hero de la Cuenta */}
      <section className="hero-card" aria-label="Resumen de cuenta">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Detalle de cuenta</span>
            <h1 className="hero-title">{cuenta.nombre}</h1>
            <div className="hero-meta-row">
              <span className="hero-badge">{cuenta.moneda}</span>
              <span className="hero-meta-text">{cuenta.tipo}</span>
            </div>
          </div>

          <div className="hero-balance-block">
            <span className="hero-eyebrow">Saldo actual</span>
            <p className="hero-amount">
              {formatearMontoLocal(
                detalleCuenta.saldoActual,
                obtenerSimbolo(cuenta.moneda),
              )}
            </p>
          </div>
        </div>
      </section>

      {(errorAccion || errorDetalle) && !formMovimiento && (
        <div className="error-alert" role="alert">
          Revisa el campo «{(errorAccion ?? errorDetalle)?.campo}»:{" "}
          {(errorAccion ?? errorDetalle)?.mensaje}
        </div>
      )}

      {/* Composición del saldo */}
      <section className="section-block">
        <h2 className="section-title">Composición del saldo</h2>
        <div className="subtotals-grid">
          <div className="subtotal-card">
            <span className="subtotal-label">Saldo inicial</span>
            <div className="subtotal-amount">
              {formatearMontoLocal(
                detalleCuenta.composicion.inicial,
                obtenerSimbolo(cuenta.moneda),
              )}
            </div>
          </div>
          <div className="subtotal-card">
            <span className="subtotal-label">Total ingresos</span>
            <div className="subtotal-amount amount-positive">
              {formatearMontoLocal(
                detalleCuenta.composicion.ingresos,
                obtenerSimbolo(cuenta.moneda),
                true,
              )}
            </div>
          </div>
          <div className="subtotal-card">
            <span className="subtotal-label">Total gastos</span>
            <div className="subtotal-amount amount-negative">
              {formatearMontoLocal(
                `-${detalleCuenta.composicion.gastos}`,
                obtenerSimbolo(cuenta.moneda),
              )}
            </div>
          </div>
          <div className="subtotal-card">
            <span className="subtotal-label">Total ajustes</span>
            <div className="subtotal-amount amount-adjust">
              {formatearMontoLocal(
                detalleCuenta.composicion.ajustes,
                obtenerSimbolo(cuenta.moneda),
                true,
              )}
            </div>
          </div>
        </div>
      </section>

      {/* Botones de Acción de Movimientos */}
      <div className="section-header-bar">
        <h2 className="section-title">
          Historial de movimientos ({detalleCuenta.movimientos.length})
        </h2>
        <div className="acciones-grupo">
          <button
            type="button"
            onClick={() => void abrirFormularioMovimiento("gasto")}
            className="btn btn-danger btn-sm"
          >
            − Registrar gasto
          </button>
          <button
            type="button"
            onClick={() => void abrirFormularioMovimiento("ingreso")}
            className="btn btn-success btn-sm"
          >
            + Registrar ingreso
          </button>
        </div>
      </div>

      {/* Formulario Registrar Gasto / Ingreso */}
      {formMovimiento && (
        <FormularioMovimiento
          key={`${cuenta.id}-${formMovimiento.tipo}-${formMovimiento.fecha}`}
          cuenta={cuenta}
          decimales={
            monedas.find((m) => m.codigo === cuenta.moneda)?.decimales ?? 2
          }
          detalleCuenta={detalleCuenta}
          tipoInicial={formMovimiento.tipo}
          fechaInicial={formMovimiento.fecha}
          categorias={categorias}
          onActualizarCategorias={setCategorias}
          onGuardado={async (resultado) => {
            setEstadoDetalle({
              cuentaId,
              versionSync,
              datos: resultado,
              error: null,
            });
            setAvisosPresupuesto(resultado.avisosPresupuesto ?? []);
            setFormMovimiento(null);
            await cargarDatos();
          }}
          onCancelar={() => setFormMovimiento(null)}
        />
      )}

      {/* Formulario de Corrección de Movimiento (RF-LIB-06) */}
      {movimientoACorregir && (
        <FormularioCorreccion
          key={movimientoACorregir.id}
          cuentaId={cuenta.id}
          monedaCuenta={cuenta.moneda}
          decimales={
            monedas.find((m) => m.codigo === cuenta.moneda)?.decimales ?? 2
          }
          movimiento={movimientoACorregir}
          onCorregido={async (nuevoDetalle) => {
            setEstadoDetalle({
              cuentaId,
              versionSync,
              datos: nuevoDetalle,
              error: null,
            });
            setMovimientoACorregir(null);
            await cargarDatos();
          }}
          onCancelar={() => setMovimientoACorregir(null)}
        />
      )}

      {/* Lista de Movimientos */}
      <section className="lista-movimientos">
        {detalleCuenta.movimientos.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">Sin movimientos aún</p>
            <p className="empty-description">
              No hay movimientos registrados en esta cuenta.
            </p>
          </div>
        ) : (
          <div className="accounts-list">
            {detalleCuenta.movimientos.map((mov) => {
              const esPositivo = !mov.monto.startsWith("-");
              const claseMonto = mov.esAjuste
                ? "amount-adjust"
                : esPositivo
                  ? "amount-positive"
                  : "amount-negative";
              const claseIcono = mov.esAjuste
                ? "movement-icon-adjust"
                : esPositivo
                  ? "movement-icon-positive"
                  : "movement-icon-negative";
              const simboloIcono = mov.esAjuste ? "⇄" : esPositivo ? "↑" : "↓";
              return (
                <article key={mov.id} className="account-card">
                  <div className="account-card-leading">
                    <span
                      className={`movement-icon ${claseIcono}`}
                      aria-hidden="true"
                    >
                      {simboloIcono}
                    </span>
                    <div className="account-card-info">
                      <div className="account-name-row">
                        <span className="account-name">{mov.categoria}</span>
                        <span className="badge badge-uppercase">
                          {mov.tipo}
                        </span>
                        {mov.corregido && (
                          <span className="badge badge-corregido">
                            Corregido (vigente:{" "}
                            {formatearMontoLocal(
                              mov.montoVigente,
                              obtenerSimbolo(cuenta.moneda),
                            )}
                            )
                          </span>
                        )}
                        {mov.esAjuste && (
                          <span className="badge badge-ajuste">
                            Ajuste de #{mov.referenciaId?.slice(0, 8)}
                          </span>
                        )}
                        {mov.esGastoDeGrupo && (
                          <span className="badge badge-grupo">
                            Gasto de grupo
                          </span>
                        )}
                      </div>
                      <p className="account-meta text-normal">
                        Fecha: {formatearFecha(mov.fecha)}
                        {mov.nota ? ` • ${mov.nota}` : ""} • ID: #
                        {mov.id.slice(0, 8)}
                      </p>
                    </div>
                  </div>

                  <div className="movement-right">
                    <div className="account-balance-box">
                      <span className={`account-balance-value ${claseMonto}`}>
                        {formatearMontoLocal(
                          mov.monto,
                          obtenerSimbolo(cuenta.moneda),
                          true,
                        )}
                      </span>
                    </div>

                    {/* Solo los movimientos originales se pueden corregir (INV-04) */}
                    {!mov.esAjuste && !mov.esGastoDeGrupo && (
                      <button
                        type="button"
                        onClick={() => {
                          setFormMovimiento(null);
                          setMovimientoACorregir(mov);
                        }}
                        className="btn btn-secondary btn-xs"
                      >
                        Corregir
                      </button>
                    )}
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>
    </main>
  );
}
