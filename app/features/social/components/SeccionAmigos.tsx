"use client";

import estilos from "../Social.module.css";

import { useState } from "react";
import type { Amistades, Usuario } from "@/features/social/types";

interface Props {
  amistades: Amistades | null;
  cargandoInicial: boolean;
  ocupado: boolean;
  onBuscarUsuario: (usuario: string) => Promise<Usuario>;
  onInvitarAmistad: (nombreUsuario: string) => Promise<void>;
  onEliminarAmistad: (id: string) => Promise<void>;
  onResponderAmistad: (id: string, aceptar: boolean) => Promise<void>;
}

export default function SeccionAmigos({
  amistades,
  cargandoInicial,
  ocupado,
  onBuscarUsuario,
  onInvitarAmistad,
  onEliminarAmistad,
  onResponderAmistad,
}: Props) {
  const [busqueda, setBusqueda] = useState("");
  const [encontrado, setEncontrado] = useState<Usuario | null>(null);

  return (
    <div className="social-grid">
      <section className="form-card social-wide">
        <h2 className="form-title">Buscar amigos</h2>
        <p className="social-muted">Busca el nombre de usuario exacto.</p>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void onBuscarUsuario(busqueda.trim())
              .then((usuario) => setEncontrado(usuario))
              .catch(() => undefined);
          }}
        >
          <label className="form-label" htmlFor="buscar-amigo">
            Nombre de usuario
          </label>
          <div className="social-inline">
            <input
              id="buscar-amigo"
              className="form-control"
              disabled={ocupado}
              value={busqueda}
              onChange={(e) => {
                setBusqueda(e.target.value);
                setEncontrado(null);
              }}
              required
            />
            <button className="btn btn-primary" disabled={ocupado}>
              Buscar
            </button>
          </div>
        </form>
        {encontrado && (
          <div className="social-row">
            <div>
              <strong>{encontrado.nombre_visible}</strong>
              <p className="social-muted">@{encontrado.nombre_usuario}</p>
            </div>
            <button
              type="button"
              className="btn btn-secondary"
              disabled={ocupado}
              onClick={() => {
                void onInvitarAmistad(encontrado.nombre_usuario)
                  .then(() => setEncontrado(null))
                  .catch(() => undefined);
              }}
            >
              Invitar
            </button>
          </div>
        )}
      </section>

      <section className="form-card social-wide">
        <h2 className="form-title">Mis amigos</h2>
        {!amistades ? (
          <p className="social-muted">
            {cargandoInicial
              ? "Cargando amistades…"
              : "No se pudieron cargar las amistades."}
          </p>
        ) : amistades.amigos.length === 0 ? (
          <p className="social-muted">Aún no tienes amigos agregados.</p>
        ) : (
          amistades.amigos.map((a) => (
            <div className="social-row" key={a.id}>
              <div>
                <strong>{a.nombre_visible}</strong>
                <p className="social-muted">@{a.nombre_usuario}</p>
              </div>
              <button
                type="button"
                className="btn btn-danger"
                disabled={ocupado}
                onClick={() => void onEliminarAmistad(a.id)}
              >
                Eliminar
              </button>
            </div>
          ))
        )}
      </section>

      <div className="social-wide grid grid-cols-1 md:grid-cols-2 gap-4.5 items-stretch">
        <section className="form-card">
          <h2 className="form-title">Solicitudes recibidas</h2>
          {cargandoInicial ? (
            <p className="social-muted">Cargando solicitudes…</p>
          ) : !amistades ? (
            <p className="social-muted">
              No se pudieron cargar las solicitudes.
            </p>
          ) : amistades.recibidas.length ? (
            amistades.recibidas.map((s) => (
              <div className="social-row" key={s.id}>
                <span>
                  {s.nombre_visible}{" "}
                  <span className="social-muted">@{s.nombre_usuario}</span>
                </span>
                <div className={`social-actions ${estilos.actionsColumna}`}>
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={ocupado}
                    onClick={() => void onResponderAmistad(s.id, true)}
                  >
                    Aceptar
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    disabled={ocupado}
                    onClick={() => void onResponderAmistad(s.id, false)}
                  >
                    Rechazar
                  </button>
                </div>
              </div>
            ))
          ) : (
            <p className="social-muted">No tienes solicitudes recibidas.</p>
          )}
        </section>

        <section className="form-card">
          <h2 className="form-title">Solicitudes enviadas</h2>
          {cargandoInicial ? (
            <p className="social-muted">Cargando solicitudes…</p>
          ) : !amistades ? (
            <p className="social-muted">
              No se pudieron cargar las solicitudes.
            </p>
          ) : amistades.enviadas.length ? (
            amistades.enviadas.map((s) => (
              <div className="social-row" key={s.id}>
                <span>
                  {s.nombre_visible}{" "}
                  <span className="social-muted">@{s.nombre_usuario}</span>
                </span>
                <span className="social-muted">Pendiente</span>
              </div>
            ))
          ) : (
            <p className="social-muted">No tienes solicitudes pendientes.</p>
          )}
        </section>
      </div>
    </div>
  );
}
