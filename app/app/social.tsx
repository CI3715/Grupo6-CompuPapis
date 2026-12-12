"use client";

import FormularioCrearGrupo from "@/features/social/components/FormularioCrearGrupo";
import ListaGrupos from "@/features/social/components/ListaGrupos";
import SeccionAmigos from "@/features/social/components/SeccionAmigos";
import DetalleGrupo from "@/features/social/components/DetalleGrupo";
import BannersSyncGrupos from "@/features/social/components/BannersSyncGrupos";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type {
  Categoria,
  Cuenta,
  GastoEnCola,
  Moneda,
  PendienteAplicar,
} from "@/lib/tipos";
import {
  guardarCategoriaGrupo,
  obtenerCategoriaGrupo,
} from "@/lib/servicio-entrega9";
import {
  claveCacheGrupos,
  versionCacheSocial,
  guardarCacheSocial,
  leerCacheSocial,
} from "@/lib/social-cache";

import type {
  Amistades,
  Detalle,
  Grupos,
  Seccion,
  Usuario,
} from "@/features/social/types";

const llamar = <T,>(accion: string, datos: object = {}) =>
  invoke<T>("operacion_social", { accion, datos });
const errorTexto = (error: unknown) => {
  if (
    typeof error === "object" &&
    error !== null &&
    "mensaje" in error
  ) {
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

export default function PantallaSocial({
  usuarioId,
  volver,
  sesion,
  iniciarSesion,
  sesionVencida,
  onSesionVencida,
  cuentas,
  categorias = [],
  sincronizar,
  ultimaSync,
  alCambiarLibro,
}: {
  usuarioId: string;
  volver: () => void;
  sesion: boolean;
  iniciarSesion: () => void;
  sesionVencida: boolean;
  onSesionVencida: () => void;
  cuentas: Cuenta[];
  categorias?: Categoria[];
  sincronizar: () => Promise<void>;
  ultimaSync: string | null;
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
        if (activo) {
          setMonedasDisponibles(lista);
        };
      })
      .catch((error: unknown) => {
        if (activo) {
          setError(
            "No se pudo cargar el catálogo de monedas. " +
            "Comprueba que la aplicación esté ejecutándose con Tauri.",
          );
          console.error("Error al cargar monedas:", error);
        }
      });

    return () => {
      activo = false;
    };
  }, []);

  const cargar = useCallback(async () => {
    const version = versionCacheSocial();
    const [a, g] = await Promise.all([
      llamar<Amistades>("listar_amistades"),
      llamar<Grupos>("listar_grupos"),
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
      llamar<Amistades>("listar_amistades"),
      llamar<Grupos>("listar_grupos"),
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
            setError(errorTexto(e));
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
  // Se vuelve a leer cada vez que termina una sincronización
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
      else setError(errorTexto(e));
    } finally {
      setOcupado(false);
    }
  }

  async function abrir(id: string) {
    const version = versionCacheSocial();
    const claveDetalle = claveCacheGrupos(usuarioId, id);
    try {
      const datos = await llamar<Detalle>("detalle_grupo", { id });
      guardarCacheSocial(() => localStorage, claveDetalle, datos, version);
      setDetalle(datos);
    } catch (error) {
      if (
        typeof error === "object" &&
        error !== null &&
        "campo" in error &&
        error.campo === "sesion"
      )
        throw error;
      const guardado = leerCacheSocial<Detalle>(
        () => localStorage,
        claveDetalle,
      );
      if (!guardado) throw error;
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

  const admin =
    detalle && grupos?.grupos.find((g) => g.id === detalle.id)?.es_admin;
  const nombreGrupo = (id: string) =>
    grupos?.grupos.find((g) => g.id === id)?.nombre ?? "Grupo";
  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Amigos y grupos">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Compartido</span>
            <h1 className="hero-title">Amigos y grupos</h1>
            <p className="hero-subtitle">
              Divide gastos con tus amigos y sincroniza tus partes en tus
              cuentas personales.
            </p>
          </div>
          <button
            className="btn btn-hero btn-sm"
            type="button"
            onClick={volver}
          >
            ← Mis cuentas
          </button>
        </div>
      </section>
      {!sesion ? (
        <section className="form-card">
          <h2 className="form-title">
            {sesionVencida ? "Tu sesión venció" : "Comparte con tus amigos"}
          </h2>
          <p className="social-muted">
            Inicia sesión para gestionar amistades y grupos. Tus cuentas
            personales siguen disponibles sin conexión.
          </p>
          <button
            className="btn btn-primary"
            type="button"
            onClick={iniciarSesion}
          >
            Iniciar sesión
          </button>
        </section>
      ) : (
        <>
          <nav
            className="social-tabs"
            role="tablist"
            aria-label="Secciones compartidas"
          >
            <button
              type="button"
              role="tab"
              aria-selected={seccion === "amigos"}
              className={`btn btn-sm ${seccion === "amigos" ? "btn-primary" : "btn-ghost"}`}
              onClick={() => {
                setSeccion("amigos");
                setDetalle(null);
              }}
            >
              Amigos
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={seccion === "grupos"}
              className={`btn btn-sm ${seccion === "grupos" ? "btn-primary" : "btn-ghost"}`}
              onClick={() => setSeccion("grupos")}
            >
              Grupos
            </button>
          </nav>
          {error && (
            <div className="error-alert" role="alert">
              <p>{error}</p>
              {error.includes("sin usuario identificado") && (
                <div>
                  <label className="checkbox-row">
                    <input
                      type="checkbox"
                      checked={confirmarDatosAnteriores}
                      onChange={(e) =>
                        setConfirmarDatosAnteriores(e.target.checked)
                      }
                    />
                    <span>
                      Confirmo que los datos anteriores de sincronización
                      pertenecen a mi usuario actual.
                    </span>
                  </label>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm mt-sm"
                    disabled={!confirmarDatosAnteriores || ocupado}
                    onClick={() =>
                      void ejecutar(async () => {
                        await invoke("vincular_datos_anteriores");
                        setConfirmarDatosAnteriores(false);
                        await cargar();
                        await cargarLocal();
                        await sincronizar();
                      }, "Datos anteriores vinculados.")
                    }
                  >
                    Vincular mis datos anteriores
                  </button>
                </div>
              )}
              {!amistades && !grupos && !cargandoInicial && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  disabled={ocupado}
                  onClick={() => void ejecutar(cargar)}
                >
                  Reintentar
                </button>
              )}
            </div>
          )}
          {aviso && (
            <p role="status" className="social-notice">
              {aviso}
            </p>
          )}
          {seccion === "grupos" && (
            <BannersSyncGrupos
              pendientes={pendientes}
              cola={cola}
              ocupado={ocupado}
              obtenerNombreGrupo={nombreGrupo}
              onDescartarRechazo={(clave) =>
                void ejecutar(async () => {
                  await invoke("descartar_rechazo", { clave });
                  await cargarLocal();
                })
              }
            />
          )}
          {seccion === "amigos" ? (
            <SeccionAmigos
              amistades={amistades}
              cargandoInicial={cargandoInicial}
              ocupado={ocupado}
              onBuscarUsuario={async (usuario) => {
                let resultado!: Usuario;
                await ejecutar(async () => {
                  resultado = await llamar<Usuario>("buscar_usuario", {
                    usuario,
                  });
                });
                return resultado;
              }}
              onInvitarAmistad={async (nombre_usuario) => {
                await ejecutar(async () => {
                  await llamar("invitar_amistad", { nombre_usuario });
                  await cargar();
                }, "Solicitud enviada.");
              }}
              onEliminarAmistad={async (id) => {
                await ejecutar(async () => {
                  await llamar("eliminar_amistad", { id });
                  await cargar();
                }, "Amistad eliminada.");
              }}
              onResponderAmistad={async (id, aceptar) => {
                await ejecutar(async () => {
                  await llamar("responder_amistad", { id, aceptar });
                  await cargar();
                }, aceptar ? "Solicitud aceptada." : "Solicitud rechazada.");
              }}
            />
          ) : detalle ? (
            <DetalleGrupo
              usuarioId={usuarioId}
              detalle={detalle}
              esAdmin={Boolean(admin)}
              amistades={amistades}
              cuentas={cuentas}
              categorias={categorias}
              cuentaGrupo={cuentaGrupo}
              categoriaGrupo={categoriaGrupo}
              ocupado={ocupado}
              onVolver={() => setDetalle(null)}
              ejecutar={ejecutar}
              onInvitarGrupo={async (grupoId, amigoId) => {
                await llamar("invitar_grupo", {
                  id: grupoId,
                  usuario_id: amigoId,
                });
              }}
              onElegirCuenta={elegirCuenta}
              onElegirCategoria={elegirCategoriaDeGrupo}
              onRegistrarGasto={async (grupoId, datos) => {
                let resultado: { pendiente?: boolean };
                try {
                  resultado = await llamar<{ pendiente?: boolean }>(
                    "registrar_gasto",
                    { id: grupoId, ...datos },
                  );
                } catch (e: unknown) {
                  if (
                    typeof e === "object" &&
                    e !== null &&
                    "campo" in e &&
                    e.campo === "sesion"
                  ) {
                    onSesionVencida();
                  }
                  throw e;
                }
                void cargarLocal().catch(() => undefined);
                void sincronizar();
                if (!resultado.pendiente) {
                  try {
                    const actualizado = await llamar<Detalle>("detalle_grupo", {
                      id: grupoId,
                    });
                    setDetalle((actual) =>
                      actual?.id === grupoId ? actualizado : actual,
                    );
                  } catch {
                    setError(
                      "El gasto se guardó, pero no se pudo actualizar el grupo. Vuelve a abrirlo para consultar los datos.",
                    );
                  }
                }
                return resultado;
              }}
              onExportarResumen={async (grupoId, ruta) => {
                const resp = await llamar<{ ruta: string }>(
                  "exportar_resumen_grupo",
                  { id: grupoId, ruta },
                );
                setAviso("Se guardó en " + resp.ruta);
              }}
            />
          ) : (
            <div className="social-grid">
              
              <FormularioCrearGrupo
                monedasDisponibles={monedasDisponibles}
                ocupado={ocupado}
                onCrear={async (datos) => {
                  await ejecutar(async () => {
                    await llamar("crear_grupo", datos);
                    await cargar();
                  }, "Grupo creado.");
                }}
              />

              <ListaGrupos
                grupos={grupos}
                cargandoInicial={cargandoInicial}
                ocupado={ocupado}
                onAbrirGrupo={(id) => void ejecutar(() => abrir(id))}
                onResponderInvitacion={(id, aceptar) =>
                  void ejecutar(async () => {
                    await llamar("responder_grupo", { id, aceptar });
                    await cargar();
                  }, aceptar ? "Invitación aceptada." : "Invitación rechazada.")
                }
              />

              
            </div>
          )}
        </>
      )}
    </main>
  );
}
