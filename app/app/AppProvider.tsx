"use client";

import { invoke } from "@tauri-apps/api/core";
import { usePathname, useRouter } from "next/navigation";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

import AppShell from "@/app/AppShell";
import AvisosPresupuestoBanner from "@/app/AvisosPresupuestoBanner";
import CompararPeriodos from "@/app/CompararPeriodos";
import ExportarInformesCsv from "@/app/ExportarInformesCsv";
import type { UsuarioSesion } from "@/app/authSection";
import {
  useSincronizacion,
  type EstadoSincronizacion,
} from "@/app/sincronizacion";
import {
  esRutaInformesConExtras,
  pantallaDesdeRuta,
  rutaDeAuth,
  rutaDePantalla,
  vistaAuthDesdeRuta,
  type VistaAuthRuta,
} from "@/lib/rutas";
import { limpiarCacheSocial } from "@/lib/social-cache";
import type {
  AvisoPresupuesto,
  CategoriaNodo,
  ErrorDominio,
  EstadoConfigSyncPersonal,
  InformeSyncPersonal,
  Moneda,
  Pantalla,
  ResumenCuentas,
} from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

export async function leerNodosCategorias(): Promise<CategoriaNodo[]> {
  const nodos = await invoke<(CategoriaNodo & { duplicada: boolean })[]>(
    "listar_categorias_jerarquicas",
  );
  return nodos.map((n) => ({ ...n, hermanaDuplicada: n.duplicada }));
}

async function leerDatosLibro() {
  const [resumen, monedas, categorias] = await Promise.all([
    invoke<ResumenCuentas>("listar_cuentas"),
    invoke<Moneda[]>("listar_monedas"),
    leerNodosCategorias(),
  ]);
  return { resumen, monedas, categorias };
}

interface AppContextValue {
  resumen: ResumenCuentas;
  monedas: Moneda[];
  categorias: CategoriaNodo[];
  errorDatos: ErrorDominio | null;
  setErrorDatos: (err: ErrorDominio | null) => void;
  setCategorias: (nodos: CategoriaNodo[]) => void;
  cargarDatos: () => Promise<void>;
  obtenerSimbolo: (codigo: string) => string;
  usuarioSesion: UsuarioSesion | null;
  sesionVencida: boolean;
  autenticarUsuario: (usuario: UsuarioSesion) => void;
  manejarCerrarSesion: () => Promise<void>;
  marcarSesionVencida: () => void;
  sync: EstadoSincronizacion;
  versionSync: number;
  informeSyncPersonal: InformeSyncPersonal | null;
  limpiarErrorSyncInicio: () => void;
  setAvisosPresupuesto: (avisos: AvisoPresupuesto[]) => void;
  irAPantalla: (destino: Pantalla) => void;
  irAAuth: (vista: VistaAuthRuta) => void;
  versionVista: number;
  refrescandoVista: boolean;
  refrescarVista: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export function useAppContext(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error("useAppContext debe usarse dentro de AppProvider.");
  }
  return ctx;
}

