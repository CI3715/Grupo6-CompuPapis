"use client";

import Link from "next/link";

import LogoCuentasClaras from "@/app/LogoCuentasClaras";
import type { UsuarioSesion } from "@/features/auth/tipos";
import type { EstadoSincronizacion } from "@/app/sincronizacion";
import {
  rutaDeAuth,
  rutaDePantalla,
  TITULOS_AUTH,
  TITULOS_PANTALLA,
  type VistaAuthRuta,
} from "@/lib/rutas";
import type { Pantalla } from "@/lib/tipos";
import { formatearFechaHora } from "@/lib/utilidades";

import { IconoSync } from "./IconosNavegacion";

interface BarraSuperiorProps {
  pantallaActual: Pantalla;
  vistaAuth: VistaAuthRuta;
  usuario: UsuarioSesion | null;
  sincronizacion?: EstadoSincronizacion;
  refrescandoVista?: boolean;
  onRefrescarVista?: () => void;
}

export default function BarraSuperior({
  pantallaActual,
  vistaAuth,
  usuario,
  sincronizacion,
  refrescandoVista,
  onRefrescarVista,
}: BarraSuperiorProps) {
  return (
    <header className="app-topbar">
      <div className="app-topbar-left">
        <Link href={rutaDePantalla("cuentas")} className="topbar-mobile-brand">
          <span className="sidebar-logo sidebar-logo-sm" aria-hidden="true">
            <LogoCuentasClaras size="sm" decorativo />
          </span>
          <span className="topbar-mobile-title">Cuentas Claras</span>
        </Link>
        <div className="topbar-desktop-context">
          <span className="topbar-section-title">
            {vistaAuth !== "ninguna"
              ? TITULOS_AUTH[vistaAuth]
              : TITULOS_PANTALLA[pantallaActual]}
          </span>
          <span className="top-auth-status top-auth-tagline">
            Datos financieros 100% locales en este dispositivo
          </span>
        </div>
      </div>

      <div className="app-topbar-actions">
        {onRefrescarVista && (
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            disabled={refrescandoVista}
            aria-busy={refrescandoVista}
            aria-label="Refrescar vista actual"
            onClick={onRefrescarVista}
          >
            <IconoSync girando={refrescandoVista} />
            <span className="hide-xs">
              {refrescandoVista ? "Refrescando…" : "Refrescar"}
            </span>
          </button>
        )}
        {usuario ? (
          <>
            {sincronizacion && (
              <>
                <span
                  className="top-auth-status topbar-sync-status"
                  role="status"
                >
                  {sincronizacion.sincronizando
                    ? "Sincronizando…"
                    : sincronizacion.ultimaSync
                      ? `Sync: ${formatearFechaHora(sincronizacion.ultimaSync)}`
                      : "Sin sincronizar"}
                  {sincronizacion.errorSync && ` · ${sincronizacion.errorSync}`}
                </span>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  disabled={sincronizacion.sincronizando}
                  onClick={() => void sincronizacion.sincronizar()}
                >
                  <IconoSync girando={sincronizacion.sincronizando} />
                  <span className="hide-xs">Sincronizar</span>
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm hide-sm"
                  title="Reiniciar cursor a cero"
                  disabled={sincronizacion.sincronizando}
                  onClick={() => void sincronizacion.reiniciarCursor()}
                >
                  Reiniciar cursor
                </button>
              </>
            )}
            <Link
              href={
                vistaAuth === "perfil"
                  ? rutaDePantalla("cuentas")
                  : rutaDeAuth("perfil")
              }
              className="user-pill topbar-mobile-user"
              title="Ver perfil de usuario"
            >
              <span className="user-pill-dot" aria-hidden="true" />
              <span>{usuario.nombre_visible}</span>
            </Link>
          </>
        ) : (
          <Link
            href={
              vistaAuth === "ninguna"
                ? rutaDeAuth("login")
                : rutaDePantalla("cuentas")
            }
            className="btn btn-primary btn-sm topbar-mobile-login"
          >
            {vistaAuth === "ninguna" ? "Iniciar sesión" : "Cuentas"}
          </Link>
        )}
      </div>
    </header>
  );
}
