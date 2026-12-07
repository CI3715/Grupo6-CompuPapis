import assert from "node:assert/strict";
import test from "node:test";
import {
  CATEGORIA_DEFECTO_GRUPO,
  DATOS_PRUEBA_HISTORIAL,
  aceptarSugerenciaActual,
  aplicarSugerenciaEnFormulario,
  categoriaCompatibleConBackend,
  combinarCategoriasConPrueba,
  construirIndiceSugerencias,
  extraerPalabrasSignificativas,
  guardarCategoriaGrupoLocal,
  leerCategoriaGrupoLocal,
  leerHistorialAprendidoLocal,
  normalizarTextoCompra,
  registrarAprendizajeLocal,
  resolverCategoriaGrupo,
  seleccionarCategoriaManual,
  sugerirCategoriaLocal,
  sugerirDesdeIndice,
} from "../lib/sugerencias.ts";

function crearStorageMemoria() {
  const mapa = new Map();
  return {
    getItem(k) {
      return mapa.has(k) ? mapa.get(k) : null;
    },
    setItem(k, v) {
      mapa.set(k, String(v));
    },
    removeItem(k) {
      mapa.delete(k);
    },
  };
}

const CATEGORIAS_CON_SUBS = combinarCategoriasConPrueba([]);

test("tabla de ejemplos de la Sección 2.4 del PDF (coincidencia exacta, palabras, diccionario y sin sugerencia)", () => {
  const casos = [
    {
      texto: "MERCADO DEL SÁBADO",
      esperado: "Alimentación › Mercado",
      origen: "historial_exacto",
    },
    {
      texto: "mercado",
      esperado: "Alimentación › Mercado",
      origen: "historial_palabras",
    },
    {
      texto: "gasolina",
      esperado: "Transporte › Gasolina",
      origen: "historial_palabras",
    },
    {
      texto: "farmacia",
      esperado: "Salud",
      origen: "diccionario",
    },
    {
      texto: "regalo para ana",
      esperado: null,
      origen: null,
    },
  ];

  for (const caso of casos) {
    const res = sugerirCategoriaLocal(
      caso.texto,
      DATOS_PRUEBA_HISTORIAL,
      CATEGORIAS_CON_SUBS,
    );
    if (caso.esperado === null) {
      assert.equal(
        res,
        null,
        `Para "${caso.texto}" no debe sugerirse nada ni adivinar Otros gastos`,
      );
    } else {
      assert.ok(res, `Se esperaba sugerencia para "${caso.texto}"`);
      assert.equal(res.etiqueta, caso.esperado);
      assert.equal(res.origen, caso.origen);
      assert.ok(res.motivo.length > 0, "Toda sugerencia debe incluir motivo");
    }
  }
});

test("normaliza acentos/signos, ignora palabras vacías, desempata por uso más reciente y excluye archivadas", () => {
  assert.equal(
    normalizarTextoCompra("  ¡Mercado   del Sábado!  "),
    "mercado del sabado",
  );
  assert.deepEqual(extraerPalabrasSignificativas("compra de pan con la tia"), [
    "compra",
    "pan",
    "tia",
  ]);

  // Empate: dos categorías con igual frecuencia para "compra especial" -> gana la más reciente
  const historialEmpate = [
    {
      nota: "Compra especial",
      categoriaValor: "Alimentación › Mercado",
      categoriaEtiqueta: "Alimentación › Mercado",
      fecha: "2026-11-01",
      orden: 1,
    },
    {
      nota: "Compra especial",
      categoriaValor: "Servicios",
      categoriaEtiqueta: "Servicios",
      fecha: "2026-11-15",
      orden: 2,
    },
  ];
  const resEmpate = sugerirCategoriaLocal(
    "compra especial",
    historialEmpate,
    CATEGORIAS_CON_SUBS,
  );
  assert.equal(resEmpate?.etiqueta, "Servicios");

  // Categoría archivada: si Salud está archivada, "farmacia" no sugiere Salud
  const categoriasConArchivadas = CATEGORIAS_CON_SUBS.map((c) =>
    c.nombre === "Salud" || c.nombre === "Mercado"
      ? { ...c, archivada: true }
      : c,
  );
  assert.equal(
    sugerirCategoriaLocal("farmacia", [], categoriasConArchivadas),
    null,
  );
  // Y "Mercado" archivada no se sugiere desde el historial
  const resMercadoArchivada = sugerirCategoriaLocal(
    "MERCADO DEL SÁBADO",
    DATOS_PRUEBA_HISTORIAL,
    categoriasConArchivadas,
  );
  assert.notEqual(resMercadoArchivada?.etiqueta, "Alimentación › Mercado");
});

