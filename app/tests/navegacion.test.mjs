import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  RUTAS_AUTH,
  RUTAS_PANTALLA,
  esRutaInformesConExtras,
  normalizarPathname,
  pantallaDesdeRuta,
  rutaDeAuth,
  rutaDePantalla,
  rutaDetalleCuenta,
  tituloDesdeRuta,
  vistaAuthDesdeRuta,
} from "../lib/rutas.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const APP_ROOT = path.resolve(__dirname, "..");

function leerArchivo(relativo) {
  return fs.readFileSync(path.join(APP_ROOT, relativo), "utf8");
}

test("mapa de rutas: normalización, ida y vuelta de pantallas y rutas de autenticación", () => {
  assert.equal(normalizarPathname("/"), "/");
  assert.equal(normalizarPathname("/presupuestos/"), "/presupuestos");
  assert.equal(normalizarPathname("/informes/?cuenta=c1"), "/informes");
  assert.equal(normalizarPathname("/?cuenta=abc"), "/");
  assert.equal(normalizarPathname(null), "/");

  const destinosUnicos = new Set();
  for (const [pantalla, ruta] of Object.entries(RUTAS_PANTALLA)) {
    assert.equal(rutaDePantalla(pantalla), ruta);
    assert.equal(pantallaDesdeRuta(ruta), pantalla);
    assert.equal(pantallaDesdeRuta(`${ruta}/`), pantalla);
    assert.equal(vistaAuthDesdeRuta(ruta), "ninguna");
    destinosUnicos.add(ruta);
  }
  assert.equal(
    destinosUnicos.size,
    Object.keys(RUTAS_PANTALLA).length,
    "Cada pantalla principal debe tener una ruta única",
  );

  for (const [vista, ruta] of Object.entries(RUTAS_AUTH)) {
    assert.equal(rutaDeAuth(vista), ruta);
    assert.equal(vistaAuthDesdeRuta(ruta), vista);
    assert.equal(vistaAuthDesdeRuta(`${ruta}/`), vista);
  }
  assert.equal(rutaDeAuth("ninguna"), "/");

  assert.equal(rutaDetalleCuenta("acc-123"), "/?cuenta=acc-123");
  assert.equal(rutaDetalleCuenta("a b/c"), "/?cuenta=a%20b%2Fc");
  assert.equal(rutaDetalleCuenta("   "), "/");
});

test("títulos y extras de informes se resuelven desde la ruta actual", () => {
  assert.equal(tituloDesdeRuta("/"), "Mis cuentas");
  assert.equal(tituloDesdeRuta("/presupuestos/"), "Presupuestos");
  assert.equal(tituloDesdeRuta("/gasto-categoria"), "Gasto por categoría");
  assert.equal(tituloDesdeRuta("/informes"), "Informes");
  assert.equal(tituloDesdeRuta("/acerca"), "Acerca de");
  assert.equal(tituloDesdeRuta("/iniciar-sesion"), "Iniciar sesión");
  assert.equal(tituloDesdeRuta("/registro/"), "Crear cuenta");
  assert.equal(tituloDesdeRuta("/perfil"), "Perfil de usuario");

  assert.equal(esRutaInformesConExtras("/gasto-categoria"), true);
  assert.equal(esRutaInformesConExtras("/informes/"), true);
  assert.equal(esRutaInformesConExtras("/patrimonio"), true);
  assert.equal(esRutaInformesConExtras("/"), false);
  assert.equal(esRutaInformesConExtras("/presupuestos"), false);
  assert.equal(esRutaInformesConExtras("/iniciar-sesion"), false);
});

