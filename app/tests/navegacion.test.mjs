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

test("page.tsx está separado por funcionalidad y AppShell/layout usan rutas compatibles con Tauri", () => {
  const pageSrc = leerArchivo("app/page.tsx");
  assert.match(pageSrc, /VistaCuentas/);
  assert.ok(
    pageSrc.split("\n").length < 40,
    "app/page.tsx debe ser un punto de entrada ligero y modular",
  );

  const modulosCuentas = [
    "app/cuentas/VistaCuentas.tsx",
    "app/cuentas/ListaCuentas.tsx",
    "app/cuentas/DetalleCuentaVista.tsx",
    "app/cuentas/FormularioNuevaCuenta.tsx",
    "app/cuentas/FormularioMovimiento.tsx",
    "app/cuentas/FormularioCorreccion.tsx",
    "app/cuentas/IconoTipoCuenta.tsx",
    "app/AppProvider.tsx",
    "app/VistaAuthRuta.tsx",
  ];
  for (const rel of modulosCuentas) {
    const contenido = leerArchivo(rel);
    assert.ok(contenido.length > 0, `El módulo ${rel} está vacío`);
    assert.doesNotMatch(
      contenido,
      /style=\{\{/,
      `${rel} no debe usar estilos en línea`,
    );
  }

  const layoutSrc = leerArchivo("app/layout.tsx");
  assert.match(layoutSrc, /AppProvider/);

  const appShellSrc = leerArchivo("app/AppShell.tsx");
  assert.match(appShellSrc, /import Link from "next\/link"/);
  assert.match(appShellSrc, /rutaDePantalla/);

  const nextConfigSrc = leerArchivo("next.config.ts");
  assert.match(nextConfigSrc, /output:\s*"export"/);
  assert.match(nextConfigSrc, /trailingSlash:\s*true/);
});
