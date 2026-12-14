export type ReglaDivision = "iguales" | "porcentajes" | "montos_fijos";
export type ParticipanteDivision = {
  id: string;
  nombre_usuario: string;
  valor: string;
};

const MAX_DECIMALES_MONTO = 8;
const MAX_ENTERO_MONTO = BigInt("9999999999");

function centesimasPorcentaje(valor: string): bigint {
  if (!/^\d+(\.\d{1,2})?$/.test(valor.trim()))
    throw new Error("Introduce valores no negativos con hasta dos decimales.");
  const [entero, decimal = ""] = valor.trim().split(".");
  return BigInt(entero) * BigInt("100") + BigInt(decimal.padEnd(2, "0"));
}

function parsearMontoCrudo(valor: string): { unidades: bigint; escala: number } {
  const limpio = valor.trim();
  if (!/^\d+(\.\d{1,8})?$/.test(limpio)) {
    throw new Error(
      "Introduce valores no negativos con hasta ocho decimales.",
    );
  }
  const [entero, decimal = ""] = limpio.split(".");
  const e = BigInt(entero);
  if (e > MAX_ENTERO_MONTO) {
    throw new Error("Introduce un monto positivo dentro del límite permitido.");
  }
  const escala = decimal.length;
  const factor = BigInt(10) ** BigInt(escala);
  const f = decimal ? BigInt(decimal) : BigInt("0");
  return { unidades: e * factor + f, escala };
}

function reescalar(valor: bigint, desde: number, hasta: number): bigint {
  if (hasta <= desde) return valor;
  return valor * BigInt(10) ** BigInt(hasta - desde);
}

function mostrarEscala(valor: bigint, escala: number): string {
  if (escala === 0) return valor.toString();
  const factor = BigInt(10) ** BigInt(escala);
  const entero = valor / factor;
  const fraccion = (valor % factor).toString().padStart(escala, "0");
  return `${entero}.${fraccion}`;
}

export function unidadResiduoParaEscala(escala: number): string {
  const esc = Math.max(2, Math.min(MAX_DECIMALES_MONTO, escala));
  return mostrarEscala(BigInt("1"), esc).replace(".", ",");
}

function formatearPorcentajeCentesimas(centesimas: bigint): string {
  const entero = centesimas / BigInt("100");
  const dec = Number(centesimas % BigInt("100"));
  if (dec === 0) return `${entero}%`;
  const decTexto = String(dec).padStart(2, "0").replace(/0+$/, "");
  return `${entero},${decTexto}%`;
}

export function calcularPorcentajeParticipacion(
  parte: string,
  total: string,
): { texto: string; ancho: number } | null {
  try {
    const p = parsearMontoCrudo(parte);
    const t = parsearMontoCrudo(total);
    if (t.unidades <= BigInt("0") || p.unidades < BigInt("0")) return null;
    const escala = Math.max(p.escala, t.escala);
    const pEsc = reescalar(p.unidades, p.escala, escala);
    const tEsc = reescalar(t.unidades, t.escala, escala);
    const centesimas =
      (pEsc * BigInt("10000") + tEsc / BigInt("2")) / tEsc;
    const acotado =
      centesimas > BigInt("10000") ? BigInt("10000") : centesimas;
    return {
      texto: formatearPorcentajeCentesimas(acotado),
      ancho: Number(acotado) / 100,
    };
  } catch {
    return null;
  }
}

export function dividirGasto(
  monto: string,
  regla: ReglaDivision,
  participantes: ParticipanteDivision[],
  decimalesMinimos = 2,
) {
  const totalCrudo = parsearMontoCrudo(monto);
  if (totalCrudo.unidades <= BigInt("0"))
    throw new Error("Introduce un monto positivo dentro del límite permitido.");
  if (!participantes.length)
    throw new Error("Selecciona al menos un participante.");

  const orden = [...participantes].sort((a, b) =>
    a.nombre_usuario < b.nombre_usuario
      ? -1
      : a.nombre_usuario > b.nombre_usuario
        ? 1
        : 0,
  );

  const minEscala = Math.max(2, Math.min(MAX_DECIMALES_MONTO, decimalesMinimos));
  let escala = Math.max(minEscala, totalCrudo.escala);
  let valores: bigint[];

  if (regla === "iguales") {
    valores = orden.map(() => BigInt("1"));
  } else if (regla === "porcentajes") {
    valores = orden.map((p) => centesimasPorcentaje(p.valor));
  } else {
    const crudos = orden.map((p) => parsearMontoCrudo(p.valor));
    for (const c of crudos) {
      if (c.escala > escala) escala = c.escala;
    }
    valores = crudos.map((c) => reescalar(c.unidades, c.escala, escala));
  }

  const total = reescalar(totalCrudo.unidades, totalCrudo.escala, escala);
  const factor = BigInt(10) ** BigInt(escala);
  const maxTotal = (MAX_ENTERO_MONTO + BigInt("1")) * factor - BigInt("1");
  if (total <= BigInt("0") || total > maxTotal)
    throw new Error("Introduce un monto positivo dentro del límite permitido.");

  if (regla !== "iguales" && valores.some((v) => v <= BigInt("0"))) {
    throw new Error(
      regla === "porcentajes"
        ? "Cada participante incluido debe tener un porcentaje mayor a 0 %."
        : `Cada participante incluido debe tener un monto mayor a ${mostrarEscala(BigInt("0"), escala)}.`,
    );
  }

  const suma = valores.reduce((a, b) => a + b, BigInt("0"));
  if (regla === "porcentajes" && suma !== BigInt("10000"))
    throw new Error(
      `Los porcentajes suman ${mostrarEscala(suma, 2)}; ${suma < BigInt("10000") ? "faltan" : "sobran"} ${mostrarEscala(suma < BigInt("10000") ? BigInt("10000") - suma : suma - BigInt("10000"), 2)}.`,
    );
  if (regla === "montos_fijos" && suma !== total)
    throw new Error(
      `Los montos suman ${mostrarEscala(suma, escala)}; ${suma < total ? "faltan" : "sobran"} ${mostrarEscala(suma < total ? total - suma : suma - total, escala)}.`,
    );

  const partes = valores.map((valor) =>
    regla === "montos_fijos"
      ? valor
      : (total * valor) /
        (regla === "iguales" ? BigInt(orden.length) : BigInt("10000")),
  );
  let residuo = total - partes.reduce((a, b) => a + b, BigInt("0"));
  const unidadResiduo = unidadResiduoParaEscala(escala);

  return orden.map((p, i) => {
    const extra = residuo > BigInt("0");
    if (extra) {
      residuo--;
    }

    const unidadesFinal = partes[i] + (extra ? BigInt("1") : BigInt("0"));
    const pctCentesimas =
      (unidadesFinal * BigInt("10000") + total / BigInt("2")) / total;
    const pctAcotado =
      pctCentesimas > BigInt("10000") ? BigInt("10000") : pctCentesimas;

    return {
      ...p,
      monto: mostrarEscala(unidadesFinal, escala),
      residuo: extra,
      unidadResiduo,
      porcentajeTexto: formatearPorcentajeCentesimas(pctAcotado),
      porcentajeAncho: Number(pctAcotado) / 100,
    };
  });
}