export default function AppProvider({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();

  const pantallaActual = pantallaDesdeRuta(pathname);
  const vistaAuth = vistaAuthDesdeRuta(pathname);

  // --- SESIÓN Y AUTENTICACIÓN ---
  const [usuarioSesion, setUsuarioSesion] = useState<UsuarioSesion | null>(
    null,
  );
  const [sesionVencida, setSesionVencida] = useState(false);

  // --- DATOS COMPARTIDOS DEL LIBRO ---
  const [resumen, setResumen] = useState<ResumenCuentas>({
    cuentas: [],
    subtotales: [],
  });
  const [monedas, setMonedas] = useState<Moneda[]>([]);
  const [categorias, setCategorias] = useState<CategoriaNodo[]>([]);
  const [errorDatos, setErrorDatos] = useState<ErrorDominio | null>(null);

  // --- SINCRONIZACIÓN PERSONAL Y AVISOS ---
  const [errorSyncInicio, setErrorSyncInicio] = useState<ErrorDominio | null>(
    null,
  );
  const [informeSyncPersonal, setInformeSyncPersonal] =
    useState<InformeSyncPersonal | null>(null);
  const [avisosPresupuesto, setAvisosPresupuesto] = useState<
    AvisoPresupuesto[]
  >([]);
  const [versionVista, setVersionVista] = useState(0);
  const [refrescandoVista, setRefrescandoVista] = useState(false);
  const [versionSync, setVersionSync] = useState(0);

  // --- PING DEL SERVIDOR ---
  const [estadoServidor, setEstadoServidor] = useState("");
  const [probandoServidor, setProbandoServidor] = useState(false);

  useEffect(() => {
    const vencimiento = usuarioSesion?.vencimiento ?? usuarioSesion?.expira_en;
    if (!vencimiento) return;
    const tiempo = Date.parse(vencimiento);
    if (!Number.isFinite(tiempo)) return;
    const timer = window.setTimeout(
      () => {
        void invoke("cerrar_sesion").catch(() => undefined);
        setUsuarioSesion(null);
        setSesionVencida(true);
      },
      Math.max(0, tiempo - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [usuarioSesion]);

  const marcarSesionVencida = useCallback(() => {
    void invoke("cerrar_sesion").catch(() => undefined);
    setUsuarioSesion(null);
    setSesionVencida(true);
  }, []);

  const autenticarUsuario = useCallback((u: UsuarioSesion) => {
    setUsuarioSesion(u);
    setSesionVencida(false);
  }, []);

  const cargarDatos = useCallback(async () => {
    try {
      const datos = await leerDatosLibro();
      setResumen(datos.resumen);
      setMonedas(datos.monedas);
      setCategorias(datos.categorias);
      setErrorDatos(null);
    } catch (err: unknown) {
      setErrorDatos(normalizarError(err));
    }
  }, []);
  
  const refrescarVista = useCallback(async () => {
    setRefrescandoVista(true);
    try {
      await cargarDatos();
      setVersionVista((v) => v + 1);
    } finally {
      setRefrescandoVista(false);
    }
  }, [cargarDatos]);

  const manejarCerrarSesion = useCallback(async () => {
    try {
      await invoke("cerrar_sesion");
    } catch {
      // Incluso sin red, borra la sesión en pantalla
    } finally {
      limpiarCacheSocial(() => localStorage);
      setUsuarioSesion(null);
      setSesionVencida(false);
      if (vistaAuthDesdeRuta(pathname) === "perfil") {
        router.push(rutaDePantalla("cuentas"));
      }
    }
  }, [pathname, router]);

  const probarServidor = useCallback(async () => {
    setProbandoServidor(true);
    try {
      const ping = await invoke<{
        estado: string;
        mensaje: string;
        version: string;
        timestamp: string;
        latencia_ms: number;
      }>("ping_servidor");
      setEstadoServidor(
        `${ping.estado}: ${ping.mensaje} · v${ping.version} · ${ping.timestamp} · ${ping.latencia_ms} ms`,
      );
    } catch {
      setEstadoServidor(
        "Servidor no disponible. Puedes seguir usando tus cuentas sin conexión.",
      );
    } finally {
      setProbandoServidor(false);
    }
  }, []);

  // Carga inicial + sincronización personal al arrancar la aplicación (una sola vez).
  useEffect(() => {
    let activo = true;
    leerDatosLibro()
      .then((datos) => {
        if (!activo) return;
        setResumen(datos.resumen);
        setMonedas(datos.monedas);
        setCategorias(datos.categorias);
      })
      .catch((err: unknown) => {
        if (activo) setErrorDatos(normalizarError(err));
      });

    let temporizadorReintento: ReturnType<typeof setTimeout> | null = null;
    const ejecutarSyncInicio = async (reintentoDisponible: boolean) => {
      try {
        const cfg = await invoke<EstadoConfigSyncPersonal>(
          "obtener_config_sync_personal",
        );
        if (!activo || !cfg.configurado) return;
        const inf = await invoke<InformeSyncPersonal>(
          "sincronizar_personal_ahora",
        );
        if (!activo) return;
        setInformeSyncPersonal(inf);
        setErrorSyncInicio(null);
        if (inf.recibidos > 0) {
          try {
            const datos = await leerDatosLibro();
            if (!activo) return;
            setResumen(datos.resumen);
            setMonedas(datos.monedas);
            setCategorias(datos.categorias);
            setVersionSync((v) => v + 1);
          } catch (err: unknown) {
            if (activo) setErrorDatos(normalizarError(err));
          }
        }
      } catch (err: unknown) {
        if (!activo) return;
        const normalizado = normalizarError(err);
        const esFalloTransitorio =
          reintentoDisponible &&
          normalizado.campo !== "credenciales" &&
          normalizado.campo !== "frase";
        if (esFalloTransitorio) {
          temporizadorReintento = setTimeout(() => {
            void ejecutarSyncInicio(false);
          }, 1500);
          return;
        }
        setErrorSyncInicio(normalizado);
      }
    };
    void ejecutarSyncInicio(true);

    return () => {
      activo = false;
      if (temporizadorReintento !== null) {
        clearTimeout(temporizadorReintento);
      }
    };
  }, []);

  const alSincronizar = useCallback(async () => {
    await cargarDatos();
    setVersionSync((v) => v + 1);
  }, [cargarDatos]);

  const sync = useSincronizacion({
    sesion: Boolean(usuarioSesion),
    usuarioId: usuarioSesion?.id ?? null,
    onSesionVencida: marcarSesionVencida,
    onSincronizado: alSincronizar,
  });

  const obtenerSimbolo = useCallback(
    (codigo: string) =>
      monedas.find((m) => m.codigo === codigo)?.simbolo ?? codigo,
    [monedas],
  );

  const irAPantalla = useCallback(
    (destino: Pantalla) => {
      router.push(rutaDePantalla(destino));
    },
    [router],
  );

  const irAAuth = useCallback(
    (vista: VistaAuthRuta) => {
      router.push(rutaDeAuth(vista));
    },
    [router],
  );

  const limpiarErrorSyncInicio = useCallback(() => {
    setErrorSyncInicio(null);
  }, []);

  const valorContexto = useMemo<AppContextValue>(
    () => ({
      resumen,
      monedas,
      categorias,
      errorDatos,
      setErrorDatos,
      setCategorias,
      cargarDatos,
      obtenerSimbolo,
      usuarioSesion,
      sesionVencida,
      autenticarUsuario,
      manejarCerrarSesion,
      marcarSesionVencida,
      sync,
      versionSync,
      informeSyncPersonal,
      limpiarErrorSyncInicio,
      setAvisosPresupuesto,
      irAPantalla,
      irAAuth,
      versionVista,
      refrescandoVista,
      refrescarVista,
    }),
    [
      resumen,
      monedas,
      categorias,
      errorDatos,
      cargarDatos,
      obtenerSimbolo,
      usuarioSesion,
      sesionVencida,
      autenticarUsuario,
      manejarCerrarSesion,
      marcarSesionVencida,
      sync,
      versionSync,
      informeSyncPersonal,
      limpiarErrorSyncInicio,
      irAPantalla,
      irAAuth,
      versionVista,
      refrescandoVista,
      refrescarVista,
    ],
  );

  const mostrarExtrasInformes = esRutaInformesConExtras(pathname);

  return (
    <AppContext.Provider value={valorContexto}>
      <AppShell
        pantallaActual={pantallaActual}
        usuario={usuarioSesion}
        sesionVencida={sesionVencida}
        vistaAuth={vistaAuth}
        onCerrarSesion={() => void manejarCerrarSesion()}
        sincronizacion={sync}
        estadoServidor={estadoServidor}
        probandoServidor={probandoServidor}
        onProbarServidor={() => void probarServidor()}
        refrescandoVista={refrescandoVista}
        onRefrescarVista={() => void refrescarVista()}
      >
        {errorSyncInicio && (
          <div className="error-alert" role="alert">
            <span>Sincronización al iniciar: {errorSyncInicio.mensaje}</span>{" "}
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={limpiarErrorSyncInicio}
            >
              Cerrar
            </button>
          </div>
        )}

        <div className="avisos-presupuesto-flotantes">
          <AvisosPresupuestoBanner
            avisos={avisosPresupuesto}
            obtenerSimbolo={obtenerSimbolo}
            onVerPresupuestos={() => {
              setAvisosPresupuesto([]);
              irAPantalla("presupuestos");
            }}
            onCerrar={() => setAvisosPresupuesto([])}
          />
        </div>

        <div key={versionVista}>{children}</div>

        {mostrarExtrasInformes && (
          <ExportarInformesCsv key={pantallaActual} cuentas={resumen.cuentas} />
        )}
        {mostrarExtrasInformes && (
          <CompararPeriodos
            key={`comparacion-${pantallaActual}`}
            cuentas={resumen.cuentas}
          />
        )}
      </AppShell>
    </AppContext.Provider>
  );
}