test("flujo de presentación, aceptación, selección manual y aprendizaje al corregir sugerencia", () => {
  const storage = crearStorageMemoria();

  // Estado inicial al abrir formulario de gasto: campo vacío
  let estado = {
    categoriaSeleccionada: "",
    seleccionManual: false,
    sugerencia: null,
    mostrandoComoSugerida: false,
  };

  // Usuario escribe "farmacia" -> sugiere Salud marcada como Sugerida
  const sugFarmacia = sugerirCategoriaLocal(
    "farmacia",
    leerHistorialAprendidoLocal(() => storage),
    CATEGORIAS_CON_SUBS,
  );
  estado = aplicarSugerenciaEnFormulario(estado, sugFarmacia);
  assert.equal(estado.categoriaSeleccionada, "Salud");
  assert.equal(estado.mostrandoComoSugerida, true);
  assert.equal(estado.seleccionManual, false);

  // Usuario cambia manualmente la sugerencia antes de confirmar -> elige "Otros gastos" o "Alimentación › Mercado"
  estado = seleccionarCategoriaManual(estado, "Alimentación › Mercado");
  assert.equal(estado.categoriaSeleccionada, "Alimentación › Mercado");
  assert.equal(estado.seleccionManual, true);
  assert.equal(estado.mostrandoComoSugerida, false);

  // Si decide volver a aceptar la sugerencia propuesta antes de guardar
  estado = aceptarSugerenciaActual(estado);
  assert.equal(estado.categoriaSeleccionada, "Salud");
  assert.equal(estado.mostrandoComoSugerida, true);

  // Vuelve a elegir manualmente y confirma el gasto: alimenta el historial
  estado = seleccionarCategoriaManual(estado, "Alimentación › Mercado");
  const historialActualizado = registrarAprendizajeLocal(
    "farmacia",
    estado.categoriaSeleccionada,
    "2026-12-01",
    () => storage,
  );

  // La próxima vez que escriba "farmacia", gana su elección sobre el diccionario de fábrica
  const nuevaSugerencia = sugerirCategoriaLocal(
    "farmacia",
    historialActualizado,
    CATEGORIAS_CON_SUBS,
  );
  assert.equal(nuevaSugerencia?.etiqueta, "Alimentación › Mercado");
  assert.equal(nuevaSugerencia?.origen, "historial_exacto");

  // Si escribe algo sin coincidencia sin selección manual -> el campo queda vacío
  const sinSug = aplicarSugerenciaEnFormulario(
    {
      categoriaSeleccionada: "Salud",
      seleccionManual: false,
      sugerencia: sugFarmacia,
      mostrandoComoSugerida: true,
    },
    null,
  );
  assert.equal(sinSug.categoriaSeleccionada, "");
  assert.equal(sinSug.mostrandoComoSugerida, false);
});

