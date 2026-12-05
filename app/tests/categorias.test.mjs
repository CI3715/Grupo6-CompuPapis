import test from "node:test";
import assert from "node:assert/strict";
import {
  agruparActivas,
  contarDuplicadas,
  contarSubcategorias,
  listarArchivadas,
} from "../lib/categorias.ts";
import {
  buscarCategoriaActiva,
  nombreCategoriaActiva,
  opcionesActivas,
  primeraCategoriaId,
  rutaCategoriaActiva,
} from "../lib/opcionesCategoria.ts";
import { normalizarError } from "../lib/utilidades.ts";

const n = (id, nombre, tipo, padreId = null, extra = {}) => ({
  id,
  nombre,
  tipo,
  padreId,
  archivada: false,
  hermanaDuplicada: false,
  ...extra,
});

const nombres = (lista) => lista.map((x) => x.nombre);

// ---------- Pantalla de categorías: dos niveles ----------

test("agrupa en dos niveles y separa gastos de ingresos", () => {
  const nodos = [
    n("g1", "Alimentación", "gasto"),
    n("g1a", "Mercado", "gasto", "g1"),
    n("g1b", "Restaurantes", "gasto", "g1"),
    n("i1", "Salario", "ingreso"),
    n("i1a", "Bono", "ingreso", "i1"),
  ];
  const gastos = agruparActivas(nodos, "gasto");
  const ingresos = agruparActivas(nodos, "ingreso");

  assert.equal(gastos.length, 1);
  assert.equal(gastos[0].categoria.nombre, "Alimentación");
  assert.deepEqual(nombres(gastos[0].subcategorias), ["Mercado", "Restaurantes"]);
  assert.equal(ingresos.length, 1);
  assert.deepEqual(nombres(ingresos[0].subcategorias), ["Bono"]);
  assert.equal(contarSubcategorias(gastos), 2);
  assert.equal(contarSubcategorias(ingresos), 1);
});

test("ordena alfabéticamente ignorando acentos y mayúsculas", () => {
  const nodos = [
    n("a", "Zapatos", "gasto"),
    n("b", "Ámbar", "gasto"),
    n("c", "bono", "gasto"),
  ];
  assert.deepEqual(
    nombres(agruparActivas(nodos, "gasto").map((g) => g.categoria)),
    ["Ámbar", "bono", "Zapatos"],
  );
});

test("estado vacío: sin categorías no hay grupos ni subcategorías", () => {
  assert.deepEqual(agruparActivas([], "gasto"), []);
  assert.equal(contarSubcategorias([]), 0);
});

test("una categoría sin subcategorías aparece con lista vacía", () => {
  const grupos = agruparActivas([n("g3", "Otros gastos", "gasto")], "gasto");
  assert.equal(grupos.length, 1);
  assert.deepEqual(grupos[0].subcategorias, []);
});

// ---------- Archivadas ----------

test("las archivadas no aparecen en la lista activa", () => {
  const nodos = [
    n("g1", "Alimentación", "gasto"),
    n("g1a", "Mercado", "gasto", "g1", { archivada: true }),
    n("g4", "Gimnasio", "gasto", null, { archivada: true }),
  ];
  const grupos = agruparActivas(nodos, "gasto");
  assert.deepEqual(nombres(grupos.map((g) => g.categoria)), ["Alimentación"]);
  assert.deepEqual(grupos[0].subcategorias, []);
});

test("una subcategoría activa de un padre archivado no se muestra", () => {
  const nodos = [
    n("g1", "Alimentación", "gasto", null, { archivada: true }),
    n("g1a", "Mercado", "gasto", "g1"),
  ];
  assert.deepEqual(agruparActivas(nodos, "gasto"), []);
});

test("lista las archivadas por tipo con el nombre de su categoría padre", () => {
  const nodos = [
    n("g2", "Transporte", "gasto"),
    n("g2a", "Taxi", "gasto", "g2", { archivada: true }),
    n("g4", "Gimnasio", "gasto", null, { archivada: true }),
    n("i2", "Freelance antiguo", "ingreso", null, { archivada: true }),
  ];
  const gastos = listarArchivadas(nodos, "gasto");
  assert.deepEqual(
    gastos.map((a) => [a.nodo.nombre, a.padreNombre]),
    [
      ["Gimnasio", null],
      ["Taxi", "Transporte"],
    ],
  );
  assert.deepEqual(nombres(listarArchivadas(nodos, "ingreso").map((a) => a.nodo)), [
    "Freelance antiguo",
  ]);
});

test("archivada cuyo padre no está en la lista usa un nombre de respaldo", () => {
  const nodos = [n("x", "Huérfana", "gasto", "no-existe", { archivada: true })];
  assert.equal(listarArchivadas(nodos, "gasto")[0].padreNombre, "otra categoría");
});

test("sin archivadas la lista queda vacía", () => {
  assert.deepEqual(listarArchivadas([n("g1", "Alimentación", "gasto")], "gasto"), []);
});

