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
import { rangoPorDefecto, sinDatos, validarRango } from "../lib/informes.ts";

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

// ---------- Estado «sin datos» ----------

test("sin datos cuando no hay valores, todo es cero o todo falta", () => {
  assert.equal(sinDatos([]), true);
  assert.equal(sinDatos(["0", "0.00", null]), true);
  assert.equal(sinDatos([null, null]), true);
  assert.equal(sinDatos(["0", "12.50"]), false);
  assert.equal(sinDatos(["-3.00"]), false);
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