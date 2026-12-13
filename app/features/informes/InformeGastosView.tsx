"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import FormularioTasa from "@/app/FormularioTasa";
import AlertaError from "@/components/ui/AlertaError";
import EstadoCarga from "@/components/ui/EstadoCarga";
import { formatearMontoLocal } from "@/lib/money";
import { rangoMesEnCurso, validarRangoInforme } from "@/lib/presupuestos";
import type {
  Cuenta,
  ErrorDominio,
  InformeGastosPorCategoria,
  Moneda,
  ResumenCuentas,
  TasaFaltanteGasto,
} from "@/lib/tipos";
import {
  formatearFecha,
  normalizarError,
  obtenerClaseBadgeMoneda,
} from "@/lib/utilidades";

import FiltrosInformeGastos from "./FiltrosInformeGastos";
import GraficaDistribucionGastos from "./GraficaDistribucionGastos";
import styles from "./Informes.module.css";
import TarjetaCategoriaInforme from "./TarjetaCategoriaInforme";

interface InformeGastosViewProps {
  onIrPresupuestos: () => void;
  onIrTasas: () => void;
}

export default function InformeGastosView({
  onIrPresupuestos,
  onIrTasas,
}: InformeGastosViewProps) {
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

      <FiltrosInformeGastos
        desde={desde}
        hasta={hasta}
        maxFecha={rangoDefault?.hasta}
        cuentaId={cuentaId}
        cuentas={cuentas}
        cargando={cargando}
        tieneRangoDefault={Boolean(rangoDefault)}
        error={error}
        onCambiarDesde={setDesde}
        onCambiarHasta={setHasta}
        onCambiarCuenta={setCuentaId}
        onRestablecerMes={manejarRestablecerMes}
        onSubmit={manejarAplicarFiltros}
      />

      {error && (
        <AlertaError
          error={error}
          onReintentar={() => void consultarInforme(desde, hasta, cuentaId)}
        />
      )}

      {cargando && informe && (
        <EstadoCarga mensaje="Actualizando informe con los filtros seleccionados…" />
      )}

      {informe && informe.tasasFaltantes.length > 0 && (
        <section
          className={`${styles.missingRateBox} mb-4`}
          role="status"
          aria-label="Tasas de cambio faltantes en el informe"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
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
          <ul className="m-0 flex list-disc flex-col gap-1 pl-[18px]">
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
            <div className="flex flex-wrap items-center gap-2">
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

      {informe && !informe.presupuestosAplicables && (
        <div className="info-alert" role="status">
          El límite y estado de presupuesto se muestran cuando consultas un mes
          calendario completo para todas las cuentas.
        </div>
      )}

      {informe && informe.categorias.length > 0 && (
        <GraficaDistribucionGastos
          informe={informe}
          maximoCategoriaBase={maximoCategoriaBase}
          obtenerSimbolo={obtenerSimbolo}
        />
      )}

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
          <EstadoCarga mensaje="Generando informe de gastos…" />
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
          <div className="flex flex-col gap-3.5">
            {informe.categorias.map((cat) => (
              <TarjetaCategoriaInforme
                key={cat.categoriaId}
                categoria={cat}
                monedaBase={informe.monedaBase}
                obtenerSimbolo={obtenerSimbolo}
              />
            ))}
          </div>
        )}
      </section>
    </main>
  );
}