// ---------- Hermanas con nombre duplicado ----------

test("cuenta solo las duplicadas activas", () => {
  const nodos = [
    n("a", "Mercado", "gasto", "g1", { hermanaDuplicada: true }),
    n("b", "Mercado", "gasto", "g1", { hermanaDuplicada: true }),
    n("c", "Taxi", "gasto", "g2", { archivada: true, hermanaDuplicada: true }),
    n("d", "Bono", "ingreso", "i1"),
  ];
  assert.equal(contarDuplicadas(nodos), 2);
  assert.equal(contarDuplicadas([]), 0);
});

// ---------- Formulario de movimientos: opciones activas ----------

const libro = [
  n("g1", "Alimentación", "gasto"),
  n("g1a", "Mercado", "gasto", "g1"),
  n("g1b", "Restaurantes", "gasto", "g1", { archivada: true }),
  n("g2", "Transporte", "gasto"),
  n("g3", "Gimnasio", "gasto", null, { archivada: true }),
  n("i1", "Salario", "ingreso"),
  n("i1a", "Bono", "ingreso", "i1"),
];

test("el selector ofrece solo categorías y subcategorías activas del tipo", () => {
  const gastos = opcionesActivas(libro, "gasto");
  assert.deepEqual(
    gastos.map((g) => [g.categoria.nombre, nombres(g.subcategorias)]),
    [
      ["Alimentación", ["Mercado"]],
      ["Transporte", []],
    ],
  );
  const ingresos = opcionesActivas(libro, "ingreso");
  assert.deepEqual(
    ingresos.map((g) => [g.categoria.nombre, nombres(g.subcategorias)]),
    [["Salario", ["Bono"]]],
  );
});

test("la selección por defecto es la primera categoría activa del tipo", () => {
  assert.equal(primeraCategoriaId(libro, "gasto"), "g1");
  assert.equal(primeraCategoriaId(libro, "ingreso"), "i1");
});

test("al cambiar de gasto a ingreso se elige la primera del nuevo tipo", () => {
  assert.notEqual(primeraCategoriaId(libro, "gasto"), primeraCategoriaId(libro, "ingreso"));
});

test("sin categorías activas del tipo la selección queda vacía", () => {
  assert.equal(primeraCategoriaId([], "gasto"), "");
  assert.equal(
    primeraCategoriaId([n("g3", "Gimnasio", "gasto", null, { archivada: true })], "gasto"),
    "",
  );
  // una subcategoría nunca es la selección por defecto
  assert.equal(primeraCategoriaId([n("g1a", "Mercado", "gasto", "g1")], "gasto"), "");
});

test("muestra la ruta con el nombre actual de la categoría o subcategoría", () => {
  assert.equal(rutaCategoriaActiva(libro, "g2"), "Transporte");
  assert.equal(rutaCategoriaActiva(libro, "g1a"), "Alimentación › Mercado");
});

test("tras renombrar, el mismo id muestra el nombre nuevo", () => {
  const renombrado = libro.map((x) => (x.id === "g1a" ? { ...x, nombre: "Verduras" } : x));
  assert.equal(rutaCategoriaActiva(renombrado, "g1a"), "Alimentación › Verduras");
  assert.equal(nombreCategoriaActiva(renombrado, "g1a"), "Verduras");
});

test("una categoría archivada, inexistente o con padre archivado no está disponible", () => {
  assert.equal(rutaCategoriaActiva(libro, "g3"), null);
  assert.equal(rutaCategoriaActiva(libro, "no-existe"), null);
  assert.equal(nombreCategoriaActiva(libro, "g3"), null);
  const padreArchivado = [
    n("g1", "Alimentación", "gasto", null, { archivada: true }),
    n("g1a", "Mercado", "gasto", "g1"),
  ];
  assert.equal(rutaCategoriaActiva(padreArchivado, "g1a"), null);
});

test("busca una categoría activa por nombre sin distinguir mayúsculas ni espacios", () => {
  assert.equal(buscarCategoriaActiva(libro, "gasto", "  transporte "), "g2");
  assert.equal(buscarCategoriaActiva(libro, "gasto", "Mercado"), null); // es subcategoría
  assert.equal(buscarCategoriaActiva(libro, "gasto", "Gimnasio"), null); // archivada
  assert.equal(buscarCategoriaActiva(libro, "ingreso", "Transporte"), null); // otro tipo
});

// ---------- Contrato de errores que usa la pantalla ----------

test("un error de dominio conserva campo y mensaje (se muestra como motivo)", () => {
  assert.deepEqual(
    normalizarError({ campo: "categoria", mensaje: "Tiene movimientos registrados." }),
    { campo: "categoria", mensaje: "Tiene movimientos registrados." },
  );
});

test("un fallo técnico se normaliza como «general» (no se ofrece archivar)", () => {
  for (const raro of ["command not found", null, undefined, 42, { campo: "x" }, { mensaje: "y" }]) {
    assert.equal(normalizarError(raro).campo, "general");
  }
});