test("cada ruta declarada tiene su archivo page.tsx en Next.js App Router", () => {
  const todasLasRutas = [
    ...Object.values(RUTAS_PANTALLA),
    ...Object.values(RUTAS_AUTH),
  ];

  for (const ruta of todasLasRutas) {
    const archivo =
      ruta === "/"
        ? path.join(APP_ROOT, "app", "page.tsx")
        : path.join(APP_ROOT, "app", ruta.replace(/^\//, ""), "page.tsx");
    assert.ok(
      fs.existsSync(archivo),
      `Falta el archivo de ruta Next.js para "${ruta}" (${archivo})`,
    );
  }
});

test("estructura por funcionalidades, Tailwind CSS y proveedor global aligerado", () => {
  const pageSrc = leerArchivo("app/page.tsx");
  assert.match(pageSrc, /VistaCuentas/);
  assert.ok(
    pageSrc.split("\n").length < 40,
    "app/page.tsx debe ser un punto de entrada ligero y modular",
  );

  const modulosPorFuncionalidad = [
    "features/cuentas/VistaCuentas.tsx",
    "features/cuentas/ListaCuentas.tsx",
    "features/cuentas/DetalleCuentaVista.tsx",
    "features/cuentas/FormularioNuevaCuenta.tsx",
    "features/cuentas/FormularioMovimiento.tsx",
    "features/cuentas/FormularioCorreccion.tsx",
    "features/cuentas/IconoTipoCuenta.tsx",
    "features/presupuestos/PresupuestosView.tsx",
    "features/presupuestos/usePresupuestos.ts",
    "features/presupuestos/SelectorMesPresupuestos.tsx",
    "features/presupuestos/FormularioPresupuesto.tsx",
    "features/presupuestos/TarjetaPresupuesto.tsx",
    "features/presupuestos/ListaPresupuestos.tsx",
    "features/informes/PanelesAuxiliaresInforme.tsx",
    "features/informes/InformeGastosView.tsx",
    "features/informes/PatrimonioView.tsx",
    "features/informes/InformesView.tsx",
    "features/respaldo/RespaldoView.tsx",
    "features/respaldo/SeccionCopiasSeguridad.tsx",
    "features/respaldo/SeccionConfigSyncPersonal.tsx",
    "features/respaldo/SeccionEstadoSync.tsx",
    "features/auth/AuthView.tsx",
    "features/auth/FormularioLogin.tsx",
    "features/auth/FormularioRegistro.tsx",
    "features/auth/VistaPerfil.tsx",
    "features/social/SocialView.tsx",
    "features/social/useSocial.ts",
    "features/social/components/SeccionAmigos.tsx",
    "features/social/components/ListaGrupos.tsx",
    "features/social/components/DetalleGrupo.tsx",
    "components/layout/SidebarEscritorio.tsx",
    "components/layout/BarraSuperior.tsx",
    "components/layout/NavegacionMovil.tsx",
    "components/ui/EstadoCarga.tsx",
    "components/ui/AlertaError.tsx",
    "app/AppProvider.tsx",
    "app/VistaAuthRuta.tsx",
  ];
  for (const rel of modulosPorFuncionalidad) {
    const contenido = leerArchivo(rel);
    assert.ok(contenido.length > 0, `El módulo ${rel} está vacío`);
    assert.doesNotMatch(
      contenido,
      /style=\{\{/,
      `${rel} no debe usar estilos en línea`,
    );
  }

  // AppProvider no monta ExportarInformesCsv ni CompararPeriodos; viven en sus rutas de informes
  const appProviderSrc = leerArchivo("app/AppProvider.tsx");
  assert.doesNotMatch(appProviderSrc, /ExportarInformesCsv/);
  assert.doesNotMatch(appProviderSrc, /CompararPeriodos/);
  for (const rutaInforme of [
    "app/gasto-categoria/page.tsx",
    "app/informes/page.tsx",
    "app/patrimonio/page.tsx",
  ]) {
    assert.match(
      leerArchivo(rutaInforme),
      /PanelesAuxiliaresInforme/,
      `${rutaInforme} debe montar PanelesAuxiliaresInforme`,
    );
  }

  const layoutSrc = leerArchivo("app/layout.tsx");
  assert.match(layoutSrc, /AppProvider/);

  const sidebarSrc = leerArchivo("components/layout/SidebarEscritorio.tsx");
  const navMovilSrc = leerArchivo("components/layout/NavegacionMovil.tsx");
  assert.match(sidebarSrc, /import Link from "next\/link"/);
  assert.match(sidebarSrc, /rutaDePantalla/);
  assert.match(navMovilSrc, /import Link from "next\/link"/);

  // Tailwind v4 configurado en package.json, next.config.ts y globals.css
  const packageJson = JSON.parse(leerArchivo("package.json"));
  assert.ok(
    packageJson.devDependencies?.tailwindcss,
    "tailwindcss debe declararse como dependencia directa",
  );
  const nextConfigSrc = leerArchivo("next.config.ts");
  assert.match(nextConfigSrc, /output:\s*"export"/);
  assert.match(nextConfigSrc, /trailingSlash:\s*true/);
  assert.match(nextConfigSrc, /@tailwindcss\/turbopack/);

  const globalsCss = leerArchivo("app/globals.css");
  assert.match(globalsCss, /@import "tailwindcss"/);
  assert.match(globalsCss, /@import "\.\.\/styles\/base\.css"/);
  assert.match(leerArchivo("styles/base.css"), /@theme/);
});
