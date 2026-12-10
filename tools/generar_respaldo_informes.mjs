import { writeFileSync } from "node:fs";
import { createHash, randomUUID } from "node:crypto";
import { reconstruirDesdeNdjson } from "./reconstruir_saldos.mjs";

const ruta = process.argv[2];
const modo = process.argv[3];

if (!ruta || process.argv.length > 4 || (modo !== undefined && modo !== "sin-tasa")) {
  console.error("Uso: node tools/generar_respaldo_informes.mjs <archivo.ndjson> [sin-tasa]");
  process.exit(1);
}

const eventos = [];
const dispositivo = randomUUID();

function agregar(tipo, fecha, datos, id = randomUUID(), origen = dispositivo) {
  eventos.push({
    id,
    tipo,
    momento_registro: fecha + "T12:00:00Z",
    dispositivo_origen: origen,
    datos,
  });
}

function monto(cantidad, moneda) {
  return { cantidad, moneda };
}

// Sacamos los ids igual que en el libro
function idDerivado(prefijo, clave) {
  const hash = createHash("sha256");
  hash.update(prefijo + ":" + clave);
  const bytes = hash.digest().subarray(0, 16);
  bytes[6] = (bytes[6] & 0x0f) | 0x50;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;

  const s = bytes.toString("hex");
  return s.slice(0, 8) + "-" + s.slice(8, 12) + "-" + s.slice(12, 16) + "-" + s.slice(16, 20) + "-" + s.slice(20);
}

function idCategoria(nombre, tipo) {
  return idDerivado("cuentas-claras:categoria-historica:" + tipo, nombre.trim().toLowerCase());
}

function cuenta(nombre, moneda, saldo) {
  const id = randomUUID();
  agregar("CuentaCreada", "2025-11-28", {
    cuenta_id: id,
    nombre,
    tipo: "banco",
    saldo_inicial: monto(saldo, moneda),
  });
  return id;
}

function movimiento(cta, tipo, cant, moneda, fecha, cat, idCat, nota) {
  const id = randomUUID();
  agregar("MovimientoRegistrado", fecha, {
    movimiento_id: id,
    cuenta_id: cta,
    tipo,
    monto: monto(cant, moneda),
    fecha,
    categoria: cat,
    categoria_id: idCat,
    nota,
  });
  return id;
}

// Creamos las cuentas con algo de dinero antes del primer mes
const banco = cuenta("Banco prueba USD", "USD", "200.00");
const ahorro = cuenta("Ahorros prueba USD", "USD", "100.00");
const euros = cuenta("Banco prueba EUR", "EUR", "50.00");

const alimentacion = idCategoria("Alimentación", "gasto");
const salario = idCategoria("Salario", "ingreso");
const ventas = idCategoria("Ventas", "ingreso");
const servicios = idCategoria("Servicios", "gasto");
const mercado = randomUUID();
const comidas = randomUUID();

// Agregamos las subcategorias y los presupuestos de prueba
const ids = [mercado, comidas];
const nombres = ["Mercado prueba", "Comidas prueba"];

for (let i = 0; i < ids.length; i++) {
  agregar("CategoriaJerarquicaCreada", "2025-11-29", {
    categoria_id: ids[i],
    nombre: nombres[i],
    tipo: "gasto",
    padre_id: alimentacion,
  });
}

const cats = [alimentacion, mercado];
const limites = ["100.00", "75.00"];

for (let i = 0; i < cats.length; i++) {
  agregar("PresupuestoDefinido", "2025-12-02", {
    categoria_id: cats[i],
    monto: monto(limites[i], "USD"),
    umbral_aviso: 80,
    mes_vigencia: "2025-12",
  });
}

const meses = ["2025-12", "2026-01", "2026-02", "2026-03", "2026-04", "2026-05",
  "2026-06", "2026-07", "2026-08", "2026-09", "2026-10", "2026-11"];

