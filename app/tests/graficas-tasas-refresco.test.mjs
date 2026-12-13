import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  centroBanda,
  etiquetaMes,
  geometriaAgrupada,
  indicesEtiquetas,
  posicionX,
  puntosLinea,
  segmentosBarras,
  trazoLinea,
} from "../lib/graficas.ts";
import {
  agruparPorMes,
  aplicarFiltroCuenta,
  avisosPorMes,
  rangoPorDefecto,
  validarRango,
} from "../lib/informes.ts";
import {
  finVigenciaTasa,
  inicioVigenciaTasa,
  tasaVigenteEnFecha,
  validarFormularioTasa,
} from "../lib/tasas.ts";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const APP_ROOT = path.resolve(__dirname, "..");

function leerArchivo(relativo) {
  return fs.readFileSync(path.join(APP_ROOT, relativo), "utf8");
}

test("tasas históricas con inicio y fin de vigencia: compatibilidad, períodos acotados y validación", () => {
  // 1. Compatibilidad con tasas ya registradas que solo tienen `fecha`
  const tasaLegada = {
    id: "t-legada",
    origen: "USD",
    destino: "VES",
    valor: "52.40",
    fecha: "2026-01-10",
    fuente: "BCV",
  };
  assert.equal(inicioVigenciaTasa(tasaLegada), "2026-01-10");
  assert.equal(finVigenciaTasa(tasaLegada), null);
  assert.equal(tasaVigenteEnFecha(tasaLegada, "2026-01-09"), false);
  assert.equal(tasaVigenteEnFecha(tasaLegada, "2026-01-10"), true);
  assert.equal(tasaVigenteEnFecha(tasaLegada, "2026-06-01"), true);

  // 2. Tasa con inicio y fin de vigencia definidos (y código de 4 letras USDT)
  const tasaUsdtEnero = {
    id: "t-usdt-ene",
    origen: "USDT",
    destino: "VES",
    valor: "64.00",
    fecha: "2026-01-01",
    vigenteDesde: "2026-01-01",
    vigenteHasta: "2026-01-31",
    fuente: "Binance P2P",
  };
  assert.equal(inicioVigenciaTasa(tasaUsdtEnero), "2026-01-01");
  assert.equal(finVigenciaTasa(tasaUsdtEnero), "2026-01-31");
  assert.equal(tasaVigenteEnFecha(tasaUsdtEnero, "2025-12-31"), false);
  assert.equal(tasaVigenteEnFecha(tasaUsdtEnero, "2026-01-01"), true);
  assert.equal(tasaVigenteEnFecha(tasaUsdtEnero, "2026-01-15"), true);
  assert.equal(tasaVigenteEnFecha(tasaUsdtEnero, "2026-01-31"), true);
  assert.equal(tasaVigenteEnFecha(tasaUsdtEnero, "2026-02-01"), false);

  // 3. Validaciones del formulario unificado (tanto para tasa nueva como para tasa faltante)
  assert.equal(
    validarFormularioTasa({
      origen: "",
      destino: "VES",
      valor: "64",
      vigenteDesde: "2026-02-01",
      fuente: "P2P",
    })?.campo,
    "origen",
  );
  assert.equal(
    validarFormularioTasa({
      origen: "USDT",
      destino: "USDT",
      valor: "1",
      vigenteDesde: "2026-02-01",
      fuente: "P2P",
    })?.campo,
    "destino",
  );
  assert.equal(
    validarFormularioTasa({
      origen: "USDT",
      destino: "VES",
      valor: "0",
      vigenteDesde: "2026-02-01",
      fuente: "P2P",
    })?.campo,
    "valor",
  );
  assert.equal(
    validarFormularioTasa({
      origen: "USDT",
      destino: "VES",
      valor: "65.50",
      vigenteDesde: "2026-02-15",
      vigenteHasta: "2026-02-10",
      fuente: "P2P",
    })?.campo,
    "vigenteHasta",
  );
  assert.equal(
    validarFormularioTasa({
      origen: "USDT",
      destino: "VES",
      valor: "65.50",
      vigenteDesde: "2026-02-01",
      vigenteHasta: "2026-02-28",
      fuente: "P2P",
    }),
    null,
  );
});

