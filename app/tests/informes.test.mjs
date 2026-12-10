import test from "node:test";
import assert from "node:assert/strict";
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

const ANCHO = 600;
const ALTO = 200;
const MARGEN = 16;
const cerca = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a} ≠ ${b}`);

// ---------- Filtros ----------

test("el rango por defecto cubre los últimos 12 meses contando el actual", () => {
  assert.deepEqual(rangoPorDefecto("2026-12-06"), { desde: "2026-01-01", hasta: "2026-12-06" });
  assert.deepEqual(rangoPorDefecto("2026-11-30"), { desde: "2025-12-01", hasta: "2026-11-30" });
  assert.deepEqual(rangoPorDefecto("2026-01-15"), { desde: "2025-02-01", hasta: "2026-01-15" });
});

test("valida que el rango esté completo y en orden", () => {
  assert.equal(validarRango("2026-01-01", "2026-12-06"), null);
  assert.equal(validarRango("2026-12-06", "2026-12-06"), null);
  assert.match(validarRango("2026-12-07", "2026-12-06"), /posterior/);
  assert.match(validarRango("", "2026-12-06"), /Indica/);
  assert.match(validarRango("2026-01-01", ""), /Indica/);
});

// ---------- Tasas faltantes y valores en cero ----------
// «Sin datos» ya no se deduce en la interfaz: lo decide Rust (campo sinDatos).
// Aquí se prueba que un cero válido y un mes sin tasa se distinguen.

const T1 = { origen: "EUR", destino: "USD", fecha: "2025-12-31" };
const T2 = { origen: "VES", destino: "USD", fecha: "2025-12-31" };

test("un mes con valor 0 y sin avisos no genera aviso; uno con valor null sí", () => {
  const avisos = avisosPorMes([
    { mes: "2026-01", tasaFaltante: null, faltantes: [] }, // valor "0": dato válido
    { mes: "2026-02", tasaFaltante: T1, faltantes: [T1] }, // valor null: falta tasa
  ]);
  assert.deepEqual(avisos, [{ mes: "2026-02", faltantes: [T1] }]);
});

test("se conservan todos los avisos de un mes, no solo el primero", () => {
  const avisos = avisosPorMes([{ mes: "2025-12", tasaFaltante: T1, faltantes: [T1, T2] }]);
  assert.equal(avisos[0].faltantes.length, 2);
});

test("si la lista completa no llegó se usa el primer aviso", () => {
  assert.deepEqual(avisosPorMes([{ mes: "2025-12", tasaFaltante: T1 }]), [
    { mes: "2025-12", faltantes: [T1] },
  ]);
  assert.deepEqual(avisosPorMes([]), []);
});

test("las tasas faltantes planas se agrupan por mes y sin repetir", () => {
  const dic = { origen: "EUR", destino: "USD", fecha: "2025-12-15" };
  const ene = { origen: "EUR", destino: "USD", fecha: "2026-01-10" };
  assert.deepEqual(agruparPorMes([dic, ene, dic]), [
    { mes: "2025-12", faltantes: [dic] },
    { mes: "2026-01", faltantes: [ene] },
  ]);
  assert.deepEqual(agruparPorMes([]), []);
});

test("un saldo de cero se dibuja; solo la tasa faltante deja el punto sin dibujar", () => {
  const [cero, falta, otro] = puntosLinea(["0", null, "10"], ANCHO, ALTO, MARGEN);
  assert.ok(cero !== null);
  assert.equal(falta, null);
  assert.ok(otro !== null);
  const [barraCero, barraFalta] = segmentosBarras(["0", null]);
  assert.equal(barraCero.ancho, 0); // existe (no es null) aunque mida cero
  cerca(barraCero.inicio, 0);
  assert.equal(barraFalta, null);
  const geo = geometriaAgrupada(
    [{ ingresos: "0", gastos: "0", neto: "0" }],
    ANCHO,
    ALTO,
    MARGEN,
  );
  assert.ok(geo.meses[0].ingresos !== null && geo.meses[0].neto !== null);
});

// ---------- Filtro de cuenta en el patrimonio ----------

const fila = (cuentaId, moneda, saldo, enBase) => ({
  cuentaId,
  nombre: `Cuenta ${cuentaId}`,
  moneda,
  saldo,
  tasa: enBase === null || moneda === "USD" ? null : { origen: moneda, destino: "USD", valor: "1.1", fecha: "2026-11-30", fuente: "manual" },
  inversa: false,
  enBase,
});
const patrimonio = {
  monedaBase: "USD",
  fecha: "2026-11-30",
  filas: [fila("a", "USD", "100.00", "100.00"), fila("b", "EUR", "50.00", "55.00"), fila("c", "VES", "900.00", null)],
  subtotales: [],
  total: null, // falta la tasa de VES
  faltantes: [{ origen: "VES", destino: "USD" }],
};
const simbolo = (m) => m;

test("sin filtro de cuenta la vista es la del backend, sin recalcular nada", () => {
  const v = aplicarFiltroCuenta(patrimonio, null, "USD", simbolo);
  assert.equal(v.filas.length, 3);
  assert.equal(v.total, null);
  assert.equal(v.consolidado, false); // falta la tasa de VES
  assert.equal(v.filtrada, false);
});

test("al elegir una cuenta, total, subtotales, lista y composición reflejan solo esa cuenta", () => {
  const v = aplicarFiltroCuenta(patrimonio, "b", "USD", simbolo);
  assert.deepEqual(v.filas.map((f) => f.cuentaId), ["b"]);
  assert.equal(v.total, "55.00"); // su valor en base, ya calculado por Rust
  assert.equal(v.consolidado, true);
  assert.deepEqual(v.subtotales.map((s) => [s.codigo, s.subtotal, s.enBase]), [["EUR", "50.00", "55.00"]]);
  assert.deepEqual(v.faltantes, []); // la tasa de VES no afecta a una cuenta en EUR
});

test("una cuenta en moneda base usa su saldo y no necesita tasa", () => {
  const v = aplicarFiltroCuenta(patrimonio, "a", "USD", simbolo);
  assert.equal(v.total, "100.00");
  assert.equal(v.consolidado, true);
});

test("una cuenta cuya tasa falta no consolida y avisa solo de su moneda", () => {
  const v = aplicarFiltroCuenta(patrimonio, "c", "USD", simbolo);
  assert.equal(v.total, null);
  assert.equal(v.consolidado, false);
  assert.deepEqual(v.faltantes, [{ origen: "VES", destino: "USD" }]);
});

test("un saldo de cero en la cuenta elegida es un total válido, no «sin total»", () => {
  const p = { ...patrimonio, filas: [fila("z", "USD", "0.00", "0.00")], faltantes: [] };
  const v = aplicarFiltroCuenta(p, "z", "USD", simbolo);
  assert.equal(v.total, "0.00");
  assert.equal(v.consolidado, true);
});

test("una cuenta inexistente o sin consulta deja la vista vacía", () => {
  const v = aplicarFiltroCuenta(patrimonio, "no-existe", "USD", simbolo);
  assert.equal(v.filas.length, 0);
  assert.equal(v.consolidado, false);
  assert.equal(aplicarFiltroCuenta(null, null, "USD", simbolo).filas.length, 0);
});

// ---------- Barras horizontales ----------

test("las barras son proporcionales al mayor valor", () => {
  const [a, b, c] = segmentosBarras(["100", "50", "0"]);
  assert.equal(a.ancho, 1);
  assert.equal(b.ancho, 0.5);
  assert.equal(c.ancho, 0);
  for (const s of [a, b, c]) cerca(s.inicio, 0); // todas nacen del cero
});

test("una barra con tasa faltante no se dibuja", () => {
  assert.equal(segmentosBarras(["10", null])[1], null);
});

test("los negativos se dibujan desde el cero hacia la izquierda", () => {
  const [neg, pos] = segmentosBarras(["-50", "150"]);
  assert.deepEqual(neg, { inicio: 0, ancho: 0.25 });
  assert.deepEqual(pos, { inicio: 0.25, ancho: 0.75 });
});

test("sin valores no hay barras ni divisiones entre cero", () => {
  assert.deepEqual(segmentosBarras([]), []);
  for (const s of segmentosBarras(["0", "0"])) {
    assert.equal(s.ancho, 0);
    assert.ok(Number.isFinite(s.inicio));
  }
});

// ---------- Línea de evolución ----------

test("la línea ocupa el área útil: mínimo abajo y máximo arriba", () => {
  const [p0, p1] = puntosLinea(["10", "30"], ANCHO, ALTO, MARGEN);
  assert.deepEqual(p0, { x: MARGEN, y: ALTO - MARGEN });
  assert.deepEqual(p1, { x: ANCHO - MARGEN, y: MARGEN });
});

test("un mes sin tasa no se dibuja y corta la línea", () => {
  const puntos = puntosLinea(["10", null, "30", "20"], ANCHO, ALTO, MARGEN);
  assert.equal(puntos[1], null);
  const trazo = trazoLinea(puntos);
  assert.equal(trazo.match(/M/g).length, 2); // dos tramos separados
  assert.equal(trazo.match(/L/g).length, 1);
});

test("valores iguales quedan centrados y sin valores no hay línea", () => {
  const puntos = puntosLinea(["5", "5"], ANCHO, ALTO, MARGEN);
  assert.equal(puntos[0].y, ALTO / 2);
  assert.deepEqual(puntosLinea([null, null], ANCHO, ALTO, MARGEN), [null, null]);
  assert.equal(trazoLinea([null, null]), "");
});

test("un solo mes se dibuja en el centro", () => {
  assert.equal(posicionX(0, 1, ANCHO, MARGEN), ANCHO / 2);
});

// ---------- Barras agrupadas (evolución mensual) ----------

test("ingresos, gastos y neto comparten escala y el cero queda en su sitio", () => {
  const geo = geometriaAgrupada(
    [
      { ingresos: "100", gastos: "60", neto: "40" },
      { ingresos: "20", gastos: "70", neto: "-50" },
    ],
    ANCHO,
    ALTO,
    MARGEN,
  );
  // Rango de -50 a 100: el cero está a 2/3 del área desde arriba.
  cerca(geo.cero, MARGEN + (2 / 3) * (ALTO - 2 * MARGEN));
  const [m0, m1] = geo.meses;
  assert.equal(m0.ingresos.y, MARGEN); // el máximo toca el borde superior
  cerca(m0.ingresos.y + m0.ingresos.alto, geo.cero); // las barras nacen del cero
  cerca(m0.gastos.y + m0.gastos.alto, geo.cero);
  assert.ok(m1.neto.y > geo.cero); // neto negativo: por debajo del cero
  assert.equal(m1.neto.y, ALTO - MARGEN);
});

test("un mes sin tasa no dibuja sus barras ni su neto", () => {
  const geo = geometriaAgrupada(
    [
      { ingresos: "10", gastos: "5", neto: "5" },
      { ingresos: null, gastos: null, neto: null },
    ],
    ANCHO,
    ALTO,
    MARGEN,
  );
  assert.equal(geo.meses[1].ingresos, null);
  assert.equal(geo.meses[1].gastos, null);
  assert.equal(geo.meses[1].neto, null);
});

test("cada mes ocupa su banda y sin meses no hay geometría", () => {
  assert.equal(centroBanda(0, 1, ANCHO, MARGEN), ANCHO / 2);
  assert.ok(centroBanda(0, 12, ANCHO, MARGEN) < centroBanda(11, 12, ANCHO, MARGEN));
  assert.deepEqual(geometriaAgrupada([], ANCHO, ALTO, MARGEN).meses, []);
});

// ---------- Etiquetas de meses ----------

test("los meses se etiquetan en español con el año corto", () => {
  assert.equal(etiquetaMes("2026-01"), "ene 26");
  assert.equal(etiquetaMes("2025-12"), "dic 25");
  assert.equal(etiquetaMes("texto"), "texto");
});

test("como máximo 6 etiquetas para que se lean a 360 px", () => {
  assert.deepEqual(indicesEtiquetas(12), [0, 2, 4, 6, 8, 10]);
  assert.deepEqual(indicesEtiquetas(3), [0, 1, 2]);
  assert.deepEqual(indicesEtiquetas(0), []);
  assert.ok(indicesEtiquetas(24).length <= 6);
});