test("rendimiento: con 50.000 movimientos la sugerencia responde en menos de 200 ms", () => {
  const historialMasivo = [];
  for (let i = 0; i < 50_000; i += 1) {
    historialMasivo.push({
      nota: i % 2 === 0 ? `Compra supermercado lote ${i}` : `Pago taxi ${i}`,
      categoriaValor:
        i % 2 === 0 ? "Alimentación › Mercado" : "Transporte › Taxi",
      categoriaEtiqueta:
        i % 2 === 0 ? "Alimentación › Mercado" : "Transporte › Taxi",
      fecha: "2026-11-15",
      orden: i + 1,
    });
  }
  const indice = construirIndiceSugerencias(
    historialMasivo,
    CATEGORIAS_CON_SUBS,
  );
  const inicio = performance.now();
  const res = sugerirDesdeIndice("supermercado semanal", indice);
  const duracionMs = performance.now() - inicio;

  assert.equal(res?.etiqueta, "Alimentación › Mercado");
  assert.ok(
    duracionMs < 200,
    `La consulta tardó ${duracionMs.toFixed(2)} ms (límite 200 ms)`,
  );
});

test("configuración de categoría por grupo: muestra 'Otros gastos' por defecto y guarda elección por grupo", () => {
  const storage = crearStorageMemoria();

  // Sin categoría elegida -> devuelve null y resuelve a "Otros gastos"
  const inicial = leerCategoriaGrupoLocal(
    "usr-1",
    "grupo-viaje",
    () => storage,
  );
  assert.equal(inicial, null);
  const estadoInicial = resolverCategoriaGrupo(
    "grupo-viaje",
    inicial,
    CATEGORIAS_CON_SUBS,
  );
  assert.equal(estadoInicial.categoriaMostrada, CATEGORIA_DEFECTO_GRUPO);
  assert.equal(estadoInicial.esPorDefecto, true);

  // Elegir subcategoría para el grupo
  const guardada = guardarCategoriaGrupoLocal(
    "usr-1",
    "grupo-viaje",
    "Alimentación › Restaurantes",
    () => storage,
  );
  assert.equal(guardada, "Alimentación › Restaurantes");

  const leida = leerCategoriaGrupoLocal("usr-1", "grupo-viaje", () => storage);
  const estadoGuardado = resolverCategoriaGrupo(
    "grupo-viaje",
    leida,
    CATEGORIAS_CON_SUBS,
  );
  assert.equal(estadoGuardado.categoriaMostrada, "Alimentación › Restaurantes");
  assert.equal(estadoGuardado.esPorDefecto, false);

  // Otro grupo sigue independiente mostrando "Otros gastos"
  const otroGrupo = leerCategoriaGrupoLocal(
    "usr-1",
    "grupo-oficina",
    () => storage,
  );
  const estadoOtro = resolverCategoriaGrupo(
    "grupo-oficina",
    otroGrupo,
    CATEGORIAS_CON_SUBS,
  );
  assert.equal(estadoOtro.categoriaMostrada, CATEGORIA_DEFECTO_GRUPO);
  assert.equal(estadoOtro.esPorDefecto, true);

  // Si la categoría elegida se archiva, cae limpiamente a "Otros gastos"
  const sinRestaurantes = CATEGORIAS_CON_SUBS.map((c) =>
    c.nombre === "Restaurantes" ? { ...c, archivada: true } : c,
  );
  const estadoArchivada = resolverCategoriaGrupo(
    "grupo-viaje",
    leida,
    sinRestaurantes,
  );
  assert.equal(estadoArchivada.categoriaMostrada, CATEGORIA_DEFECTO_GRUPO);
  assert.equal(estadoArchivada.esPorDefecto, true);

  // Restablecer a por defecto ("Otros gastos" o null)
  const limpiada = guardarCategoriaGrupoLocal(
    "usr-1",
    "grupo-viaje",
    null,
    () => storage,
  );
  assert.equal(limpiada, null);
  assert.equal(
    leerCategoriaGrupoLocal("usr-1", "grupo-viaje", () => storage),
    null,
  );

  // Compatibilidad con backend actual de categorías planas
  const planas = [
    { nombre: "Alimentación", tipo: "gasto" },
    { nombre: "Salud", tipo: "gasto" },
  ];
  assert.equal(
    categoriaCompatibleConBackend("Alimentación › Mercado", planas),
    "Alimentación",
  );
  assert.equal(categoriaCompatibleConBackend("Salud", planas), "Salud");
});
