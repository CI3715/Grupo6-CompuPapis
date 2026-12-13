"use client";

import Link from "next/link";

import { rutaDePantalla, type VistaAuthRuta } from "@/lib/rutas";
import type { Pantalla } from "@/lib/tipos";

import { ITEMS_NAV } from "./IconosNavegacion";

interface NavegacionMovilProps {
  pantallaActual: Pantalla;
  vistaAuth: VistaAuthRuta;
}

export default function NavegacionMovil({
  pantallaActual,
  vistaAuth,
}: NavegacionMovilProps) {
  return (
    <>
      <div className="app-mobile-infobar">
        <Link href={rutaDePantalla("version")} className="btn-link">
          Acerca de
        </Link>
      </div>
      <nav className="app-bottom-nav" aria-label="Navegación móvil">
        {ITEMS_NAV.map((item) => {
          const activo = pantallaActual === item.id && vistaAuth === "ninguna";
          const Icono = item.icono;
          return (
            <Link
              key={item.id}
              href={rutaDePantalla(item.id)}
              className={`bottom-nav-item ${activo ? "is-active" : ""}`}
              aria-current={activo ? "page" : undefined}
            >
              <span className="bottom-nav-icon">
                <Icono />
              </span>
              <span className="bottom-nav-label">{item.etiquetaCorta}</span>
            </Link>
          );
        })}
      </nav>
    </>
  );
}
