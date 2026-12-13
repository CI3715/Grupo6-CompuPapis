"use client";

import { useState } from "react";

import {
  llamarSocial,
  type Amistades,
  type Usuario,
} from "./tipos";

interface SeccionAmigosProps {
  amistades: Amistades | null;
  cargandoInicial: boolean;
  ocupado: boolean;
  ejecutar: (accion: () => Promise<void>, mensaje?: string) => Promise<void>;
  recargar: () => Promise<void>;
}

export default function SeccionAmigos({
  amistades,
  cargandoInicial,
  ocupado,
  ejecutar,
  recargar,
}: SeccionAmigosProps) {
  const [busqueda, setBusqueda] = useState("");
  const [encontrado, setEncontrado] = useState<Usuario | null>(null);

  return (
    <div className="social-grid">
      <section className="form-card">
        <h2 className="form-title">Buscar amigos</h2>
        <p className="social-muted">Busca el nombre de usuario exacto.</p>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void ejecutar(async () => {
              setEncontrado(
                await llamarSocial<Usuario>("buscar_usuario", {
                  usuario: busqueda.trim(),
                }),
              );
            });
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
              className="btn btn-secondary"
              disabled={ocupado}
              onClick={() =>
                void ejecutar(async () => {
                  await llamarSocial("invitar_amistad", {
                    nombre_usuario: encontrado.nombre_usuario,
                  });
                  setEncontrado(null);
                  await recargar();
                }, "Solicitud enviada.")
              }
            >
              Invitar
            </button>
          </div>
        )}
      </section>

      <section className="form-card">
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
                className="btn btn-danger"
                disabled={ocupado}
                onClick={() =>
                  void ejecutar(async () => {
                    await llamarSocial("eliminar_amistad", { id: a.id });
                    await recargar();
                  }, "Amistad eliminada.")
                }
              >
                Eliminar
              </button>
            </div>
          ))
        )}
      </section>

      <section className="form-card">
        <h2 className="form-title">Solicitudes recibidas</h2>
        {cargandoInicial ? (
          <p className="social-muted">Cargando solicitudes…</p>
        ) : !amistades ? (
          <p className="social-muted">No se pudieron cargar las solicitudes.</p>
        ) : amistades.recibidas.length ? (
          amistades.recibidas.map((s) => (
            <div className="social-row" key={s.id}>
              <span>
                {s.nombre_visible}{" "}
                <span className="social-muted">@{s.nombre_usuario}</span>
              </span>
              <div className="social-actions social-actions-columna">
                <button
                  className="btn btn-primary"
                  disabled={ocupado}
                  onClick={() =>
                    void ejecutar(async () => {
                      await llamarSocial("responder_amistad", {
                        id: s.id,
                        aceptar: true,
                      });
                      await recargar();
                    }, "Solicitud aceptada.")
                  }
                >
                  Aceptar
                </button>
                <button
                  className="btn btn-ghost"
                  disabled={ocupado}
                  onClick={() =>
                    void ejecutar(async () => {
                      await llamarSocial("responder_amistad", {
                        id: s.id,
                        aceptar: false,
                      });
                      await recargar();
                    }, "Solicitud rechazada.")
                  }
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
          <p className="social-muted">No se pudieron cargar las solicitudes.</p>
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
  );
}
