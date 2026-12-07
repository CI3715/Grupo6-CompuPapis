import assert from "node:assert/strict";
import test from "node:test";
import {
  anchoBarraPorcentaje,
  describirResultadoAvance,
  desplazarMes,
  etiquetaEstadoPresupuesto,
  formatearMesLegible,
  mesDesdeFechaIso,
  nombreCategoriaConPadre,
  rangoMesEnCurso,
  resumirEstadosPresupuestos,
  tituloAvisoPresupuesto,
  validarFormularioPresupuesto,
  validarRangoInforme,
} from "../lib/presupuestos.ts";

test("estados de presupuesto y barra de avance: en orden, cerca del límite y excedido", () => {
  const enOrden = describirResultadoAvance({
    tipo: "calculado",
    gastadoEnBase: { cantidad: "20000.00", moneda: "VES" },
    porcentajeMostrado: 33,
    estado: "en_orden",
    montoExcedido: null,
  });
  assert.equal(enOrden.calculado, true);
  assert.equal(enOrden.etiquetaEstado, "En orden");
  assert.equal(enOrden.porcentajeTexto, "33%");
  assert.equal(enOrden.anchoBarra, 33);

  const cerca = describirResultadoAvance({
    tipo: "calculado",
    gastadoEnBase: { cantidad: "51610.00", moneda: "VES" },
    porcentajeMostrado: 86,
    estado: "cerca_del_limite",
    montoExcedido: null,
  });
  assert.equal(cerca.etiquetaEstado, "Cerca del límite");
  assert.equal(cerca.porcentajeTexto, "86%");
  assert.equal(cerca.anchoBarra, 86);

  const excedido = describirResultadoAvance({
    tipo: "calculado",
    gastadoEnBase: { cantidad: "60610.00", moneda: "VES" },
    porcentajeMostrado: 101,
    estado: "excedido",
    montoExcedido: { cantidad: "610.00", moneda: "VES" },
  });
  assert.equal(excedido.etiquetaEstado, "Excedido");
  assert.equal(excedido.porcentajeTexto, "101%");
  assert.equal(excedido.anchoBarra, 100);
  assert.equal(anchoBarraPorcentaje(-5), 0);
  assert.equal(
    etiquetaEstadoPresupuesto("cerca_del_limite"),
    "Cerca del límite",
  );
});

test("tasa faltante (INV-02): nunca presenta porcentaje ni barra y expone la tasa faltante", () => {
  const pendiente = describirResultadoAvance({
    tipo: "pendiente_por_tasas_faltantes",
    tasasFaltantes: [
      {
        origen: "USD",
        destino: "VES",
        fecha: "2026-11-10",
        mensaje:
          "Falta una tasa de cambio de USD a VES para la fecha 2026-11-10.",
      },
    ],
    subtotalesPorMoneda: [{ codigo: "USD", simbolo: "$", subtotal: "30.00" }],
  });

  assert.equal(pendiente.calculado, false);
  assert.equal(pendiente.etiquetaEstado, "Tasa faltante");
  assert.equal(pendiente.porcentajeTexto, null);
  assert.equal(pendiente.anchoBarra, null);
  assert.equal(pendiente.claseBarra, null);
  assert.deepEqual(pendiente.tasasFaltantes, [
    "Falta una tasa de cambio de USD a VES para la fecha 2026-11-10.",
  ]);
});

test("validaciones del formulario de presupuesto (límite positivo y umbral 1..99)", () => {
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "",
      monto: "60000",
      umbral: "80",
    })?.campo,
    "categoria",
  );
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "0",
      umbral: "80",
    })?.campo,
    "monto",
  );
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "-50",
      umbral: "80",
    })?.campo,
    "monto",
  );
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "60000.00",
      umbral: "0",
    })?.campo,
    "umbral",
  );
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "60000.00",
      umbral: "100",
    })?.campo,
    "umbral",
  );
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "60000.00",
      umbral: "80",
    }),
    null,
  );
  // Umbral vacío es válido porque usa 80% por defecto
  assert.equal(
    validarFormularioPresupuesto({
      categoriaId: "cat-1",
      monto: "60000,50",
      umbral: "",
    }),
    null,
  );
});

