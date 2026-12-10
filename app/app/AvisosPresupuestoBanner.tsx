"use client";

import { formatearMontoLocal } from "@/lib/money";
import { tituloAvisoPresupuesto } from "@/lib/presupuestos";
import type { AvisoPresupuesto } from "@/lib/tipos";

interface AvisosPresupuestoBannerProps {
  avisos: AvisoPresupuesto[];
  obtenerSimbolo: (codigo: string) => string;
  onVerPresupuestos: () => void;
  onCerrar: () => void;
}

export default function AvisosPresupuestoBanner({
  avisos,
  obtenerSimbolo,
  onVerPresupuestos,
  onCerrar,
}: AvisosPresupuestoBannerProps) {
  if (avisos.length === 0) return null;

  return (
    <section
      className="budget-alerts-stack"
      aria-label="Avisos de presupuesto"
      role="status"
      aria-live="polite"
    >
      {avisos.map((aviso) => {
        const esExcedido = aviso.tipo === "excedido";
        return (
          <div
            key={`${aviso.categoriaId}-${aviso.mes}-${aviso.tipo}`}
            className={`budget-alert-banner ${esExcedido ? "budget-alert-excedido" : "budget-alert-cerca"}`}
          >
            <div className="budget-alert-content">
              <div className="account-name-row">
                <strong className="budget-alert-title">
                  {tituloAvisoPresupuesto(aviso)}
                </strong>
                <span
                  className={
                    esExcedido ? "badge badge-excedido" : "badge badge-cerca"
                  }
                >
                  {aviso.porcentajeMostrado}%
                </span>
              </div>
              <p className="budget-alert-message">{aviso.mensaje}</p>
              {esExcedido && aviso.montoExcedido && (
                <p className="budget-alert-detail">
                  Excedido por{" "}
                  <strong>
                    {formatearMontoLocal(
                      aviso.montoExcedido.cantidad,
                      obtenerSimbolo(aviso.montoExcedido.moneda),
                    )}
                  </strong>{" "}
                  (gasto registrado sin bloqueo).
                </p>
              )}
            </div>

            <div className="budget-alert-actions">
              <button
                type="button"
                className="btn btn-secondary btn-xs"
                onClick={onVerPresupuestos}
              >
                Ver presupuestos
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-xs"
                onClick={onCerrar}
              >
                Entendido
              </button>
            </div>
          </div>
        );
      })}
    </section>
  );
}
