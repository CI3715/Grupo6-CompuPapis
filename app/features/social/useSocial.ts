"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import type {
  Amistades,
  Detalle,
  Grupos,
  Seccion,
} from "@/features/social/types";
import {
  guardarCategoriaGrupo,
  obtenerCategoriaGrupo,
} from "@/lib/servicio-entrega9";
import {
  claveCacheGrupos,
  guardarCacheSocial,
  leerCacheSocial,
  versionCacheSocial,
} from "@/lib/social-cache";
import type { GastoEnCola, Moneda, PendienteAplicar } from "@/lib/tipos";

export const llamarSocial = <T,>(accion: string, datos: object = {}) =>
  invoke<T>("operacion_social", { accion, datos });

export const errorTextoSocial = (error: unknown) => {
  if (typeof error === "object" && error !== null && "mensaje" in error) {
    return String(error.mensaje);
  }
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === "string") {
    return error;
  }
  return "No se pudo completar la operación.";
};

export function useSocial({
  usuarioId,
  sesion,
  ultimaSync,
  onSesionVencida,
  alCambiarLibro,
}: {
  usuarioId: string;
  sesion: boolean;
  ultimaSync: string | null;
  onSesionVencida: () => void;
  alCambiarLibro: () => Promise<void>;
}) {
  const [seccion, setSeccion] = useState<Seccion>("amigos");
  const [amistades, setAmistades] = useState<Amistades | null>(null);
  const [grupos, setGrupos] = useState<Grupos | null>(null);
  const [detalle, setDetalle] = useState<Detalle | null>(null);
  const [monedasDisponibles, setMonedasDisponibles] = useState<Moneda[]>([]);
  const [error, setError] = useState("");
  const [aviso, setAviso] = useState("");
  const [ocupado, setOcupado] = useState(false);
  const [cargandoInicial, setCargandoInicial] = useState(true);
  const [cuentaGrupo, setCuentaGrupo] = useState("");
  const [categoriaGrupo, setCategoriaGrupo] = useState<string | null>(null);
  const [pendientes, setPendientes] = useState<PendienteAplicar[]>([]);
  const [cola, setCola] = useState<GastoEnCola[]>([]);
  const [confirmarDatosAnteriores, setConfirmarDatosAnteriores] =
    useState(false);

  const claveCache = claveCacheGrupos(usuarioId);

  useEffect(() => {
    let activo = true;
    invoke<Moneda[]>("listar_monedas")
      .then((lista) => {
        if (activo) setMonedasDisponibles(lista);
      })
      .catch((err: unknown) => {
        if (activo) {
          setError(
            "No se pudo cargar el catálogo de monedas. " +
              "Comprueba que la aplicación esté ejecutándose con Tauri.",
          );
          console.error("Error al cargar monedas:", err);
        }
      });
    return () => {
      activo = false;
    };
  }, []);

  const cargar = useCallback(async () => {
    const version = versionCacheSocial();
    const [a, g] = await Promise.all([
      llamarSocial<Amistades>("listar_amistades"),
      llamarSocial<Grupos>("listar_grupos"),
    ]);
    setAmistades(a);
    setGrupos(g);
    guardarCacheSocial(() => localStorage, claveCache, g, version);
  }, [claveCache]);

  useEffect(() => {
    if (!sesion) return;
    let activo = true;
    const version = versionCacheSocial();
    Promise.all([
      llamarSocial<Amistades>("listar_amistades"),
      llamarSocial<Grupos>("listar_grupos"),
    ])
      .then(([a, g]) => {
        if (activo) {
          setAmistades(a);
          setGrupos(g);
          guardarCacheSocial(() => localStorage, claveCache, g, version);
        }
      })
      .catch((e: unknown) => {
        if (activo) {
          if (
            typeof e === "object" &&
            e !== null &&
            "campo" in e &&
            e.campo === "sesion"
          )
            onSesionVencida();
          else {
            const guardados = leerCacheSocial<Grupos>(
              () => localStorage,
              claveCache,
            );
            if (guardados) setGrupos(guardados);
            setError(errorTextoSocial(e));
          }
        }
      })
      .finally(() => {
        if (activo) setCargandoInicial(false);
      });
    return () => {
      activo = false;
    };
  }, [sesion, onSesionVencida, claveCache]);

  const cargarLocal = useCallback(async () => {
    const [p, c] = await Promise.all([
      invoke<PendienteAplicar[]>("listar_pendientes_aplicar"),
      invoke<GastoEnCola[]>("listar_cola_gastos"),
    ]);
    setPendientes(p);
    setCola(c);
  }, []);

  useEffect(() => {
    if (!sesion) return;
    let activo = true;
    queueMicrotask(() => {
      if (activo) void cargarLocal().catch(() => undefined);
    });
    return () => {
      activo = false;
    };
  }, [sesion, ultimaSync, cargarLocal]);

  async function ejecutar(accion: () => Promise<void>, mensaje = "") {
    setOcupado(true);
    setError("");
    setAviso("");
    try {
      await accion();
      if (mensaje) setAviso(mensaje);
    } catch (e: unknown) {
      if (
        typeof e === "object" &&
        e !== null &&
        "campo" in e &&
        e.campo === "sesion"
      )
        onSesionVencida();
      else setError(errorTextoSocial(e));
    } finally {
      setOcupado(false);
    }
  }

  async function abrir(id: string) {
    const version = versionCacheSocial();
    const claveDetalle = claveCacheGrupos(usuarioId, id);
    try {
      const datos = await llamarSocial<Detalle>("detalle_grupo", { id });
      guardarCacheSocial(() => localStorage, claveDetalle, datos, version);
      setDetalle(datos);
    } catch (err) {
      if (
        typeof err === "object" &&
        err !== null &&
        "campo" in err &&
        err.campo === "sesion"
      )
        throw err;
      const guardado = leerCacheSocial<Detalle>(
        () => localStorage,
        claveDetalle,
      );
      if (!guardado) throw err;
      setDetalle(guardado);
      setAviso(
        "Mostrando datos guardados del grupo. Los cambios se enviarán al recuperar la conexión.",
      );
    }
    setCuentaGrupo(
      (await invoke<string | null>("obtener_cuenta_grupo", { grupoId: id })) ??
        "",
    );
    setCategoriaGrupo(await obtenerCategoriaGrupo(usuarioId, id));
  }

  async function elegirCuenta(grupoId: string, cuentaId: string) {
    await invoke("elegir_cuenta_grupo", { grupoId, cuentaId });
    setCuentaGrupo(cuentaId);
    await cargarLocal();
    await alCambiarLibro();
  }

  async function elegirCategoriaDeGrupo(
    grupoId: string,
    categoria: string | null,
  ) {
    const guardada = await guardarCategoriaGrupo(usuarioId, grupoId, categoria);
    setCategoriaGrupo(guardada);
  }

  return {
    seccion,
    setSeccion,
    amistades,
    grupos,
    detalle,
    setDetalle,
    monedasDisponibles,
    error,
    setError,
    aviso,
    setAviso,
    ocupado,
    cargandoInicial,
    cuentaGrupo,
    categoriaGrupo,
    pendientes,
    cola,
    confirmarDatosAnteriores,
    setConfirmarDatosAnteriores,
    cargar,
    cargarLocal,
    ejecutar,
    abrir,
    elegirCuenta,
    elegirCategoriaDeGrupo,
  };
}