test("gráficas de informes: rangos, filtro por cuenta, moneda USDT, sin datos y sin tasas", () => {
  // Rangos y validación de fechas
  assert.deepEqual(rangoPorDefecto("2026-12-12"), {
    desde: "2026-01-01",
    hasta: "2026-12-12",
  });
  assert.equal(validarRango("2026-05-10", "2026-05-01") !== null, true);
  assert.equal(validarRango("2026-05-01", "2026-05-31"), null);

  // Gráfica de línea con tasa faltante (null corta el segmento, no dibuja 0)
  const puntos = puntosLinea(["1200.00", null, "1800.00"], 300, 120, 10);
  assert.equal(puntos[0] !== null, true);
  assert.equal(puntos[1], null);
  assert.equal(puntos[2] !== null, true);
  const trazo = trazoLinea(puntos);
  assert.equal((trazo.match(/M/g) ?? []).length, 2);

  // Gráfica de línea sin datos válidos (todos nulos)
  const puntosVacios = puntosLinea([null, null], 300, 120, 10);
  assert.deepEqual(puntosVacios, [null, null]);
  assert.equal(trazoLinea(puntosVacios), "");

  // Gráfica de barras con positivos, negativos y sin tasa
  const barras = segmentosBarras(["450.00", null, "-120.00"]);
  assert.equal(barras[1], null);
  assert.ok(barras[0] && barras[0].ancho > 0);
  assert.ok(barras[2] && barras[2].ancho > 0);

  // Gráfica agrupada (evolución mensual) con mes convertido y mes sin tasa
  const agrupada = geometriaAgrupada(
    [
      { ingresos: "900.00", gastos: "350.00", neto: "550.00" },
      { ingresos: null, gastos: null, neto: null },
    ],
    400,
    200,
    20,
  );
  assert.equal(agrupada.meses[0].ingresos !== null, true);
  assert.equal(agrupada.meses[1].neto, null);
  assert.equal(etiquetaMes("2026-03"), "mar 26");
  assert.equal(posicionX(0, 1, 200, 10), 100);
  assert.equal(centroBanda(0, 2, 200, 10), 55);
  assert.deepEqual(indicesEtiquetas(12, 6), [0, 2, 4, 6, 8, 10]);

  // Filtro de patrimonio por cuenta con moneda USDT sin tasa vs cuenta en moneda base
  const patrimonioMultiMoneda = {
    monedaBase: "USD",
    fecha: "2026-12-12",
    filas: [
      {
        cuentaId: "cta-usd",
        nombre: "Cuenta USD",
        moneda: "USD",
        saldo: "1500.00",
        tasa: null,
        inversa: false,
        enBase: "1500.00",
      },
      {
        cuentaId: "cta-usdt",
        nombre: "Billetera USDT",
        moneda: "USDT",
        saldo: "300.00",
        tasa: null,
        inversa: false,
        enBase: null,
      },
    ],
    subtotales: [
      { codigo: "USD", simbolo: "$", subtotal: "1500.00", enBase: "1500.00" },
      { codigo: "USDT", simbolo: "USDT", subtotal: "300.00", enBase: null },
    ],
    total: null,
    faltantes: [{ origen: "USDT", destino: "USD" }],
  };

  const vistaTodas = aplicarFiltroCuenta(
    patrimonioMultiMoneda,
    null,
    "USD",
    (c) => c,
  );
  assert.equal(vistaTodas.consolidado, false);
  assert.equal(vistaTodas.faltantes.length, 1);

  const vistaSoloUsd = aplicarFiltroCuenta(
    patrimonioMultiMoneda,
    "cta-usd",
    "USD",
    (c) => c,
  );
  assert.equal(vistaSoloUsd.consolidado, true);
  assert.equal(vistaSoloUsd.total, "1500.00");
  assert.equal(vistaSoloUsd.faltantes.length, 0);

  const vistaSoloUsdt = aplicarFiltroCuenta(
    patrimonioMultiMoneda,
    "cta-usdt",
    "USD",
    (c) => c,
  );
  assert.equal(vistaSoloUsdt.consolidado, false);
  assert.equal(vistaSoloUsdt.total, null);
  assert.equal(vistaSoloUsdt.faltantes.length, 1);

  // Avisos por mes sin duplicados
  const avisos = avisosPorMes([
    {
      mes: "2026-04",
      tasaFaltante: null,
      faltantes: [
        { origen: "USDT", destino: "VES", fecha: "2026-04-12" },
        { origen: "USDT", destino: "VES", fecha: "2026-04-12" },
      ],
    },
  ]);
  assert.equal(avisos.length, 1);
  assert.equal(
    agruparPorMes(avisos[0].faltantes)[0].faltantes.length,
    1,
  );
});

test("botón de refresco sin reiniciar y flujo de registro de tasa faltante desde gráficas", () => {
  // 1. Botón de refresco en BarraSuperior / AppShell y AppProvider sin recargar toda la app
  const appShellSrc = leerArchivo("app/AppShell.tsx");
  const barraSuperiorSrc = leerArchivo("components/layout/BarraSuperior.tsx");
  assert.match(barraSuperiorSrc, /aria-label="Refrescar vista actual"/);
  assert.doesNotMatch(appShellSrc, /window\.location\.reload/);
  assert.doesNotMatch(barraSuperiorSrc, /window\.location\.reload/);
  assert.doesNotMatch(appShellSrc, /style=\{\{/);
  assert.doesNotMatch(barraSuperiorSrc, /style=\{\{/);

  const appProviderSrc = leerArchivo("app/AppProvider.tsx");
  assert.match(appProviderSrc, /refrescarVista/);
  assert.match(appProviderSrc, /versionVista/);
  assert.match(appProviderSrc, /key=\{versionVista\}/);

  // 2. Formulario unificado con vigencia y sin estilos en línea
  const formTasaSrc = leerArchivo("app/FormularioTasa.tsx");
  assert.match(formTasaSrc, /tasa-vigente-desde/);
  assert.match(formTasaSrc, /tasa-vigente-hasta/);
  assert.match(formTasaSrc, /vigenteDesde/);
  assert.match(formTasaSrc, /vigenteHasta/);
  assert.doesNotMatch(formTasaSrc, /style=\{\{/);

  // 3. Flujo desde AvisoTasasFaltantes y pantallas de informes/patrimonio
  const avisoSrc = leerArchivo("app/AvisoTasasFaltantes.tsx");
  assert.match(avisoSrc, /FormularioTasa/);
  assert.match(avisoSrc, /Registrar tasa faltante/);
  assert.match(avisoSrc, /onTasaRegistrada/);
  assert.doesNotMatch(avisoSrc, /style=\{\{/);

  for (const pantalla of [
    "app/informePatrimonio.tsx",
    "app/informeGastos.tsx",
    "app/informeEvolucion.tsx",
    "features/informes/PatrimonioView.tsx",
    "features/informes/InformeGastosView.tsx",
    "app/tasas.tsx",
  ]) {
    const src = leerArchivo(pantalla);
    assert.doesNotMatch(
      src,
      /style=\{\{/,
      `${pantalla} no debe contener estilos en línea`,
    );
  }
});