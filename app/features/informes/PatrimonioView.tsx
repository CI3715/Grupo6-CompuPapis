"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

import FormularioTasa from "@/app/FormularioTasa";
import { GraficaBarras } from "@/features/informes/graficas";
import AlertaError from "@/components/ui/AlertaError";
import EstadoCarga from "@/components/ui/EstadoCarga";
import SelectorFecha from "@/components/ui/SelectorFecha";
import { aplicarFiltroCuenta } from "@/lib/informes";
import { formatearMontoLocal } from "@/lib/money";
import type {
  ErrorDominio,
  Moneda,
  Patrimonio,
  PropsPantalla,
  TasaUsada,
} from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  formatearFecha,
  normalizarError,
  obtenerClaseBadgeMoneda,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";

import FormularioNuevaMoneda from "./FormularioNuevaMoneda";

let monedasCache: Moneda[] = [];
const patrimonioCache = new Map<string, Patrimonio>();

export default function PatrimonioView({
  onIr,
  embebido = false,
  fechaConsulta,
  cuentaId = null,
  extra,
  despuesDelHero,
  onBaseCambiada,
}: PropsPantalla & {
  embebido?: boolean;
  fechaConsulta?: string;
  cuentaId?: string | null;
  extra?: React.ReactNode;
  despuesDelHero?: React.ReactNode;
  onBaseCambiada?: () => void;
}) {
  const [monedas, setMonedas] = useState<Moneda[]>(() => monedasCache);
  const [fechaInicial] = useState(obtenerFechaLocalInicial);
  const [hoy, setHoy] = useState(fechaInicial);
  const [fecha, setFecha] = useState(fechaInicial);
  const fechaEfectiva = fechaConsulta ?? fecha;
  const [version, setVersion] = useState(0);
  const [resultado, setResultado] = useState<{
    fecha: string;
    version: number;
    valor: Patrimonio;
  } | null>(() => {
    const fechaIni = fechaConsulta ?? fechaInicial;
    const cacheado = fechaIni ? patrimonioCache.get(fechaIni) : undefined;
    return cacheado ? { fecha: fechaIni, version: 0, valor: cacheado } : null;
  });
  const [cambiandoBase, setCambiandoBase] = useState(false);
  const patrimonio =
    !cambiandoBase &&
    resultado?.fecha === fechaEfectiva &&
    resultado.version === version
      ? resultado.valor
      : null;
  const [monedaBase, setMonedaBase] = useState(() => {
    const fechaIni = fechaConsulta ?? fechaInicial;
    return (
      (fechaIni ? patrimonioCache.get(fechaIni)?.monedaBase : undefined) ??
      "USD"
    );
  });
  const baseElegida = useRef(false);
  const [error, setError] = useState<ErrorDominio | null>(null);

  const [mostrarFormMoneda, setMostrarFormMoneda] = useState(false);
  const [codigo, setCodigo] = useState("");
  const [nombreMoneda, setNombreMoneda] = useState("");
  const [simboloMoneda, setSimboloMoneda] = useState("");
  const [decimales, setDecimales] = useState("2");
  const [errorMoneda, setErrorMoneda] = useState<ErrorDominio | null>(null);
  const [tasaFaltanteForm, setTasaFaltanteForm] = useState<{
    origen: string;
    destino: string;
  } | null>(null);

  useEffect(() => {
    let activo = true;
    invoke<Moneda[]>("listar_monedas")
      .then((lista) => {
        if (!activo) return;
        monedasCache = lista;
        setMonedas(lista);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    invoke<string>("fecha_local_actual")
      .then((fechaHoy) => {
        if (!activo) return;
        actualizarFechaLocalCache(fechaHoy);
        setHoy((prev) => (prev === fechaHoy ? prev : fechaHoy));
        setFecha((prev) =>
          prev === "" || prev === fechaInicial ? fechaHoy : prev,
        );
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [fechaInicial]);

  useEffect(() => {
    if (!fechaEfectiva) return;
    let activo = true;
    invoke<Patrimonio>("consultar_patrimonio", { fecha: fechaEfectiva })
      .then((p) => {
        if (!activo) return;
        patrimonioCache.set(fechaEfectiva, p);
        setResultado({ fecha: fechaEfectiva, version, valor: p });
        if (!baseElegida.current) setMonedaBase(p.monedaBase);
        setError(null);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [fechaEfectiva, version]);

  const cambiarBase = async (nueva: string) => {
    if (nueva === monedaBase || cambiandoBase) return;
    setCambiandoBase(true);
    try {
      await invoke("cambiar_moneda_base", { codigo: nueva });
      patrimonioCache.clear();
      baseElegida.current = true;
      setMonedaBase(nueva);
      setError(null);
      setVersion((v) => v + 1);
      onBaseCambiada?.();
    } catch (err: unknown) {
      setError(normalizarError(err));
    } finally {
      setCambiandoBase(false);
    }
  };

  const abrirFormMoneda = () => {
    setCodigo("");
    setNombreMoneda("");
    setSimboloMoneda("");
    setDecimales("2");
    setErrorMoneda(null);
    setMostrarFormMoneda(true);
  };

  const manejarCrearMoneda = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMoneda(null);
    if (!/^[0-8]$/.test(decimales)) {
      setErrorMoneda({
        campo: "decimales",
        mensaje: "Indica entre 0 y 8 decimales.",
      });
      return;
    }
    try {
      await invoke("crear_moneda", {
        codigo,
        nombre: nombreMoneda,
        simbolo: simboloMoneda,
        decimales,
      });
      setMostrarFormMoneda(false);
      const listaActualizada = await invoke<Moneda[]>("listar_monedas");
      monedasCache = listaActualizada;
      setMonedas(listaActualizada);
    } catch (err: unknown) {
      setErrorMoneda(normalizarError(err));
    }
  };

  const conversionDisponible = patrimonio !== null;
  const base = patrimonio?.monedaBase ?? monedaBase;

  const obtenerSimbolo = (cod: string) =>
    monedas.find((m) => m.codigo === cod)?.simbolo ?? cod;

  const decimalesDe = (cod: string) => {
    const d = monedas.find((m) => m.codigo === cod)?.decimales;
    return d === undefined ? undefined : Number(d);
  };

  const { filas, subtotales, faltantes, total, consolidado, filtrada } =
    aplicarFiltroCuenta(
      patrimonio,
      embebido ? cuentaId : null,
      base,
      obtenerSimbolo,
    );

  const textoTasa = (
    moneda: string,
    tasa: TasaUsada | null | undefined,
    inversa: boolean | undefined,
  ) => {
    if (moneda === base) return "Moneda base";
    if (!conversionDisponible) return "Pendiente";
    if (!tasa) return "Falta tasa";
    return `1 ${tasa.origen} = ${tasa.valor} ${tasa.destino}${inversa ? " (inversa)" : ""} • ${formatearFecha(tasa.fecha)} • ${tasa.fuente}`;
  };

  const textoEnBase = (
    moneda: string,
    monto: string,
    enBase: string | null | undefined,
  ) => {
    if (moneda === base)
      return formatearMontoLocal(monto, obtenerSimbolo(base));
    if (enBase === null || enBase === undefined) return "—";
    return formatearMontoLocal(
      enBase,
      obtenerSimbolo(base),
      false,
      decimalesDe(base),
    );
  };

  const Contenedor = embebido ? "div" : "main";
  return (
    <Contenedor className={embebido ? undefined : "page-view"}>
      <section className="hero-card" aria-label="Total consolidado">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Patrimonio</span>
            <h1 className="hero-title">Total consolidado</h1>
            <div className="hero-meta-row">
              <span className="hero-badge">{base}</span>
              <span className="hero-meta-text" suppressHydrationWarning>
                {fechaEfectiva
                  ? `Al ${formatearFecha(fechaEfectiva)}`
                  : "Fecha actual"}
              </span>
            </div>
          </div>
          <div className="hero-balance-block">
            <span className="hero-eyebrow">Patrimonio en {base}</span>
            <p className="hero-amount">
              {consolidado
                ? formatearMontoLocal(total ?? "0", obtenerSimbolo(base))
                : "—"}
            </p>
          </div>
        </div>
        <div className="hero-pills hero-pills-end">
          <button
            type="button"
            className="btn btn-hero btn-sm"
            onClick={abrirFormMoneda}
          >
            + Nueva moneda
          </button>
          <button type="button" className="btn btn-hero btn-sm" onClick={onIr}>
            Tasas de cambio →
          </button>
        </div>
      </section>

      {despuesDelHero}

      {error && (
        <AlertaError
          error={error.mensaje}
          onReintentar={() => setVersion((v) => v + 1)}
        />
      )}

      <section className="form-card" aria-label="Filtros de patrimonio">
        <div className="form-row form-row-flush">
          <div>
            <label className="form-label" htmlFor="patrimonio-moneda-base">
              Moneda base
            </label>
            <select
              id="patrimonio-moneda-base"
              value={monedaBase}
              disabled={cambiandoBase}
              onChange={(e) => void cambiarBase(e.target.value)}
              className="form-control"
            >
              {monedas.map((m) => (
                <option key={m.codigo} value={m.codigo}>
                  {m.codigo} ({m.simbolo})
                </option>
              ))}
            </select>
          </div>
          {!embebido && (
            <div>
              <label className="form-label" htmlFor="patrimonio-fecha">
                Fecha de consulta
              </label>
              <SelectorFecha
                id="patrimonio-fecha"
                value={fecha}
                max={hoy || undefined}
                required
                onChange={setFecha}
              />
            </div>
          )}
        </div>

        {mostrarFormMoneda && (
          <FormularioNuevaMoneda
            codigo={codigo}
            nombre={nombreMoneda}
            simbolo={simboloMoneda}
            decimales={decimales}
            error={errorMoneda}
            onCambiarCodigo={setCodigo}
            onCambiarNombre={setNombreMoneda}
            onCambiarSimbolo={setSimboloMoneda}
            onCambiarDecimales={setDecimales}
            onCancelar={() => setMostrarFormMoneda(false)}
            onSubmit={(e) => void manejarCrearMoneda(e)}
          />
        )}
      </section>

      {patrimonio && !consolidado && (!filtrada || filas.length > 0) && (
        <div
          className="warning-alert"
          role="alert"
          aria-label="Tasas faltantes para consolidar patrimonio"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <strong>No se puede mostrar el total consolidado.</strong>
              {faltantes.map((f) => (
                <div
                  key={`${f.origen}-${f.destino}`}
                  className="flex flex-wrap items-center gap-2"
                >
                  <p>
                    Falta una tasa de {f.origen} a {f.destino} que esté vigente
                    el {formatearFecha(patrimonio.fecha)}.
                  </p>
                  {faltantes.length > 1 && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-xs"
                      onClick={() => setTasaFaltanteForm(f)}
                    >
                      Registrar {f.origen} → {f.destino}
                    </button>
                  )}
                </div>
              ))}
            </div>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() =>
                faltantes[0] ? setTasaFaltanteForm(faltantes[0]) : onIr()
              }
            >
              Registrar tasa faltante
            </button>
          </div>

          {tasaFaltanteForm && (
            <FormularioTasa
              monedas={monedas}
              titulo={`Registrar tasa faltante (${tasaFaltanteForm.origen} → ${tasaFaltanteForm.destino})`}
              valoresIniciales={{
                origen: tasaFaltanteForm.origen,
                destino: tasaFaltanteForm.destino,
                vigenteDesde: patrimonio.fecha,
              }}
              onCancelar={() => setTasaFaltanteForm(null)}
              onGuardado={() => {
                patrimonioCache.clear();
                setTasaFaltanteForm(null);
                setVersion((v) => v + 1);
                onBaseCambiada?.();
              }}
            />
          )}
        </div>
      )}

      {!patrimonio && !error && (
        <EstadoCarga mensaje="Consultando patrimonio consolidado…" />
      )}

      {embebido && patrimonio && (
        <section className="form-card" aria-label="Composición del patrimonio">
          <h2 className="section-title">Composición por cuenta en {base}</h2>
          {filas.length === 0 ? (
            <div className="empty-state">
              <p className="empty-title">Sin cuentas para mostrar</p>
            </div>
          ) : (
            <GraficaBarras
              titulo={`Composición del patrimonio en ${base}`}
              formatear={(v) =>
                formatearMontoLocal(
                  v,
                  obtenerSimbolo(base),
                  false,
                  decimalesDe(base),
                )
              }
              items={filas.map((f) => ({
                id: f.cuentaId,
                etiqueta: f.nombre,
                valor: f.moneda === base ? f.saldo : (f.enBase ?? null),
                detalle:
                  f.moneda === base
                    ? undefined
                    : `${formatearMontoLocal(f.saldo, obtenerSimbolo(f.moneda))} en ${f.moneda}`,
              }))}
            />
          )}
        </section>
      )}

      {extra}

      <section className="form-card" aria-label="Subtotales por moneda">
        <h2 className="section-title">Subtotales por moneda</h2>
        {subtotales.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">Sin subtotales para esta fecha</p>
            <p className="empty-description">
              Cuando registres cuentas con saldo aparecerá aquí el resumen por
              moneda con su conversión a {base}.
            </p>
          </div>
        ) : (
          <div className="subtotals-grid">
            {subtotales.map((sub) => (
              <div key={sub.codigo} className="subtotal-card">
                <div className="subtotal-header">
                  <span className="subtotal-label">Subtotal</span>
                  <span className={obtenerClaseBadgeMoneda(sub.codigo)}>
                    {sub.codigo}
                  </span>
                </div>
                <div className="subtotal-amount">
                  {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                </div>
                <p className="account-meta text-normal mt-sm">
                  {textoTasa(sub.codigo, sub.tasa, sub.inversa)}
                </p>
                <p className="subtotal-label mt-xs">
                  En {base}:{" "}
                  <strong>
                    {textoEnBase(sub.codigo, sub.subtotal, sub.enBase)}
                  </strong>
                </p>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="form-card">
        <h2 className="section-title">Cuentas ({filas.length})</h2>
        {filas.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">No hay cuentas registradas</p>
          </div>
        ) : (
          <div className="accounts-list">
            {filas.map((f) => (
              <article key={f.cuentaId} className="account-card">
                <div className="account-card-info">
                  <div className="account-name-row">
                    <h3 className="account-name">{f.nombre}</h3>
                    <span className={obtenerClaseBadgeMoneda(f.moneda)}>
                      {f.moneda}
                    </span>
                  </div>
                  <p className="account-meta text-normal">
                    {textoTasa(f.moneda, f.tasa, f.inversa)}
                  </p>
                </div>
                <div className="patrimonio-balances">
                  <div className="account-balance-box">
                    <span className="account-balance-label">Monto</span>
                    <span className="account-balance-value">
                      {formatearMontoLocal(f.saldo, obtenerSimbolo(f.moneda))}
                    </span>
                  </div>
                  <div className="account-balance-box">
                    <span className="account-balance-label">En {base}</span>
                    <span className="account-balance-value">
                      {textoEnBase(f.moneda, f.saldo, f.enBase)}
                    </span>
                  </div>
                </div>
              </article>
            ))}
          </div>
        )}
      </section>
    </Contenedor>
  );
}