test("rango del informe, meses calendario y validación de fechas", () => {
  assert.equal(mesDesdeFechaIso("2026-11-15"), "2026-11");
  assert.deepEqual(rangoMesEnCurso("2026-11-15"), {
    desde: "2026-11-01",
    hasta: "2026-11-30",
  });
  // Año bisiesto: febrero de 2024 tiene 29 días
  assert.deepEqual(rangoMesEnCurso("2024-02-10"), {
    desde: "2024-02-01",
    hasta: "2024-02-29",
  });
  assert.equal(desplazarMes("2026-01", -1), "2025-12");
  assert.equal(desplazarMes("2026-12", 1), "2027-01");
  assert.equal(formatearMesLegible("2026-11"), "noviembre de 2026");

  assert.equal(validarRangoInforme("2026-11-20", "2026-11-10")?.campo, "desde");
  assert.equal(validarRangoInforme("", "2026-11-10")?.campo, "desde");
  assert.equal(validarRangoInforme("2026-11-01", "2026-11-30"), null);
});

test("resumen de estados, ruta de subcategoría y títulos de avisos de presupuesto", () => {
  const resumen = resumirEstadosPresupuestos([
    {
      presupuesto: {
        categoriaId: "c1",
        categoriaNombre: "Alimentación",
        monto: { cantidad: "60000.00", moneda: "VES" },
        umbralAviso: 80,
        vigenteDesde: "2026-11",
      },
      gasto: {
        categoriaId: "c1",
        categoriaNombre: "Alimentación",
        mes: "2026-11",
        monedaBase: "VES",
        totalEnBase: { cantidad: "20000.00", moneda: "VES" },
        subtotalesPorMoneda: [],
        cantidadGastos: 1,
        tasasFaltantes: [],
        detalle: [],
      },
      resultado: {
        tipo: "calculado",
        gastadoEnBase: { cantidad: "20000.00", moneda: "VES" },
        porcentajeMostrado: 33,
        estado: "en_orden",
        montoExcedido: null,
      },
    },
    {
      presupuesto: {
        categoriaId: "c2",
        categoriaNombre: "Transporte",
        monto: { cantidad: "100.00", moneda: "USD" },
        umbralAviso: 80,
        vigenteDesde: "2026-11",
      },
      gasto: {
        categoriaId: "c2",
        categoriaNombre: "Transporte",
        mes: "2026-11",
        monedaBase: "USD",
        totalEnBase: null,
        subtotalesPorMoneda: [],
        cantidadGastos: 1,
        tasasFaltantes: [
          {
            origen: "VES",
            destino: "USD",
            fecha: "2026-11-02",
            mensaje: "Falta tasa VES/USD",
          },
        ],
        detalle: [],
      },
      resultado: {
        tipo: "pendiente_por_tasas_faltantes",
        tasasFaltantes: [
          {
            origen: "VES",
            destino: "USD",
            fecha: "2026-11-02",
            mensaje: "Falta tasa VES/USD",
          },
        ],
        subtotalesPorMoneda: [],
      },
    },
  ]);

  assert.deepEqual(resumen, {
    total: 2,
    enOrden: 1,
    cercaDelLimite: 0,
    excedidos: 0,
    pendientesTasa: 1,
  });

  const nodos = [
    {
      id: "cat-1",
      nombre: "Alimentación",
      tipo: "gasto",
      padreId: null,
      archivada: false,
      hermanaDuplicada: false,
    },
    {
      id: "sub-1",
      nombre: "Mercado",
      tipo: "gasto",
      padreId: "cat-1",
      archivada: false,
      hermanaDuplicada: false,
    },
  ];
  assert.equal(
    nombreCategoriaConPadre(nodos, "sub-1", "Mercado"),
    "Alimentación › Mercado",
  );
  assert.equal(
    nombreCategoriaConPadre(nodos, "cat-1", "Alimentación"),
    "Alimentación",
  );

  assert.equal(
    tituloAvisoPresupuesto({
      categoriaId: "cat-1",
      categoriaNombre: "Alimentación",
      mes: "2026-11",
      tipo: "cerca_del_limite",
      gastadoEnBase: { cantidad: "51610.00", moneda: "VES" },
      limite: { cantidad: "60000.00", moneda: "VES" },
      porcentajeMostrado: 86,
      umbralAviso: 80,
      montoExcedido: null,
      mensaje: "Llevas el 86% de tu presupuesto de Alimentación.",
    }),
    "Cerca del límite: Alimentación",
  );

  assert.equal(
    tituloAvisoPresupuesto({
      categoriaId: "cat-1",
      categoriaNombre: "Alimentación",
      mes: "2026-11",
      tipo: "excedido",
      gastadoEnBase: { cantidad: "60610.00", moneda: "VES" },
      limite: { cantidad: "60000.00", moneda: "VES" },
      porcentajeMostrado: 101,
      umbralAviso: 80,
      montoExcedido: { cantidad: "610.00", moneda: "VES" },
      mensaje: "Excediste tu presupuesto de Alimentación.",
    }),
    "Presupuesto excedido: Alimentación",
  );
});
