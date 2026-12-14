"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import type { ErrorDominio, Moneda, PropsPantalla, Tasa } from "@/lib/tipos";
import { formatearFecha, normalizarError } from "@/lib/utilidades";
import GraficaHistorialTasas from "@/features/tasas/GraficaHistorialTasas";
import FormularioTasa from "@/app/FormularioTasa";

export default function PantallaTasas({ onIr }: PropsPantalla) {
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [tasas, setTasas] = useState<Tasa[]>([]);
  const [error, setError] = useState<ErrorDominio | null>(null);

  const [mostrarFormTasa, setMostrarFormTasa] = useState(false);
  const [tasaParaCorregir, setTasaParaCorregir] = useState<Tasa | null>(null);

  const [fecha, setFecha] = useState("");

  const cargarTasas = async () => {
    try {
      setTasas(await invoke<Tasa[]>("listar_tasas"));
    } catch (err: unknown) {
      setError(normalizarError(err));
    }
  };

  // Las monedas y las tasas se cargan por separado: si una falla, la otra sigue funcionando.
  useEffect(() => {
    let activo = true;
    invoke<Moneda[]>("listar_monedas")
      .then((lista) => {
        if (activo) setMonedas(lista);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    invoke<Tasa[]>("listar_tasas")
      .then((lista) => {
        if (activo) setTasas(lista);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, []);

  const abrirFormTasa = async () => {
    try {
      setFecha(await invoke<string>("fecha_local_actual"));
    } catch (err: unknown) {
      setError(normalizarError(err));
      return;
    }
    setTasaParaCorregir(null);
    setMostrarFormTasa(true);
  };

  const eliminarTasa = async (tasaId: string) => {
    setError(null);
    try {
      await invoke("eliminar_tasa", { tasaId });
      if (tasaParaCorregir?.id === tasaId) {
        setMostrarFormTasa(false);
        setTasaParaCorregir(null);
      }
      await cargarTasas();
    } catch (err: unknown) {
      setError(normalizarError(err));
    }
  };

  const grupos = tasas.reduce<Record<string, Tasa[]>>((acc, t) => {
    (acc[`${t.origen} → ${t.destino}`] ??= []).push(t);
    return acc;
  }, {});

  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Resumen de tasas de cambio">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">Tasas de cambio</h1>
            <p className="hero-subtitle">
              {tasas.length === 0
                ? "Registra tasas de cambio para consolidar tu patrimonio."
                : `${tasas.length} ${tasas.length === 1 ? "tasa registrada" : "tasas registradas"} en ${Object.keys(grupos).length} ${Object.keys(grupos).length === 1 ? "par" : "pares"}`}
            </p>
          </div>
          <div className="acciones-grupo">
            <button
              type="button"
              className="btn btn-hero btn-sm"
              onClick={abrirFormTasa}
            >
              + Nueva tasa
            </button>
            <button
              type="button"
              className="btn btn-hero btn-sm"
              onClick={onIr}
            >
              Patrimonio →
            </button>
          </div>
        </div>
      </section>

      {error && (
        <div className="error-alert" role="alert">
          {error.mensaje}
        </div>
      )}

      {mostrarFormTasa && (
        <FormularioTasa
          key={tasaParaCorregir?.id ?? "nueva"}
          monedas={monedas}
          titulo={tasaParaCorregir ? "Corregir tasa de cambio" : undefined}
          valoresIniciales={
            tasaParaCorregir
              ? {
                  origen: tasaParaCorregir.origen,
                  destino: tasaParaCorregir.destino,
                  valor: tasaParaCorregir.valor,
                  vigenteDesde:
                    tasaParaCorregir.vigenteDesde ?? tasaParaCorregir.fecha,
                  vigenteHasta: tasaParaCorregir.vigenteHasta ?? "",
                  fuente: tasaParaCorregir.fuente,
                }
              : { vigenteDesde: fecha }
          }
          avisoCorreccion={Boolean(tasaParaCorregir)}
          onCancelar={() => {
            setMostrarFormTasa(false);
            setTasaParaCorregir(null);
          }}
          onGuardado={async () => {
            setMostrarFormTasa(false);
            setTasaParaCorregir(null);
            await cargarTasas();
          }}
        />
      )}

      {tasas.length > 0 && (
        <GraficaHistorialTasas
          key={tasas.map((t) => t.id).join(",")}
          grupos={grupos}
        />
      )}

      {tasas.length === 0 ? (
        <div className="empty-state">
          <p className="empty-title">Todavía no hay tasas registradas</p>
          <p className="empty-description">
            Registra una tasa con su fecha y fuente para poder consolidar tu
            patrimonio en una sola moneda.
          </p>
        </div>
      ) : (
        Object.entries(grupos).map(([par, lista]) => (
          <section key={par} className="section-block">
            <h2 className="section-title">{par}</h2>
            <div className="accounts-list">
              {lista.map((t) => (
                <article key={t.id} className="account-card">
                  <div className="account-card-info">
                    <div className="account-name-row">
                      <span className="account-name">
                        1 {t.origen} = {t.valor} {t.destino}
                      </span>
                    </div>
                    <p className="account-meta text-normal">
                      Vigencia: {formatearFecha(t.vigenteDesde ?? t.fecha)}
                      {t.vigenteHasta
                        ? ` al ${formatearFecha(t.vigenteHasta)}`
                        : " en adelante"}{" "}
                      • Fuente: {t.fuente}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => {
                        setTasaParaCorregir(t);
                        setMostrarFormTasa(true);
                      }}
                    >
                      Corregir
                    </button>
                    <button
                      type="button"
                      className="btn btn-danger btn-sm"
                      onClick={() => eliminarTasa(t.id)}
                    >
                      Eliminar
                    </button>
                  </div>
                </article>
              ))}
            </div>
          </section>
        ))
      )}
    </main>
  );
}
