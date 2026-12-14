import assert from "node:assert/strict";
import { dividirGasto } from "../lib/division.ts";
const participantes = ["carla", "ana", "beto"].map((nombre_usuario) => ({
  id: nombre_usuario,
  nombre_usuario,
  valor: "",
}));
const partes = dividirGasto("100.00", "iguales", participantes);
assert.deepEqual(
  partes.map((p) => p.monto),
  ["33.34", "33.33", "33.33"],
);
assert.equal(partes[0].residuo, true);
const porcentajes = participantes.map((p) => ({
  ...p,
  valor: p.id === "carla" ? "33.34" : "33.33",
}));
assert.deepEqual(
  dividirGasto("10.00", "porcentajes", porcentajes).map((p) => p.monto),
  ["3.34", "3.33", "3.33"],
);
assert.throws(
  () =>
    dividirGasto("10", "porcentajes", [{ ...participantes[0], valor: "95" }]),
  /faltan 5.00/,
);
assert.throws(
  () =>
    dividirGasto("10", "montos_fijos", [{ ...participantes[0], valor: "11" }]),
  /sobran 1.00/,
);
assert.equal(
  dividirGasto("9999999999.99", "iguales", [participantes[0]])[0].monto,
  "9999999999.99",
);
assert.throws(
  () =>
    dividirGasto("10.00", "porcentajes", [
      { id: "ana", nombre_usuario: "ana", valor: "0" },
      { id: "beto", nombre_usuario: "beto", valor: "100" },
    ]),
  /mayor a 0 %/,
);
assert.throws(
  () =>
    dividirGasto("10.00", "porcentajes", [
      { id: "ana", nombre_usuario: "ana", valor: "0.00001" },
      { id: "beto", nombre_usuario: "beto", valor: "99.99999" },
    ]),
  /hasta dos decimales/,
);
assert.throws(
  () =>
    dividirGasto("10.00", "montos_fijos", [
      { id: "ana", nombre_usuario: "ana", valor: "0.00" },
      { id: "beto", nombre_usuario: "beto", valor: "10.00" },
    ]),
  /mayor a 0\.00/,
);
// 3 decimales y 8 decimales con suma exacta
assert.deepEqual(
  dividirGasto("10.000", "iguales", participantes, 3).map((p) => p.monto),
  ["3.334", "3.333", "3.333"],
);
const partes8 = dividirGasto("0.00000010", "iguales", participantes, 8);
assert.deepEqual(
  partes8.map((p) => p.monto),
  ["0.00000004", "0.00000003", "0.00000003"],
);
assert.equal(partes8[0].unidadResiduo, "0,00000001");
assert.equal(partes8[0].porcentajeTexto, "40%");
assert.equal(partes8[1].porcentajeTexto, "30%");
const partesFijosPct = dividirGasto("100.00", "montos_fijos", [
  { id: "ana", nombre_usuario: "ana", valor: "20.00" },
  { id: "beto", nombre_usuario: "beto", valor: "80.00" },
]);
assert.equal(partesFijosPct[0].porcentajeTexto, "20%");
assert.equal(partesFijosPct[1].porcentajeTexto, "80%");
assert.throws(
  () => dividirGasto("0.123456789", "iguales", participantes, 8),
  /hasta ocho decimales/,
);
console.log("Vista previa de división: pruebas aprobadas.");
