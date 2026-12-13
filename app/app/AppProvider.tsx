"use client";

import { invoke } from "@tauri-apps/api/core";
import { usePathname, useRouter } from "next/navigation";
import {
  createContext,
  Fragment,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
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
  const [versionLibro, setVersionLibro] = useState(0);
  const versionActual = useRef(0);

  // --- PING DEL SERVIDOR ---
  const [estadoServidor, setEstadoServidor] = useState("");
  const [probandoServidor, setProbandoServidor] = useState(false);

  const cambiarLibro = useCallback(() => {
    versionActual.current++;
    setVersionLibro(versionActual.current);

    // No queremos mostrar las cuentas del otro usuario
    setResumen({ cuentas: [], subtotales: [] });
    setMonedas([]);
    setCategorias([]);
    setAvisosPresupuesto([]);
    setRefrescandoVista(false);
    setInformeSyncPersonal(null);
    setErrorSyncInicio(null);
    setErrorDatos(null);
    setVersionSync(v => v + 1);
    limpiarCacheSocial(() => localStorage);
  }, []);

  const cerrarSesion = useCallback(async (vencida: boolean) => {
    if (versionActual.current !== versionLibro) {
      return;
    }

    try {
      await invoke("cerrar_sesion", {
        mantenerLibro: vencida,
        idSesion: usuarioSesion?.id_sesion ?? null,
      });
    } catch (err: unknown) {
      const error = normalizarError(err);

      if (versionActual.current === versionLibro && error.campo !== "sesion_cambiada") {
        setErrorDatos(error);
      }
      return;
    }

    // Puede que haya entrado otro usuario mientras esperabamos a Rust
    if (versionActual.current !== versionLibro) {
      return;
    }

    setUsuarioSesion(null);
    setSesionVencida(vencida);

    // Si solo vencio la sesion podemos seguir usando las cuentas
    if (vencida) {
      limpiarCacheSocial(() => localStorage);
      return;
    }

    cambiarLibro();

    if (vistaAuthDesdeRuta(pathname) === "perfil") {
      router.push(rutaDePantalla("cuentas"));
    }
  }, [versionLibro, cambiarLibro, pathname, router, usuarioSesion?.id_sesion]);

  const manejarCerrarSesion = useCallback(async () => {
    await cerrarSesion(false);
  }, [cerrarSesion]);

  const marcarSesionVencida = useCallback(() => {
    if (usuarioSesion !== null) {
      void cerrarSesion(true);
    }
  }, [usuarioSesion, cerrarSesion]);

  useEffect(() => {
    const fecha = usuarioSesion?.vencimiento ?? usuarioSesion?.expira_en;
    if (!fecha) return;

    const tiempo = Date.parse(fecha);
    if (!Number.isFinite(tiempo)) return;

    // Calculamos cuanto falta para que se venza la sesion
    const falta = Math.max(0, tiempo - Date.now());
    const timer = window.setTimeout(marcarSesionVencida, falta);

    return () => window.clearTimeout(timer);
  }, [usuarioSesion, marcarSesionVencida]);

  const autenticarUsuario = useCallback((u: UsuarioSesion) => {
    cambiarLibro();
    setUsuarioSesion(u);
    setSesionVencida(false);
  }, [cambiarLibro]);

  const cargarDatos = useCallback(async () => {
    if (versionActual.current !== versionLibro) return;

    try {
      const datos = await leerDatosLibro();

      // Solo mostramos los datos si seguimos en el mismo libro
      if (versionActual.current === versionLibro) {
        setResumen(datos.resumen);
        setMonedas(datos.monedas);
        setCategorias(datos.categorias);
        setErrorDatos(null);
      }
    } catch (err: unknown) {
      if (versionActual.current === versionLibro) {
        setErrorDatos(normalizarError(err));
      }
    }
  }, [versionLibro]);

  const refrescarVista = useCallback(async () => {
    setRefrescandoVista(true);
    try {
      await cargarDatos();
      if (versionActual.current === versionLibro) setVersionVista((v) => v + 1);
    } finally {
      if (versionActual.current === versionLibro) setRefrescandoVista(false);
    }
  }, [cargarDatos, versionLibro]);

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

  // Cargamos los datos al abrir la app o al cambiar de libro
  useEffect(() => {
    let activo = true;
    const vigente = () => activo && versionActual.current === versionLibro;
    leerDatosLibro()
      .then((datos) => {
        if (!vigente()) return;
        setResumen(datos.resumen);
        setMonedas(datos.monedas);
        setCategorias(datos.categorias);
      })
      .catch((err: unknown) => {
        if (vigente()) setErrorDatos(normalizarError(err));
      });

    let temporizadorReintento: ReturnType<typeof setTimeout> | null = null;
    const ejecutarSyncInicio = async (reintentoDisponible: boolean) => {
      if (!vigente()) return;
      try {
        const cfg = await invoke<EstadoConfigSyncPersonal>(
          "obtener_config_sync_personal",
        );
        if (!vigente() || !cfg.configurado) return;
        const inf = await invoke<InformeSyncPersonal>(
          "sincronizar_personal_ahora",
        );
        if (!vigente()) return;
        setInformeSyncPersonal(inf);
        setErrorSyncInicio(null);
        if (inf.recibidos > 0) {
          try {
            const datos = await leerDatosLibro();
            if (!vigente()) return;
            setResumen(datos.resumen);
            setMonedas(datos.monedas);
            setCategorias(datos.categorias);
            setVersionSync((v) => v + 1);
          } catch (err: unknown) {
            if (vigente()) setErrorDatos(normalizarError(err));
          }
        }
      } catch (err: unknown) {
        if (!vigente()) return;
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
  }, [versionLibro]);

  const alSincronizar = useCallback(async () => {
    await cargarDatos();

    if (versionActual.current === versionLibro) {
      setVersionSync((v) => v + 1);
    }
  }, [cargarDatos, versionLibro]);

  const sync = useSincronizacion({
    sesion: Boolean(usuarioSesion),
    usuarioId: usuarioSesion ? `${usuarioSesion.id}:${versionLibro}` : null,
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
      setErrorDatos: (err) => { if (versionActual.current === versionLibro) setErrorDatos(err); },
      setCategorias: (nodos) => { if (versionActual.current === versionLibro) setCategorias(nodos); },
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
      setAvisosPresupuesto: (avisos) => { if (versionActual.current === versionLibro) setAvisosPresupuesto(avisos); },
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
      versionLibro,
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

        <Fragment key={versionLibro}>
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
        </Fragment>
      </AppShell>
    </AppContext.Provider>
  );
}
