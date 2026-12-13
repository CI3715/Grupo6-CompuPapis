"use client";

import Link from "next/link";
import { useState } from "react";

import { useAppContext } from "@/app/AppProvider";
import DiagnosticoLibro from "@/components/ui/DiagnosticoLibro";
import FormularioNuevaCuenta from "@/features/cuentas/FormularioNuevaCuenta";
import IconoTipoCuenta from "@/features/cuentas/IconoTipoCuenta";
import { formatearMontoLocal } from "@/lib/money";
import { rutaDetalleCuenta } from "@/lib/rutas";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

export default function ListaCuentas() {
  const {
    resumen,
    monedas,
    errorDatos,
    setErrorDatos,
    cargarDatos,
    obtenerSimbolo,
    irAPantalla,
  } = useAppContext();

  const [mostrarFormulario, setMostrarFormulario] = useState(false);

  return (
    <main className="page-view">
      {/* Tarjeta Hero Resumen de Cuentas estilo Cashea */}
      <section className="hero-card" aria-label="Resumen general de cuentas">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">Mis cuentas</h1>
            <p className="hero-subtitle">
              {resumen.cuentas.length === 0
                ? "Crea tu primera cuenta para empezar a controlar tus saldos."
                : `${resumen.cuentas.length} ${resumen.cuentas.length === 1 ? "cuenta registrada" : "cuentas registradas"} en este dispositivo`}
            </p>
          </div>
          <button
            type="button"
            onClick={() => {
              setErrorDatos(null);
              setMostrarFormulario((prev) => !prev);
            }}
            className="btn btn-hero"
          >
            {mostrarFormulario ? "Cancelar" : "+ Nueva cuenta"}
          </button>
        </div>

        {resumen.subtotales.length > 0 && (
          <div className="hero-pills" aria-label="Subtotales por moneda">
            {resumen.subtotales.map((sub) => (
              <div key={sub.codigo} className="hero-chip">
                <span className="hero-chip-label">
                  <span>Subtotal</span>
                  <span>{sub.codigo}</span>
                </span>
                <span className="hero-chip-value">
                  {formatearMontoLocal(sub.subtotal, sub.simbolo)}
                </span>
              </div>
            ))}
          </div>
        )}
      </section>

      {errorDatos && !mostrarFormulario && (
        <div className="error-alert" role="alert">
          {errorDatos.mensaje}
        </div>
      )}
      {errorDatos?.campo === "almacenamiento" && !mostrarFormulario && (
        <DiagnosticoLibro onRespaldar={() => irAPantalla("respaldo")} />
      )}

      {mostrarFormulario && (
        <FormularioNuevaCuenta
          monedas={monedas}
          onCuentaCreada={async () => {
            setMostrarFormulario(false);
            await cargarDatos();
          }}
          onCancelar={() => {
            setErrorDatos(null);
            setMostrarFormulario(false);
          }}
        />
      )}

      <section className="section-block">
        <h2 className="section-title">
          Cuentas registradas ({resumen.cuentas.length})
        </h2>

        {resumen.cuentas.length === 0 ? (
          <div className="empty-state">
            <p className="empty-title">Todavía no tienes cuentas registradas</p>
            <p className="empty-description">
              Crea tu primera cuenta de efectivo, banco o billetera digital para
              empezar a llevar el control en este dispositivo.
            </p>
            <button
              type="button"
              onClick={() => setMostrarFormulario(true)}
              className="btn btn-primary"
            >
              Crear mi primera cuenta
            </button>
          </div>
        ) : (
          <div className="accounts-grid">
            {resumen.cuentas.map((c) => (
              <Link
                key={c.id}
                href={rutaDetalleCuenta(c.id)}
                className="account-card account-card-clickable"
              >
                <div className="account-card-leading">
                  <span className="account-avatar">
                    <IconoTipoCuenta tipo={c.tipo} />
                  </span>
                  <div className="account-card-info">
                    <div className="account-name-row">
                      <span className="account-name">{c.nombre}</span>
                      <span className={obtenerClaseBadgeMoneda(c.moneda)}>
                        {c.moneda}
                      </span>
                    </div>
                    <span className="account-meta">{c.tipo}</span>
                  </div>
                </div>
                <div className="account-balance-box">
                  <span className="account-balance-label">Saldo actual</span>
                  <span className="account-balance-value">
                    {formatearMontoLocal(
                      c.saldo.cantidad,
                      obtenerSimbolo(c.moneda),
                    )}
                  </span>
                </div>
              </Link>
            ))}
          </div>
        )}
      </section>
    </main>
  );
}