const ingresos = ["300", "320", "300", "340", "300", "360", "300", "380", "300", "400", "300", "420"];
const gastos = ["60", "70", "80", "90"];
const otros = ["20", "30", "40", "50"];
const tasas = ["1.10", "1.15", "1.20", "1.25"];

for (let i = 0; i < meses.length; i++) {
  const mes = meses[i];
  const pos = i % 4;

  // Si queremos probar el aviso no ponemos la tasa del primer mes
  if (modo !== "sin-tasa" || i !== 0) {
    const id = randomUUID();
    agregar("TasaRegistrada", mes + "-02", {
      id,
      origen: "EUR",
      destino: "USD",
      valor: tasas[pos],
      fecha: mes + "-01",
      fuente: "Datos de prueba",
    }, id);
  }

  // Metemos los ingresos y gastos de cada mes
  movimiento(banco, "ingreso", ingresos[i], "USD", mes + "-05", "Salario", salario, "Pago del mes");
  const gasto = movimiento(banco, "gasto", gastos[pos], "USD", mes + "-10", "Mercado prueba", mercado, "Mercado");

  movimiento(euros, "ingreso", "50.00", "EUR", mes + "-15", "Ventas", ventas, "Venta del mes");
  movimiento(euros, "gasto", "20.00", "EUR", mes + "-20", "Servicios", servicios, "Servicio del mes");
  movimiento(banco, "gasto", otros[pos], "USD", mes + "-21", "Comidas prueba", comidas, "Comida");

  // En Febrero cambiamos el gasto de 80 a 75 con un ajuste
  if (mes === "2026-02") {
    agregar("MovimientoCorregido", mes + "-23", {
      ajuste_id: randomUUID(),
      movimiento_original_id: gasto,
      cuenta_id: banco,
      monto_correcto: monto("75.00", "USD"),
      diferencia: "5.00",
      fecha: mes + "-23",
      nota: "Correccion del mercado",
    });
  }

  // Pasamos 25 dolares del banco a los ahorros
  if (mes === "2026-04") {
    agregar("TransferenciaRegistrada", mes + "-26", {
      cuenta_origen: banco,
      cuenta_destino: ahorro,
      monto_origen: monto("25.00", "USD"),
      monto_destino: monto("25.00", "USD"),
      tasa: { numerador: "1", denominador: "1" },
      fecha: mes + "-26",
      nota: "Ahorro del mes",
    });
  }

  // En Julio agregamos una parte de un gasto de grupo
  if (mes === "2026-07") {
    const parte = randomUUID();
    const nombre = "Otros gastos";
    const clave = banco + ":" + nombre + ":" + parte;
    const id = idDerivado("cuentas-claras:gasto-grupo-ev-cuenta-categoria", clave);
    const mov = idDerivado("cuentas-claras:gasto-grupo-mov", parte);

    agregar("GastoDeGrupoAplicado", mes + "-25", {
      movimiento_id: mov,
      cuenta_id: banco,
      evento_servidor_id: parte,
      grupo_id: randomUUID(),
      gasto_id: randomUUID(),
      concepto: "Viaje de prueba",
      fecha: mes + "-25",
      monto: monto("15.25", "USD"),
      incluye_centimos_redondeo: false,
      categoria_id: idCategoria(nombre, "gasto"),
      categoria: nombre,
    }, id, "servidor");
  }
}

// Ponemos primero el encabezado y despues los eventos
const encabezado = {
  formato: "cuentas-claras-libro",
  version: 1,
  fecha_exportacion: new Date().toISOString(),
  cantidad_eventos: eventos.length,
};

let texto = JSON.stringify(encabezado) + "\n";

for (let i = 0; i < eventos.length; i++) {
  texto += JSON.stringify(eventos[i]) + "\n";
}

// Chequeamos los saldos antes de guardar el archivo
const resp = reconstruirDesdeNdjson(texto);
writeFileSync(ruta, texto, { encoding: "utf8", flag: "wx" });

console.log("Respaldo sin cifrar guardado en " + ruta);
console.log(JSON.stringify(resp, null, 2));