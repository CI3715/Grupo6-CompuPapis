"use client";

import { useState } from "react";

import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import { llamarSocial, type Grupos } from "./tipos";

interface SeccionGruposListaProps {
  grupos: Grupos | null;
  cargandoInicial: boolean;
  ocupado: boolean;
  ejecutar: (accion: () => Promise<void>, mensaje?: string) => Promise<void>;
  recargar: () => Promise<void>;
  onAbrirGrupo: (id: string) => Promise<void>;
}

export default function SeccionGruposLista({
  grupos,
  cargandoInicial,
  ocupado,
  ejecutar,
  recargar,
  onAbrirGrupo,
}: SeccionGruposListaProps) {
  const [nombre, setNombre] = useState("");
  const [descripcion, setDescripcion] = useState("");
  const [actividad, setActividad] = useState("");
  const [moneda, setMoneda] = useState("USD");

  return (
    <div className="social-grid">
      <section className="form-card">
        <h2 className="form-title">Crear grupo</h2>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void ejecutar(async () => {
              await llamarSocial("crear_grupo", {
                nombre: nombre.trim(),
                descripcion: descripcion.trim() || null,
                actividad: actividad.trim() || null,
                moneda,
              });
              setNombre("");
              setDescripcion("");
              setActividad("");
              await recargar();
            }, "Grupo creado.");
          }}
        >
          <label className="form-label" htmlFor="nombre-grupo">
            Nombre
          </label>
          <input
            id="nombre-grupo"
            className="form-control"
            value={nombre}
            required
            onChange={(e) => setNombre(e.target.value)}
          />
          <label
            className="form-label social-label"
            htmlFor="descripcion-grupo"
          >
            Descripción (opcional)
          </label>
          <input
            id="descripcion-grupo"
            className="form-control"
            value={descripcion}
            onChange={(e) => setDescripcion(e.target.value)}
          />
          <label className="form-label social-label" htmlFor="actividad-grupo">
            Fecha o actividad (opcional)
          </label>
          <input
            id="actividad-grupo"
            className="form-control"
            placeholder="Por ejemplo, viaje en marzo"
            value={actividad}
            onChange={(e) => setActividad(e.target.value)}
          />
          <label className="form-label social-label" htmlFor="moneda-grupo">
            Moneda (código de tres letras)
          </label>
          <input
            id="moneda-grupo"
            className="form-control"
            value={moneda}
            required
            pattern="[A-Z]{3}"
            maxLength={3}
            onChange={(e) => setMoneda(e.target.value.toUpperCase())}
          />
          <button
            className="btn btn-primary social-submit"
            disabled={ocupado}
          >
            Crear grupo
          </button>
        </form>
      </section>

      <section className="form-card">
        <h2 className="form-title">Mis grupos</h2>
        {!grupos ? (
          <p className="social-muted">
            {cargandoInicial
              ? "Cargando grupos…"
              : "No se pudieron cargar los grupos."}
          </p>
        ) : grupos.grupos.length ? (
          grupos.grupos.map((g) => (
            <div className="social-row" key={g.id}>
              <div>
                <div className="account-name-row">
                  <strong>{g.nombre}</strong>
                  <span className={obtenerClaseBadgeMoneda(g.moneda)}>
                    {g.moneda}
                  </span>
                </div>
                <p className="social-muted">
                  {g.es_admin ? "Administrador" : "Miembro"}
                </p>
              </div>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                disabled={ocupado}
                onClick={() => void ejecutar(() => onAbrirGrupo(g.id))}
              >
                Ver grupo
              </button>
            </div>
          ))
        ) : (
          <p className="social-muted">Todavía no perteneces a ningún grupo.</p>
        )}
      </section>

      <section className="form-card social-wide">
        <h2 className="form-title">Invitaciones a grupos</h2>
        {cargandoInicial ? (
          <p className="social-muted">Cargando invitaciones…</p>
        ) : !grupos ? (
          <p className="social-muted">
            No se pudieron cargar las invitaciones.
          </p>
        ) : grupos.invitaciones.length ? (
          grupos.invitaciones.map((g) => (
            <div className="social-row" key={g.id}>
              <div>
                <strong>{g.nombre}</strong>
                <p className="social-muted">{g.moneda}</p>
              </div>
              <div className="social-actions">
                <button
                  className="btn btn-primary"
                  disabled={ocupado}
                  onClick={() =>
                    void ejecutar(async () => {
                      await llamarSocial("responder_grupo", {
                        id: g.id,
                        aceptar: true,
                      });
                      await recargar();
                    }, "Invitación aceptada.")
                  }
                >
                  Aceptar
                </button>
                <button
                  className="btn btn-ghost"
                  disabled={ocupado}
                  onClick={() =>
                    void ejecutar(async () => {
                      await llamarSocial("responder_grupo", {
                        id: g.id,
                        aceptar: false,
                      });
                      await recargar();
                    }, "Invitación rechazada.")
                  }
                >
                  Rechazar
                </button>
              </div>
            </div>
          ))
        ) : (
          <p className="social-muted">No tienes invitaciones pendientes.</p>
        )}
      </section>
    </div>
  );
}
