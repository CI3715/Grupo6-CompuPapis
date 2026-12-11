import test from "node:test";
import assert from "node:assert/strict";
import {
  claveCacheGrupos,
  guardarCacheSocial,
  leerCacheSocial,
  limpiarCacheSocial,
  versionCacheSocial,
} from "../lib/social-cache.ts";

test("la copia de grupos y detalles está separada por usuario", () => {
  const datos = new Map();
  const almacen = {
    setItem: (k, v) => datos.set(k, v),
    getItem: (k) => datos.get(k) ?? null,
  };
  guardarCacheSocial(() => almacen, claveCacheGrupos("ana"), {
    grupos: [{ id: "viaje" }],
  });
  guardarCacheSocial(() => almacen, claveCacheGrupos("ana", "viaje"), {
    miembros: ["ana", "beto"],
  });
  assert.deepEqual(
    leerCacheSocial(() => almacen, claveCacheGrupos("ana")),
    { grupos: [{ id: "viaje" }] },
  );
  assert.deepEqual(
    leerCacheSocial(() => almacen, claveCacheGrupos("ana", "viaje")),
    { miembros: ["ana", "beto"] },
  );
  assert.equal(
    leerCacheSocial(() => almacen, claveCacheGrupos("beto")),
    null,
  );
  assert.equal(
    leerCacheSocial(() => almacen, claveCacheGrupos("beto", "viaje")),
    null,
  );
});

test("una respuesta iniciada antes del cierre no recrea la caché", () => {
  const datos = new Map();
  const almacen = {
    get length() {
      return datos.size;
    },
    key: (i) => [...datos.keys()][i] ?? null,
    setItem: (clave, valor) => datos.set(clave, valor),
    removeItem: (clave) => datos.delete(clave),
  };
  const version = versionCacheSocial();
  limpiarCacheSocial(() => almacen);
  guardarCacheSocial(() => almacen, claveCacheGrupos("ana"), {}, version);
  assert.equal(datos.size, 0);
});

test("al cerrar sesión se elimina la caché social sin borrar otros datos", () => {
  const datos = new Map([
    [claveCacheGrupos("ana"), "grupos"],
    [claveCacheGrupos("ana", "viaje"), "detalle"],
    [claveCacheGrupos("beto"), "grupos"],
    ["otra-configuracion", "conservar"],
  ]);
  const almacen = {
    get length() {
      return datos.size;
    },
    key: (i) => [...datos.keys()][i] ?? null,
    removeItem: (clave) => datos.delete(clave),
  };
  limpiarCacheSocial(() => almacen);
  assert.deepEqual([...datos.entries()], [["otra-configuracion", "conservar"]]);
  assert.doesNotThrow(() =>
    limpiarCacheSocial(() => {
      throw Error("sin acceso");
    }),
  );
});

test("una copia ilegible o almacenamiento inaccesible no rompe la pantalla", () => {
  const ilegible = {
    getItem: () => "{",
    setItem: () => {
      throw Error("sin espacio");
    },
  };
  assert.equal(
    leerCacheSocial(() => ilegible, "x"),
    null,
  );
  assert.doesNotThrow(() => guardarCacheSocial(() => ilegible, "x", {}));
  assert.equal(
    leerCacheSocial(() => {
      throw Error("sin acceso");
    }, "x"),
    null,
  );
});
