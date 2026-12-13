import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  calcularAnchoRelativoBarra,
  ratioContrasteHex,
  siguientePestanaPorTeclado,
  textoAccesibleBarraPresupuesto,
  textoAccesiblePuntoGrafica,
} from "../lib/accesibilidad.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const APP_ROOT = path.resolve(__dirname, "..");

function leerArchivo(relativo) {
  return fs.readFileSync(path.join(APP_ROOT, relativo), "utf8");
}

test("símbolo propio de Cuentas Claras e íconos de aplicación y Tauri están presentes", () => {
  const svg = leerArchivo("public/logo-cuentas-claras.svg");
  assert.match(svg, /^<svg\b/);
  assert.match(svg, /Cuentas Claras/);
  assert.match(svg, /#4f46e5/i);

  const archivosEsperados = [
    "app/favicon.ico",
    "src-tauri/icons/32x32.png",
    "src-tauri/icons/128x128.png",
    "src-tauri/icons/128x128@2x.png",
    "src-tauri/icons/icon.png",
    "src-tauri/icons/icon.ico",
    "src-tauri/icons/icon.icns",
  ];

  for (const rel of archivosEsperados) {
    const ruta = path.join(APP_ROOT, rel);
    assert.ok(fs.existsSync(ruta), `Falta el icono ${rel}`);
    const stats = fs.statSync(ruta);
    assert.ok(stats.size > 0, `El icono ${rel} está vacío`);
  }

  const sidebar = leerArchivo("components/layout/SidebarEscritorio.tsx");
  const topbar = leerArchivo("components/layout/BarraSuperior.tsx");
  assert.match(sidebar, /LogoCuentasClaras/);
  assert.match(topbar, /LogoCuentasClaras/);
  const layout = leerArchivo("app/layout.tsx");
  assert.match(layout, /logo-cuentas-claras\.svg/);
});

test("pantallas de login y registro: navegación por teclado en pestañas y estructura desktop/móvil accesible", () => {
  const orden = ["login", "registro"];
  assert.equal(
    siguientePestanaPorTeclado("login", "ArrowRight", orden),
    "registro",
  );
  assert.equal(
    siguientePestanaPorTeclado("registro", "ArrowRight", orden),
    "login",
  );
  assert.equal(
    siguientePestanaPorTeclado("login", "ArrowLeft", orden),
    "registro",
  );
  assert.equal(siguientePestanaPorTeclado("registro", "Home", orden), "login");
  assert.equal(siguientePestanaPorTeclado("login", "End", orden), "registro");
  assert.equal(siguientePestanaPorTeclado("login", "Enter", orden), null);

  const authViewSrc = leerArchivo("features/auth/AuthView.tsx");
  const panelMarcaSrc = leerArchivo("features/auth/PanelMarcaAuth.tsx");
  const formLoginSrc = leerArchivo("features/auth/FormularioLogin.tsx");
  const formRegSrc = leerArchivo("features/auth/FormularioRegistro.tsx");

  assert.match(authViewSrc, /styles\.layout/);
  assert.match(panelMarcaSrc, /styles\.brandPanel/);
  assert.match(panelMarcaSrc, /LogoCuentasClaras/);
  assert.match(authViewSrc, /role="tablist"/);
  assert.match(formLoginSrc, /role="tabpanel"/);
  assert.match(formRegSrc, /role="tabpanel"/);
  assert.match(authViewSrc, /aria-controls="panel-login"/);
  assert.match(authViewSrc, /aria-controls="panel-registro"/);
  assert.match(formLoginSrc, /aria-pressed=\{mostrarPassword\}/);
  assert.match(formRegSrc, /aria-describedby="hint-registro-usuario"/);
  assert.match(formRegSrc, /aria-describedby="hint-registro-password"/);
});

test("selector de presupuestos: muestra el mes una sola vez y con controles alineados", () => {
  const selectorSrc = leerArchivo(
    "features/presupuestos/SelectorMesPresupuestos.tsx",
  );
  const presupuestosCss = leerArchivo(
    "features/presupuestos/Presupuestos.module.css",
  );

  // No debe duplicar el texto del mes debajo del <input type="month">
  assert.doesNotMatch(selectorSrc, /budget-month-caption/);
  assert.match(selectorSrc, /id="mes-presupuesto"/);
  assert.match(selectorSrc, /aria-label="Consultar mes anterior"/);
  assert.match(selectorSrc, /aria-label="Consultar mes siguiente"/);

  // Los controles se alinean al centro mediante utilidades Tailwind sin desfase manual
  assert.match(selectorSrc, /items-center/);
  assert.doesNotMatch(presupuestosCss, /margin-top:\s*5px/);
});

test("accesibilidad en gráficas e informes: valores exactos, tasas faltantes y tabla accesible", () => {
  assert.equal(calcularAnchoRelativoBarra(50, 100), 50);
  assert.equal(calcularAnchoRelativoBarra(1, 1000), 4);
  assert.equal(calcularAnchoRelativoBarra(null, 100), 0);
  assert.equal(calcularAnchoRelativoBarra(0, 100), 0);

  const barraValida = textoAccesiblePuntoGrafica({
    etiqueta: "Alimentación",
    valorFormateado: "Bs. 51.610,00",
    limiteFormateado: "Bs. 60.000,00",
    estadoPresupuesto: "Cerca del límite",
  });
  assert.match(barraValida, /Alimentación/);
  assert.match(barraValida, /Bs\. 51\.610,00/);
  assert.match(barraValida, /Bs\. 60\.000,00/);
  assert.match(barraValida, /Cerca del límite/);

  const barraSinTasa = textoAccesiblePuntoGrafica({
    etiqueta: "Viajes",
    valorFormateado: null,
    tasaFaltante: "Falta tasa EUR a USD",
  });
  assert.match(barraSinTasa, /tasa faltante/i);
  assert.match(barraSinTasa, /EUR a USD/);
  assert.doesNotMatch(barraSinTasa, /\b0,00\b/);

  const presupuestoSinTasa = textoAccesibleBarraPresupuesto({
    categoria: "Transporte",
    gastadoFormateado: null,
    limiteFormateado: "$ 100,00",
    porcentajeMostrado: null,
    estadoEtiqueta: "Tasa faltante",
    tasaFaltante: "Falta tasa VES/USD.",
  });
  assert.match(presupuestoSinTasa, /avance no calculado por tasa faltante/i);
  assert.doesNotMatch(presupuestoSinTasa, /%/);

  const graficaSrc = leerArchivo(
    "features/informes/GraficaDistribucionGastos.tsx",
  );
  const informeSrc = leerArchivo("features/informes/InformeGastosView.tsx");
  const estadoCargaSrc = leerArchivo("components/ui/EstadoCarga.tsx");
  const alertaErrorSrc = leerArchivo("components/ui/AlertaError.tsx");

  assert.match(graficaSrc, /exactValuesTable/);
  assert.match(graficaSrc, /<th scope="col">/);
  assert.match(estadoCargaSrc, /status-loading-card/);
  assert.match(alertaErrorSrc, /Reintentar/);
  assert.match(informeSrc, /EstadoCarga/);
  assert.match(informeSrc, /AlertaError/);

  const patrimonioSrc = leerArchivo("features/informes/PatrimonioView.tsx");
  assert.match(patrimonioSrc, /EstadoCarga/);
  assert.match(patrimonioSrc, /AlertaError/);
});

test("contraste WCAG AA (>= 4.5:1), skip-link y ausencia de estilos en línea en pantallas modificadas", () => {
  // Paleta verificada contra fondo blanco (#ffffff) y fondo suave (#f4f6fb)
  const paresTextoFondo = [
    ["#0f172a", "#ffffff"], // --text-main
    ["#334155", "#ffffff"], // --text-secondary
    ["#475569", "#ffffff"], // --text-muted
    ["#475569", "#f4f6fb"], // --text-muted sobre --bg-app
    ["#4f46e5", "#ffffff"], // --brand-primary
    ["#15803d", "#f0fdf4"], // --text-success sobre --success-bg
    ["#b91c1c", "#fef2f2"], // --text-danger sobre --danger-bg
    ["#92400e", "#fffbeb"], // --warning-text sobre --warning-bg
    ["#ffffff", "#4f46e5"], // texto blanco sobre hero/brand
    ["#ffffff", "#3730a3"], // texto blanco sobre hero/brand oscuro
  ];

  for (const [fg, bg] of paresTextoFondo) {
    const ratio = ratioContrasteHex(fg, bg);
    assert.ok(
      ratio >= 4.5,
      `Contraste insuficiente (${ratio}:1) entre ${fg} y ${bg}; se requiere >= 4.5:1`,
    );
  }

  const appShell = leerArchivo("app/AppShell.tsx");
  assert.match(appShell, /className="skip-link"/);
  assert.match(appShell, /id="contenido-principal"/);

  const componentesRevisados = [
    "app/LogoCuentasClaras.tsx",
    "app/AppShell.tsx",
    "components/layout/SidebarEscritorio.tsx",
    "components/layout/BarraSuperior.tsx",
    "components/layout/NavegacionMovil.tsx",
    "components/ui/EstadoCarga.tsx",
    "components/ui/AlertaError.tsx",
    "features/auth/AuthView.tsx",
    "features/auth/PanelMarcaAuth.tsx",
    "features/auth/FormularioLogin.tsx",
    "features/auth/FormularioRegistro.tsx",
    "features/auth/VistaPerfil.tsx",
    "features/presupuestos/PresupuestosView.tsx",
    "features/presupuestos/SelectorMesPresupuestos.tsx",
    "features/presupuestos/FormularioPresupuesto.tsx",
    "features/presupuestos/TarjetaPresupuesto.tsx",
    "features/presupuestos/ListaPresupuestos.tsx",
    "features/informes/InformeGastosView.tsx",
    "features/informes/GraficaDistribucionGastos.tsx",
    "features/informes/TarjetaCategoriaInforme.tsx",
    "features/informes/PatrimonioView.tsx",
    "features/informes/InformesView.tsx",
    "features/respaldo/RespaldoView.tsx",
    "features/social/SocialView.tsx",
  ];
  for (const rel of componentesRevisados) {
    const contenido = leerArchivo(rel);
    assert.doesNotMatch(
      contenido,
      /style=\{\{/,
      `${rel} no debe usar estilos en línea`,
    );
  }
});
