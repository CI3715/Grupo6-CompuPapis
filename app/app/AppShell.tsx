"use client";

import Link from "next/link";
import estilos from "@/components/layout/Shell.module.css";
import { useEffect, type ReactNode } from "react";

import type { EstadoSincronizacion } from "@/lib/sincronizacion";
import BarraSuperior from "@/components/layout/BarraSuperior";
import NavegacionMovil from "@/components/layout/NavegacionMovil";
import SidebarEscritorio from "@/components/layout/SidebarEscritorio";
import type { UsuarioSesion } from "@/features/auth/tipos";
import { rutaDeAuth, type VistaAuthRuta } from "@/lib/rutas";
import type { Pantalla } from "@/lib/tipos";

interface AppShellProps {
  pantallaActual: Pantalla;
  usuario: UsuarioSesion | null;
  sesionVencida: boolean;
  vistaAuth: VistaAuthRuta;
  onCerrarSesion: () => void;
  sincronizacion?: EstadoSincronizacion;
  estadoServidor: string;
  probandoServidor: boolean;
  onProbarServidor: () => void;
  refrescandoVista?: boolean;
  onRefrescarVista?: () => void;
  children: ReactNode;
}

export default function AppShell({
  pantallaActual,
  usuario,
  sesionVencida,
  vistaAuth,
  onCerrarSesion,
  sincronizacion,
  estadoServidor,
  probandoServidor,
  onProbarServidor,
  refrescandoVista,
  onRefrescarVista,
  children,
}: AppShellProps) {
  useEffect(() => {
    if (
      typeof navigator !== "undefined" &&
      /Android/i.test(navigator.userAgent)
    ) {
      document.documentElement.classList.add("es-android");
      return () => {
        document.documentElement.classList.remove("es-android");
      };
    }
  }, []);

  const iniciales = usuario?.nombre_visible
    ? usuario.nombre_visible
        .trim()
        .split(/\s+/)
        .slice(0, 2)
        .map((p) => p[0]?.toUpperCase() ?? "")
        .join("")
    : "";

  return (
    <div className={`fintech-shell ${estilos.scope}`}>
      <a href="#contenido-principal" className="skip-link">
        Saltar al contenido principal
      </a>

      <SidebarEscritorio
        pantallaActual={pantallaActual}
        vistaAuth={vistaAuth}
        usuario={usuario}
        iniciales={iniciales}
        estadoServidor={estadoServidor}
        probandoServidor={probandoServidor}
        onProbarServidor={onProbarServidor}
        onCerrarSesion={onCerrarSesion}
      />

      <div className="fintech-main">
        <BarraSuperior
          pantallaActual={pantallaActual}
          vistaAuth={vistaAuth}
          usuario={usuario}
          sincronizacion={sincronizacion}
          refrescandoVista={refrescandoVista}
          onRefrescarVista={onRefrescarVista}
        />

        {sesionVencida && !usuario && (
          <div className="session-banner-expired" role="status">
            <span>
              <strong>Tu sesión venció, inicia sesión de nuevo.</strong> Tus
              cuentas, movimientos y patrimonio siguen funcionando normalmente.
            </span>
            <Link
              href={rutaDeAuth("login")}
              className="btn btn-secondary btn-xs"
            >
              Iniciar sesión
            </Link>
          </div>
        )}

        <div
          id="contenido-principal"
          tabIndex={-1}
          className="app-content-scroll"
        >
          {children}
        </div>

        <NavegacionMovil
          pantallaActual={pantallaActual}
          vistaAuth={vistaAuth}
        />
      </div>
    </div>
  );
}
