"use client";

import Link from "next/link";

import LogoCuentasClaras from "@/app/LogoCuentasClaras";
import type { UsuarioSesion } from "@/features/auth/tipos";
import { rutaDeAuth, rutaDePantalla, type VistaAuthRuta } from "@/lib/rutas";
import type { Pantalla } from "@/lib/tipos";

import { ITEMS_NAV } from "./IconosNavegacion";

interface SidebarEscritorioProps {
  pantallaActual: Pantalla;
  vistaAuth: VistaAuthRuta;
  usuario: UsuarioSesion | null;
  iniciales: string;
  estadoServidor: string;
  probandoServidor: boolean;
  onProbarServidor: () => void;
  onCerrarSesion: () => void;
}

export default function SidebarEscritorio({
  pantallaActual,
  vistaAuth,
  usuario,
  iniciales,
  estadoServidor,
  probandoServidor,
  onProbarServidor,
  onCerrarSesion,
}: SidebarEscritorioProps) {
  return (
    <aside className="app-sidebar" aria-label="Menú principal">
      <div className="sidebar-brand">
        <div className="sidebar-logo" aria-hidden="true">
          <LogoCuentasClaras size="md" decorativo />
        </div>
        <div>
          <span className="sidebar-brand-name">Cuentas Claras</span>
          <span className="sidebar-brand-sub">Local-First</span>
        </div>
      </div>

      <nav className="sidebar-nav" aria-label="Navegación principal">
        <span className="sidebar-nav-label">Principal</span>
        {ITEMS_NAV.map((item) => {
          const activo = pantallaActual === item.id && vistaAuth === "ninguna";
          const Icono = item.icono;
          return (
            <Link
              key={item.id}
              href={rutaDePantalla(item.id)}
              className={`sidebar-nav-item ${activo ? "is-active" : ""}`}
              aria-current={activo ? "page" : undefined}
            >
              <span className="sidebar-nav-icon">
                <Icono />
              </span>
              <span>{item.etiqueta}</span>
            </Link>
          );
        })}
      </nav>

      <div className="sidebar-footer">
        <details className="sidebar-server-details">
          <summary>Estado del servidor</summary>
          <div className="server-details-body">
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              disabled={probandoServidor}
              onClick={onProbarServidor}
            >
              {probandoServidor ? "Comprobando…" : "Probar conexión"}
            </button>
            {estadoServidor && (
              <p className="server-details-status" role="status">
                {estadoServidor}
              </p>
            )}
          </div>
        </details>
        <Link
          href={rutaDePantalla("version")}
          className={`btn btn-ghost btn-sm sidebar-acerca-btn ${
            pantallaActual === "version" && vistaAuth === "ninguna"
              ? "is-active"
              : ""
          }`}
          aria-current={
            pantallaActual === "version" && vistaAuth === "ninguna"
              ? "page"
              : undefined
          }
        >
          Acerca de
        </Link>
        {usuario ? (
          <div className="sidebar-user-card">
            <Link
              href={
                vistaAuth === "perfil"
                  ? rutaDePantalla("cuentas")
                  : rutaDeAuth("perfil")
              }
              className="sidebar-user-btn"
              aria-current={vistaAuth === "perfil" ? "page" : undefined}
            >
              <span className="sidebar-user-avatar" aria-hidden="true">
                {iniciales || "U"}
              </span>
              <span className="sidebar-user-meta">
                <strong className="sidebar-user-name">
                  {usuario.nombre_visible}
                </strong>
                <span className="sidebar-user-handle">
                  @{usuario.nombre_usuario}
                </span>
              </span>
            </Link>
            <button
              type="button"
              className="btn btn-danger btn-xs sidebar-logout-btn"
              onClick={onCerrarSesion}
            >
              Cerrar sesión
            </button>
          </div>
        ) : (
          <Link
            href={
              vistaAuth === "ninguna"
                ? rutaDeAuth("login")
                : rutaDePantalla("cuentas")
            }
            className="btn btn-primary sidebar-login-btn"
          >
            {vistaAuth === "ninguna" ? "Iniciar sesión" : "Volver a cuentas"}
          </Link>
        )}
      </div>
    </aside>
  );
}
