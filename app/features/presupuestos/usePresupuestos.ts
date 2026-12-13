"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import { opcionesActivas } from "@/lib/opcionesCategoria";
import {
  mesDesdeFechaIso,
  nombreCategoriaConPadre,
  resumirEstadosPresupuestos,
  validarFormularioPresupuesto,
} from "@/lib/presupuestos";
import type {
  AvancePresupuestoMensual,
  CategoriaNodo,
  ErrorDominio,
  Moneda,
} from "@/lib/tipos";
import {
  actualizarFechaLocalCache,
  normalizarError,
  obtenerFechaLocalInicial,
} from "@/lib/utilidades";

export type ModoFormularioPresupuesto = "cerrado" | "definir" | "cambiar";

async function leerCategorias(): Promise<CategoriaNodo[]> {
  const nodos = await invoke<(CategoriaNodo & { duplicada: boolean })[]>(
    "listar_categorias_jerarquicas",
  );
  return nodos.map((n) => ({ ...n, hermanaDuplicada: n.duplicada }));
}

export function usePresupuestos() {
  const [mesInicial] = useState(() =>
    mesDesdeFechaIso(obtenerFechaLocalInicial()),
  );
  const [mesActual, setMesActual] = useState(mesInicial);
  const [mes, setMes] = useState(mesInicial);
  const [version, setVersion] = useState(0);
  const [monedaBase, setMonedaBase] = useState("USD");
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [categorias, setCategorias] = useState<CategoriaNodo[]>([]);
  const [resultadoAvances, setResultadoAvances] = useState<{
    mes: string;
    version: number;
    lista: AvancePresupuestoMensual[];
  } | null>(null);
  const [errorGeneral, setErrorGeneral] = useState<ErrorDominio | null>(null);
  const [mensajeExito, setMensajeExito] = useState<string | null>(null);

  const [modoForm, setModoForm] =
    useState<ModoFormularioPresupuesto>("cerrado");
  const [categoriaIdForm, setCategoriaIdForm] = useState("");
  const [montoForm, setMontoForm] = useState("");
  const [umbralForm, setUmbralForm] = useState("80");
  const [errorForm, setErrorForm] = useState<ErrorDominio | null>(null);
  const [guardando, setGuardando] = useState(false);

  const [confirmandoQuitarId, setConfirmandoQuitarId] = useState<string | null>(
    null,
  );

  const cargando =
    !mes ||
    resultadoAvances?.mes !== mes ||
    resultadoAvances.version !== version;
  const avances = resultadoAvances?.lista ?? [];

  const obtenerSimbolo = useCallback(
    (codigo: string) =>
      monedas.find((m) => m.codigo === codigo)?.simbolo ?? codigo,
    [monedas],
  );

  useEffect(() => {
    let activo = true;
    Promise.all([
      invoke<string>("fecha_local_actual"),
      invoke<string>("obtener_moneda_base"),
      invoke<Moneda[]>("listar_monedas"),
      leerCategorias(),
    ])
      .then(([hoy, base, listaMonedas, listaCats]) => {
        if (!activo) return;
        actualizarFechaLocalCache(hoy);
        const mesHoy = mesDesdeFechaIso(hoy);
        setMesActual((prev) => (prev === mesHoy ? prev : mesHoy));
        setMes((prev) =>
          prev === "" || prev === mesInicial ? mesHoy : prev,
        );
        setMonedaBase(base);
        setMonedas(listaMonedas);
        setCategorias(listaCats);
      })
      .catch((err: unknown) => {
        if (activo) setErrorGeneral(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [mesInicial]);

  useEffect(() => {
    if (!mes) return;
    let activo = true;
    Promise.all([
      invoke<AvancePresupuestoMensual[]>("consultar_avance_presupuestos", {
        mes,
      }),
      invoke<string>("obtener_moneda_base"),
      leerCategorias(),
    ])
      .then(([listaAvances, base, listaCats]) => {
        if (!activo) return;
        setResultadoAvances({ mes, version, lista: listaAvances });
        setMonedaBase(base);
        setCategorias(listaCats);
        setErrorGeneral(null);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        setResultadoAvances({ mes, version, lista: [] });
        setErrorGeneral(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, [mes, version]);

  const gruposGasto = opcionesActivas(categorias, "gasto");
  const idsConPresupuestoEnMes = new Set(
    avances.map((a) => a.presupuesto.categoriaId),
  );
  const resumenEstados = resumirEstadosPresupuestos(avances);
  const simboloBase = obtenerSimbolo(monedaBase);

  const recargar = () => setVersion((v) => v + 1);

  const abrirDefinir = () => {
    const primeraDisponible =
      gruposGasto
        .flatMap((g) => [g.categoria, ...g.subcategorias])
        .find((op) => !idsConPresupuestoEnMes.has(op.id))?.id ??
      gruposGasto[0]?.categoria.id ??
      "";
    setCategoriaIdForm(primeraDisponible);
    setMontoForm("");
    setUmbralForm("80");
    setErrorForm(null);
    setMensajeExito(null);
    setConfirmandoQuitarId(null);
    setModoForm("definir");
  };

  const abrirCambiar = (item: AvancePresupuestoMensual) => {
    setCategoriaIdForm(item.presupuesto.categoriaId);
    setMontoForm(item.presupuesto.monto.cantidad);
    setUmbralForm(String(item.presupuesto.umbralAviso));
    setErrorForm(null);
    setMensajeExito(null);
    setConfirmandoQuitarId(null);
    setModoForm("cambiar");
  };

  const cerrarFormulario = () => {
    setModoForm("cerrado");
    setErrorForm(null);
  };

  const manejarGuardarPresupuesto = async (e: React.FormEvent) => {
    e.preventDefault();
    if (guardando) return;
    setErrorForm(null);
    setMensajeExito(null);

    const errLocal = validarFormularioPresupuesto({
      categoriaId: categoriaIdForm,
      monto: montoForm,
      umbral: umbralForm,
    });
    if (errLocal) {
      setErrorForm(errLocal);
      return;
    }

    const umbralNumero = umbralForm.trim() === "" ? 80 : Number(umbralForm);
    const comando =
      modoForm === "cambiar" ? "cambiar_presupuesto" : "definir_presupuesto";

    setGuardando(true);
    try {
      await invoke(comando, {
        categoriaId: categoriaIdForm,
        monto: montoForm.trim().replace(",", "."),
        moneda: monedaBase,
        umbralAviso: umbralNumero,
      });
      const nombreCat = nombreCategoriaConPadre(
        categorias,
        categoriaIdForm,
        "la categoría",
      );
      setMensajeExito(
        modoForm === "cambiar"
          ? `Se actualizó el presupuesto mensual de ${nombreCat} desde el mes en curso.`
          : `Se definió el presupuesto mensual de ${nombreCat} desde el mes en curso.`,
      );
      setModoForm("cerrado");
      const mesDestino = mesActual || mes;
      if (mes !== mesDestino) {
        setMes(mesDestino);
      }
      setVersion((v) => v + 1);
    } catch (err: unknown) {
      setErrorForm(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  const manejarQuitarPresupuesto = async (
    categoriaId: string,
    categoriaNombre: string,
  ) => {
    if (guardando) return;
    setGuardando(true);
    setErrorGeneral(null);
    setMensajeExito(null);
    try {
      await invoke("quitar_presupuesto", { categoriaId });
      setConfirmandoQuitarId(null);
      if (modoForm === "cambiar" && categoriaIdForm === categoriaId) {
        setModoForm("cerrado");
        setErrorForm(null);
      }
      setMensajeExito(
        `Se quitó el presupuesto activo de ${categoriaNombre} desde el mes en curso.`,
      );
      const mesDestino = mesActual || mes;
      if (mes !== mesDestino) {
        setMes(mesDestino);
      }
      setVersion((v) => v + 1);
    } catch (err: unknown) {
      setErrorGeneral(normalizarError(err));
    } finally {
      setGuardando(false);
    }
  };

  return {
    mesActual,
    mes,
    setMes,
    monedaBase,
    decimalesBase: monedas.find((m) => m.codigo === monedaBase)?.decimales ?? 2,
    simboloBase,
    obtenerSimbolo,
    categorias,
    gruposGasto,
    avances,
    cargando,
    resumenEstados,
    errorGeneral,
    mensajeExito,
    modoForm,
    categoriaIdForm,
    setCategoriaIdForm,
    montoForm,
    setMontoForm,
    umbralForm,
    setUmbralForm,
    errorForm,
    guardando,
    confirmandoQuitarId,
    setConfirmandoQuitarId,
    recargar,
    abrirDefinir,
    abrirCambiar,
    cerrarFormulario,
    manejarGuardarPresupuesto,
    manejarQuitarPresupuesto,
  };
}
