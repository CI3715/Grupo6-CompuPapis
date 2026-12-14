/**
 * Mapa central de rutas de Next.js para Cuentas Claras.
 *
 * Compatible con `output: "export"` y `trailingSlash: true` en Tauri:
 * todas las secciones principales tienen su propia ruta estática, y el detalle
 * de cuenta usa query param (`/?cuenta=<id>`) para admitir UUIDs dinámicos de SQLite
 * con historial de navegación y botón atrás.
 */

import type { Pantalla } from "./tipos";

export type VistaAuthRuta = "ninguna" | "login" | "registro" | "perfil";

export const RUTAS_PANTALLA: Record<Pantalla, string> = {
  cuentas: "/",
  categorias: "/categorias",
  presupuestos: "/presupuestos",
  informe: "/gasto-categoria",
  patrimonio: "/patrimonio",
  informes: "/informes",
  social: "/social",
  tasas: "/tasas",
  respaldo: "/respaldo",
  version: "/acerca",
};

export const RUTAS_AUTH: Record<Exclude<VistaAuthRuta, "ninguna">, string> = {
  login: "/iniciar-sesion",
  registro: "/registro",
  perfil: "/perfil",
};

export const TITULOS_PANTALLA: Record<Pantalla, string> = {
  cuentas: "Mis cuentas",
  categorias: "Categorías",
  presupuestos: "Presupuestos",
  informe: "Gasto por categoría",
  patrimonio: "Patrimonio",
  informes: "Informes",
  social: "Amigos y grupos",
  tasas: "Tasas de cambio",
  respaldo: "Respaldo y sincronización",
  version: "Acerca de",
};

export const TITULOS_AUTH: Record<Exclude<VistaAuthRuta, "ninguna">, string> = {
  login: "Iniciar sesión",
  registro: "Crear cuenta",
  perfil: "Perfil de usuario",
};

/** Normaliza un pathname eliminando barras finales redundantes (salvo "/"). */
export function normalizarPathname(
  pathname: string | null | undefined,
): string {
  if (!pathname) return "/";
  const sinQuery = pathname.split(/[?#]/)[0] ?? "/";
  const limpio = sinQuery.trim();
  if (!limpio || limpio === "/") return "/";
  const conInicio = limpio.startsWith("/") ? limpio : `/${limpio}`;
  return conInicio.replace(/\/+$/, "") || "/";
}

/** Devuelve la ruta Next.js correspondiente a una pantalla principal. */
export function rutaDePantalla(pantalla: Pantalla): string {
  return RUTAS_PANTALLA[pantalla];
}

/** Devuelve la ruta Next.js correspondiente a una vista de autenticación. */
export function rutaDeAuth(vista: VistaAuthRuta): string {
  if (vista === "ninguna") return RUTAS_PANTALLA.cuentas;
  return RUTAS_AUTH[vista];
}

/** Construye la URL para abrir el detalle de una cuenta específica. */
export function rutaDetalleCuenta(cuentaId: string): string {
  const id = cuentaId.trim();
  if (!id) return RUTAS_PANTALLA.cuentas;
  return `/?cuenta=${encodeURIComponent(id)}`;
}

/** Resuelve qué pantalla principal corresponde al pathname actual. */
export function pantallaDesdeRuta(
  pathname: string | null | undefined,
): Pantalla {
  const ruta = normalizarPathname(pathname);
  for (const [pantalla, destino] of Object.entries(RUTAS_PANTALLA) as [
    Pantalla,
    string,
  ][]) {
    if (ruta === destino) return pantalla;
  }
  return "cuentas";
}

/** Resuelve si el pathname actual corresponde a login, registro o perfil. */
export function vistaAuthDesdeRuta(
  pathname: string | null | undefined,
): VistaAuthRuta {
  const ruta = normalizarPathname(pathname);
  for (const [vista, destino] of Object.entries(RUTAS_AUTH) as [
    Exclude<VistaAuthRuta, "ninguna">,
    string,
  ][]) {
    if (ruta === destino) return vista;
  }
  return "ninguna";
}

/** Devuelve el título visible en la barra superior para cualquier pathname. */
export function tituloDesdeRuta(pathname: string | null | undefined): string {
  const vistaAuth = vistaAuthDesdeRuta(pathname);
  if (vistaAuth !== "ninguna") return TITULOS_AUTH[vistaAuth];
  return TITULOS_PANTALLA[pantallaDesdeRuta(pathname)];
}

/** Indica si la ruta actual muestra los bloques compartidos de CSV y comparación de períodos. */
export function esRutaInformesConExtras(
  pathname: string | null | undefined,
): boolean {
  const vistaAuth = vistaAuthDesdeRuta(pathname);
  if (vistaAuth !== "ninguna") return false;
  const pantalla = pantallaDesdeRuta(pathname);
  return (
    pantalla === "informe" ||
    pantalla === "informes" ||
    pantalla === "patrimonio"
  );
}
